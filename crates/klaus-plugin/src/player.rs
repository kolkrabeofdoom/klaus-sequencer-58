//! Klaus im Takt der DAW.
//!
//! Die Standalone-App plant mit der Uhr voraus; im Plug-in gibt die DAW Block
//! für Block Position und Tempo vor. [`Player`] rechnet die Step-Engine um
//! genau einen Block weiter und legt jede Note auf ihr Sample. Springt die
//! DAW (Loop, Klick ins Lineal, Start mitten im Song), setzt er sich still auf
//! die neue Position und spielt ab dort weiter.
//!
//! Ohne nice-plug und ohne Uhr: Tests füttern ihn mit erfundenen Blöcken.

use klaus_core::engine::StepTrigger;
use klaus_core::midi_message::control_change;
use klaus_core::model::{LANE_COUNT, LaneKind, MidiClockMode, Project};
use klaus_core::render::{TimedMessage, step_messages};
use klaus_core::transport::{Transport, TransportOutput};

/// Abweichung zwischen erwarteter und gemeldeter Position, ab der Klaus von
/// einem Sprung ausgeht. Ein Tausendstel Viertel liegt weit unter einem Sample
/// Rundungsfehler bei üblichen Tempi, aber weit über jedem echten Sprung.
pub const JUMP_TOLERANCE_BEATS: f64 = 1e-3;

/// Häppchengröße beim stillen Vorspulen. Selbst Zweiunddreißigstel bei
/// 300 BPM (25 ms) ergeben darin höchstens zwei Trigger pro Kette.
const LOCATE_CHUNK_SECONDS: f64 = 0.05;

/// Was die DAW über einen Block verrät.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Block {
    pub playing: bool,
    /// Tempo in BPM; ohne Angabe gilt das Projekttempo.
    pub tempo: Option<f64>,
    /// Position am Blockanfang in Vierteln; ohne Angabe zählt Klaus selbst.
    pub pos_beats: Option<f64>,
    /// Aktiver Loop als Anfang und Ende in Vierteln.
    pub loop_beats: Option<(f64, f64)>,
    pub samples: u32,
    pub sample_rate: f64,
}

/// Eine ausgehende Nachricht, `timing` Samples nach Blockanfang.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutEvent {
    pub timing: u32,
    pub data: [u8; 3],
}

impl OutEvent {
    fn is_note_on(&self) -> bool {
        self.data[0] & 0xF0 == 0x90 && self.data[2] > 0
    }
}

pub struct Player {
    pub project: Project,
    pub transport: Transport,
    /// Von der DAW automatisierbar: Reihen stummschalten, ohne das Projekt
    /// zu ändern.
    pub param_mutes: [bool; LANE_COUNT],
    /// Von der DAW automatisierbar: Halbtöne für Melodie-Reihen.
    pub transpose: i8,
    /// Mit Song-Clips spielt Klaus den Song ab Takt 1 der DAW, sonst loopt er
    /// die aktive Szene.
    song_mode: bool,
    /// Wo die DAW am nächsten Blockanfang stehen müsste; `None`, solange sie steht.
    expected_beats: Option<f64>,
    /// Samples seit dem letzten Neuansetzen.
    clock: u64,
    /// Noten-Enden und Ratchets, die erst in späteren Blöcken fällig sind.
    pending: Vec<(u64, [u8; 3])>,
    scratch: Vec<TimedMessage>,
    triggers: Vec<StepTrigger>,
    outputs: Vec<TransportOutput>,
}

impl Player {
    pub fn new(mut project: Project) -> Self {
        // Im Plug-in gibt die DAW den Takt; eigene Clock und Follower ergeben keinen Sinn.
        project.midi_clock_mode = MidiClockMode::Internal;
        Self {
            song_mode: !project.song_clips.is_empty() && project.song_length_pulses() > 0,
            project,
            transport: Transport::default(),
            param_mutes: [false; LANE_COUNT],
            transpose: 0,
            expected_beats: None,
            clock: 0,
            pending: Vec::with_capacity(512),
            scratch: Vec::with_capacity(64),
            triggers: Vec::with_capacity(64),
            outputs: Vec::with_capacity(64),
        }
    }

    pub fn song_mode(&self) -> bool {
        self.song_mode
    }

    pub fn is_playing(&self) -> bool {
        self.expected_beats.is_some()
    }

    /// Übernimmt ein in der Oberfläche bearbeitetes Projekt und gibt das alte
    /// zurück, damit es außerhalb des Audio-Threads freigegeben werden kann.
    ///
    /// Eine Szene läuft einfach mit dem neuen Projekt weiter, wie in der
    /// Standalone-App. Ein Song setzt sich still neu auf die aktuelle
    /// Position, weil Szenenwechsel im Song das Projekt selbst verändern.
    pub fn replace_project(&mut self, mut project: Project, out: &mut Vec<OutEvent>) -> Project {
        project.midi_clock_mode = MidiClockMode::Internal;
        project.bpm = self.project.bpm;
        let song_mode = !project.song_clips.is_empty() && project.song_length_pulses() > 0;
        let relocate = self.song_mode || song_mode;
        self.song_mode = song_mode;
        let old = std::mem::replace(&mut self.project, project);
        if relocate && self.expected_beats.take().is_some() {
            self.release_all(0, out);
        }
        old
    }

    /// Startet eine Szene wie in der App: sofort, wenn die DAW steht, sonst
    /// an der nächsten Grenze nach der Szenen-Quantisierung des Projekts. Im
    /// Song bestimmt der Song die Szenen.
    pub fn request_scene(&mut self, scene_index: usize) {
        if !self.song_mode && scene_index < self.project.scenes.len() {
            self.transport.request_scene(&mut self.project, scene_index);
        }
    }

    /// Beendet sofort alle klingenden Noten, etwa für eine Panik aus der Oberfläche.
    pub fn release_notes(&mut self, out: &mut Vec<OutEvent>) {
        self.release_all(0, out);
    }

    /// Was die Oberfläche anzeigen soll: läuft die Wiedergabe, und wo steht jede Reihe.
    pub fn engine_view(&self) -> &klaus_core::engine::PreviewEngine {
        &self.transport.engine
    }

    /// Rechnet einen Block und hängt seine Nachrichten zeitlich sortiert an `out`.
    ///
    /// Endet ein Loop mitten im Block, rechnet Klaus bis zum Loopende, springt
    /// auf den Loopanfang und rechnet den Rest; manche DAWs teilen Blöcke dort
    /// nicht selbst.
    pub fn process(&mut self, block: &Block, out: &mut Vec<OutEvent>) {
        if block.playing
            && let (Some(position), Some((loop_start, loop_end))) =
                (block.pos_beats, block.loop_beats)
        {
            let tempo = block
                .tempo
                .unwrap_or(f64::from(self.project.bpm))
                .clamp(20.0, 300.0);
            let samples_to_end = ((loop_end - position) * 60.0 / tempo * block.sample_rate).round();
            if loop_end > loop_start
                && position < loop_end
                && samples_to_end > 0.0
                && samples_to_end < f64::from(block.samples)
            {
                let head = samples_to_end as u32;
                self.process_span(
                    &Block {
                        samples: head,
                        ..*block
                    },
                    0,
                    out,
                );
                self.process_span(
                    &Block {
                        samples: block.samples - head,
                        pos_beats: Some(loop_start),
                        ..*block
                    },
                    head,
                    out,
                );
                return;
            }
        }
        self.process_span(block, 0, out);
    }

    fn process_span(&mut self, block: &Block, timing_offset: u32, out: &mut Vec<OutEvent>) {
        let first = out.len();
        if !block.playing {
            if self.expected_beats.take().is_some() {
                self.release_all(timing_offset, out);
                self.transport.stop_transport(&mut self.project);
                self.outputs.clear();
                self.transport.drain_outputs_into(&mut self.outputs);
            }
            return;
        }

        if let Some(tempo) = block.tempo {
            self.project.bpm = tempo.clamp(20.0, 300.0) as f32;
        }
        let tempo = f64::from(self.project.bpm);
        let host_beats = block
            .pos_beats
            .or(self.expected_beats)
            .unwrap_or(0.0)
            .max(0.0);
        let jumped = self
            .expected_beats
            .is_none_or(|expected| (expected - host_beats).abs() > JUMP_TOLERANCE_BEATS);
        if jumped {
            self.release_all(timing_offset, out);
            self.locate(host_beats * 60.0 / tempo);
        }

        let block_start = self.clock;
        let block_end = block_start + u64::from(block.samples);
        let sample_rate = block.sample_rate;
        let delta = f64::from(block.samples) / sample_rate;
        let to_sample = |offset: f64| block_start + (offset * sample_rate).round().max(0.0) as u64;

        self.transport.advance_clock(&mut self.project, delta);
        self.outputs.clear();
        self.transport.drain_outputs_into(&mut self.outputs);
        for &output in &self.outputs {
            let at = to_sample(output.offset_seconds());
            match output {
                TransportOutput::Panic { .. } => {
                    for channel in 1..=16 {
                        self.pending.push((at, control_change(channel, 123, 0)));
                    }
                }
                TransportOutput::ControlChange {
                    channel,
                    controller,
                    value,
                    ..
                } => self
                    .pending
                    .push((at, control_change(channel, controller, value))),
                // MIDI-Clock schickt im Plug-in die DAW, nicht Klaus.
                TransportOutput::Realtime { .. } => {}
            }
        }

        self.triggers.clear();
        self.transport.engine.update_into(
            &self.project,
            &self.transport.live_skips,
            delta,
            &mut self.triggers,
        );
        for trigger in &self.triggers {
            if self.param_mutes.get(trigger.lane).copied().unwrap_or(false) {
                continue;
            }
            let transpose = if self
                .project
                .lanes
                .get(trigger.lane)
                .is_some_and(|lane| lane.kind == LaneKind::Melody)
            {
                i16::from(self.transpose)
            } else {
                0
            };
            self.scratch.clear();
            step_messages(&self.project, &self.transport, trigger, &mut self.scratch);
            for message in &self.scratch {
                if message.len == 3 {
                    let at = to_sample(trigger.offset_seconds + message.offset_seconds);
                    let mut data = message.data;
                    // An und Aus derselben Note werden gleich verschoben, eine
                    // spätere Änderung der Transposition lässt also nichts hängen.
                    data[1] = (i16::from(data[1]) + transpose).clamp(0, 127) as u8;
                    self.pending.push((at, data));
                }
            }
        }

        // Alles Fällige ausgeben, den Rest für später behalten.
        let mut index = 0;
        while index < self.pending.len() {
            let (at, data) = self.pending[index];
            if at < block_end {
                out.push(OutEvent {
                    timing: timing_offset + at.saturating_sub(block_start) as u32,
                    data,
                });
                self.pending.swap_remove(index);
            } else {
                index += 1;
            }
        }
        // Gleichzeitige Ereignisse: erst Noten beenden, dann neue anschlagen,
        // damit eine wiederholte Taste nicht sofort wieder verstummt.
        // Instabil, aber mit den Daten als letztem Schlüssel eindeutig; die
        // stabile Sortierung würde für längere Listen Speicher anfordern.
        out[first..].sort_unstable_by_key(|event| (event.timing, event.is_note_on(), event.data));

        self.clock = block_end;
        self.expected_beats = Some(host_beats + delta * tempo / 60.0);
    }

    /// Beendet sofort alle klingenden Noten und verwirft Geplantes.
    fn release_all(&mut self, timing: u32, out: &mut Vec<OutEvent>) {
        let first = out.len();
        for (_, data) in self.pending.drain(..) {
            if data[0] & 0xF0 == 0x80 {
                out.push(OutEvent { timing, data });
            }
        }
        out[first..].sort_unstable_by_key(|event| event.data);
        out.dedup();
    }

    /// Setzt die Engine still auf `seconds` nach Songbeginn.
    ///
    /// Gespielt wird immer vom Anfang an, nur ohne Ton: So stehen Szenen,
    /// Clips, Takes und Zufallsfolgen genau dort, wo sie beim Durchspielen
    /// stünden.
    fn locate(&mut self, seconds: f64) {
        if self.song_mode {
            self.transport.start_song_playback(&mut self.project);
        } else {
            self.transport.stop_transport(&mut self.project);
            self.transport.engine.start();
        }
        // Liegt die Position genau auf dem Anfang, spielt der erste Step im
        // ersten Block. Sonst wird bis kurz davor vorgespult, ohne zu klingen;
        // ein Step genau auf der Zielposition kommt dann im ersten Block.
        // In kurzen Häppchen, damit die Puffer für Trigger und Ausgaben nie
        // wachsen müssen: Auch ein Sprung fordert keinen Speicher an.
        let mut remaining = seconds - 1e-9;
        while remaining > 0.0 {
            let chunk = remaining.min(LOCATE_CHUNK_SECONDS);
            self.transport.advance_clock(&mut self.project, chunk);
            self.triggers.clear();
            self.transport.engine.update_into(
                &self.project,
                &self.transport.live_skips,
                chunk,
                &mut self.triggers,
            );
            self.outputs.clear();
            self.transport.drain_outputs_into(&mut self.outputs);
            remaining -= chunk;
        }
        self.triggers.clear();
        self.outputs.clear();
        self.transport.drain_outputs_into(&mut self.outputs);
        self.clock = 0;
    }
}

#[cfg(test)]
mod tests {
    use klaus_core::model::{Direction, Project, Step, StepDivision};

    use super::{Block, OutEvent, Player};

    const RATE: f64 = 48_000.0;

    /// 120 BPM, nur Reihe 1 spielt durchgehend Sechzehntel: alle 6000 Samples eine Note.
    fn player() -> Player {
        let mut project = Project::demo();
        project.song_clips.clear();
        for lane in &mut project.lanes {
            lane.steps = vec![Step::rest(); 16];
            lane.muted = false;
            lane.solo = false;
        }
        project.lanes[0].steps = vec![Step::active_with_pitch(60); 16];
        let chain = &mut project.chains[0];
        chain.division = StepDivision::Sixteenth;
        chain.swing = 0.5;
        chain.direction = Direction::Forward;
        Player::new(project)
    }

    fn block(pos_beats: f64, samples: u32) -> Block {
        Block {
            playing: true,
            tempo: Some(120.0),
            pos_beats: Some(pos_beats),
            loop_beats: None,
            samples,
            sample_rate: RATE,
        }
    }

    /// Spielt `blocks` Blöcke ab `start_beats` und liefert die Note-On-Zeitpunkte
    /// als absolute Samples ab dem ersten Block.
    fn note_ons(player: &mut Player, start_beats: f64, size: u32, blocks: u32) -> Vec<u64> {
        let mut ons = Vec::new();
        let mut out = Vec::new();
        for index in 0..blocks {
            let beats = start_beats + f64::from(index * size) / RATE * 2.0;
            out.clear();
            player.process(&block(beats, size), &mut out);
            ons.extend(
                out.iter()
                    .filter(|event| event.is_note_on())
                    .map(|event| u64::from(index * size) + u64::from(event.timing)),
            );
        }
        ons
    }

    #[test]
    fn notes_land_on_exact_samples_whatever_the_block_size() {
        for size in [64, 100, 512, 997, 4096] {
            let mut player = player();
            let ons = note_ons(&mut player, 0.0, size, 48_000 / size);
            let expected: Vec<u64> = (0..)
                .map(|step| step * 6000)
                .take_while(|&at| at < u64::from(48_000 / size * size))
                .collect();
            assert_eq!(ons, expected, "Blockgröße {size}");
        }
    }

    #[test]
    fn every_note_on_gets_its_note_off() {
        let mut player = player();
        let mut out = Vec::new();
        let mut balance = 0_i32;
        for index in 0..200 {
            out.clear();
            player.process(&block(f64::from(index * 256) / RATE * 2.0, 256), &mut out);
            for event in &out {
                match event.data[0] & 0xF0 {
                    0x90 => balance += 1,
                    0x80 => balance -= 1,
                    _ => {}
                }
            }
            assert!(
                (0..=1).contains(&balance),
                "Block {index}: {balance} offene Noten"
            );
        }
        out.clear();
        player.process(
            &Block {
                playing: false,
                ..block(0.0, 256)
            },
            &mut out,
        );
        let offs = out.iter().filter(|e| e.data[0] & 0xF0 == 0x80).count() as i32;
        assert_eq!(balance - offs, 0, "Stop beendet alle Noten");
        assert!(!player.is_playing());
    }

    #[test]
    fn starting_mid_bar_continues_on_the_grid() {
        // Start bei Viertel 1,1: Die nächste Sechzehntel liegt bei 1,25,
        // also 0,15 Viertel = 3600 Samples später.
        let mut player = player();
        let ons = note_ons(&mut player, 1.1, 480, 20);
        assert_eq!(ons.first(), Some(&3600));
        assert!(ons.windows(2).all(|pair| pair[1] - pair[0] == 6000));
    }

    #[test]
    fn loop_jump_restarts_on_the_loop_start() {
        // Ein Takt Loop bei 120 BPM sind 96000 Samples; nach dem Rücksprung
        // muss die erste Note wieder genau auf dem Loopanfang liegen.
        let mut player = player();
        let mut out = Vec::new();
        let size = 1000_u32;
        let mut ons = Vec::new();
        let mut position = 0_u64;
        for _ in 0..200 {
            let loop_pos = position % 96_000;
            out.clear();
            // Der Host bricht Blöcke am Loopende um; hier liegt das Loopende
            // auf einer Blockgrenze (96 Blöcke).
            player.process(&block(loop_pos as f64 / RATE * 2.0, size), &mut out);
            ons.extend(
                out.iter()
                    .filter(|event| event.is_note_on())
                    .map(|event| (loop_pos + u64::from(event.timing)) % 96_000),
            );
            position += u64::from(size);
        }
        let mut expected: Vec<u64> = (0..16).map(|step| step * 6000).collect();
        expected.extend((0..16).map(|step| step * 6000));
        expected.extend((0..2).map(|step| step * 6000));
        assert_eq!(ons, expected);
    }

    #[test]
    fn loop_end_inside_a_block_is_split_exactly() {
        // Loop über 1,5 Viertel = 36000 Samples, Blöcke zu 1024: Das Loopende
        // liegt fast nie auf einer Blockgrenze.
        let mut player = player();
        let size = 1024_u32;
        let loop_samples = 36_000_u64;
        let mut out = Vec::new();
        let mut ons = Vec::new();
        for index in 0..200_u64 {
            let position = (index * u64::from(size)) % loop_samples;
            out.clear();
            player.process(
                &Block {
                    loop_beats: Some((0.0, 1.5)),
                    ..block(position as f64 / RATE * 2.0, size)
                },
                &mut out,
            );
            ons.extend(
                out.iter()
                    .filter(|event| event.is_note_on())
                    .map(|event| (position + u64::from(event.timing)) % loop_samples),
            );
        }
        // Jede Note sitzt auf dem Sechzehntelraster des Loops, keine doppelt.
        assert!(ons.iter().all(|at| at % 6000 == 0), "{ons:?}");
        let expected_count = 200 * 1024 / 6000 + 1;
        assert!(
            (ons.len() as i64 - expected_count as i64).abs() <= 1,
            "{} Noten statt etwa {expected_count}",
            ons.len()
        );
    }

    #[test]
    fn jump_silences_hanging_notes_first() {
        let mut player = player();
        let mut out = Vec::new();
        player.process(&block(0.0, 1000), &mut out);
        assert!(out.iter().any(OutEvent::is_note_on));
        out.clear();
        // Sprung auf Viertel 3 mitten in eine klingende Note.
        player.process(&block(3.0, 1000), &mut out);
        assert_eq!(out[0].data[0] & 0xF0, 0x80, "zuerst die alte Note aus");
        assert_eq!(out[0].timing, 0);
        assert!(
            out.iter().skip(1).any(OutEvent::is_note_on),
            "Step auf Viertel 3"
        );
    }

    #[test]
    fn daw_mute_silences_a_lane_and_transpose_shifts_melodies() {
        let mut muted = player();
        muted.param_mutes[0] = true;
        let ons = note_ons(&mut muted, 0.0, 512, 40);
        assert!(ons.is_empty(), "Reihe 1 ist stumm: {ons:?}");

        let mut player = player();
        player.transpose = 7;
        let mut out = Vec::new();
        let mut pitches = Vec::new();
        for index in 0..40_u32 {
            out.clear();
            player.process(&block(f64::from(index * 512) / RATE * 2.0, 512), &mut out);
            pitches.extend(out.iter().map(|event| (event.is_note_on(), event.data[1])));
        }
        assert!(!pitches.is_empty());
        assert!(pitches.iter().all(|(_, pitch)| *pitch == 67), "C4 + 7 = G4");
        // Transposition während eine Note klingt: Das Aus passt zum An.
        player.transpose = -12;
        out.clear();
        player.process(
            &Block {
                playing: false,
                ..block(0.0, 512)
            },
            &mut out,
        );
        assert!(out.iter().all(|event| event.data[1] == 67));
    }

    #[test]
    fn scene_requests_apply_now_when_stopped_and_on_the_bar_when_playing() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../installer/beispiele/Kosmische Kadenz.klaus58");
        let mut project = klaus_core::persistence::load_project(&path).expect("Beispiel lädt");
        // Ohne Song, damit die Szenen frei starten dürfen.
        project.song_clips.clear();
        project.bpm = 120.0;
        assert!(project.scenes.len() >= 2, "Beispiel hat mehrere Szenen");
        let mut player = Player::new(project);
        player.request_scene(1);
        assert_eq!(player.project.active_scene, Some(1), "steht: sofort");

        let mut out = Vec::new();
        player.process(&block(0.0, 512), &mut out);
        player.request_scene(0);
        assert_eq!(player.transport.queued_scene, Some(0), "läuft: vorgemerkt");
        // Ein Takt bei 120 BPM sind 96000 Samples.
        let mut index = 1_u32;
        while player.project.active_scene != Some(0) {
            out.clear();
            player.process(&block(f64::from(index * 512) / RATE * 2.0, 512), &mut out);
            index += 1;
            assert!(index < 400, "Szene startet nicht");
        }
        let started_at = u64::from(index * 512);
        assert!(
            (96_000..96_000 + 512).contains(&started_at),
            "Start bei Sample {started_at}"
        );
    }

    #[test]
    fn tempo_follows_the_host() {
        let mut player = player();
        let mut out = Vec::new();
        let mut ons = Vec::new();
        // 90 BPM: Sechzehntel = 1/6 s = 8000 Samples.
        for index in 0..40_u32 {
            out.clear();
            let beats = f64::from(index * 1200) / RATE * 1.5;
            player.process(
                &Block {
                    tempo: Some(90.0),
                    ..block(beats, 1200)
                },
                &mut out,
            );
            ons.extend(
                out.iter()
                    .filter(|event| event.is_note_on())
                    .map(|event| index * 1200 + event.timing),
            );
        }
        assert_eq!(ons, vec![0, 8000, 16000, 24000, 32000, 40000]);
    }
}
