//! Transport, Szenenwechsel, Take-, Song- und Timeline-Wiedergabe.
//!
//! Dieses Modul kennt weder egui noch einen MIDI-Port. Alles, was nach außen
//! gesendet werden muss, landet als [`TransportOutput`] in einem Ausgangspuffer,
//! den die Anwendung nach jedem Aufruf mit [`Transport::take_outputs`] abholt.
//! Dadurch lässt sich der komplette Ablauf ohne Fenster und Hardware testen und
//! später in einen eigenen Timing-Thread verlagern.

use std::collections::BTreeSet;

use crate::engine::PreviewEngine;
use crate::model::{
    ClipTransition, MidiClockMode, PerformanceAction, PerformanceEvent, Project,
    SceneLaunchQuantization, SongClipSource,
};

/// MIDI-Pulse pro Viertelnote.
pub const PPQN: f64 = 24.0;

const MIDI_CLOCK: u8 = 0xF8;
const MIDI_START: u8 = 0xFA;
const MIDI_CONTINUE: u8 = 0xFB;
const MIDI_STOP: u8 = 0xFC;

/// Nebenwirkungen des Transports, die die Anwendung an den MIDI-Dienst weitergibt.
///
/// `offset_seconds` nennt den Zeitpunkt relativ zum Beginn des Zeitfensters, das
/// an [`Transport::advance_clock`] übergeben wurde. Ausgaben, die durch direkte
/// Bedienung entstehen (Play, Stop, Szene …), tragen den Offset `0.0` und gelten
/// damit als „sofort“.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TransportOutput {
    /// All Notes Off und All Sound Off auf allen Kanälen.
    Panic { offset_seconds: f64 },
    /// Einzelnes MIDI-Realtime-Byte (Clock, Start, Continue, Stop).
    Realtime { status: u8, offset_seconds: f64 },
    /// CC-Wert einer Automationsspur; `channel` von 1 bis 16.
    ControlChange {
        channel: u8,
        controller: u8,
        value: u8,
        offset_seconds: f64,
    },
}

impl TransportOutput {
    pub fn offset_seconds(self) -> f64 {
        match self {
            Self::Panic { offset_seconds }
            | Self::Realtime { offset_seconds, .. }
            | Self::ControlChange { offset_seconds, .. } => offset_seconds,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Transport {
    pub engine: PreviewEngine,
    pub live_skips: BTreeSet<(usize, usize)>,
    pub queued_scene: Option<usize>,
    pub scene_status: String,
    pub scene_timeline_playback_active: bool,
    pub scene_timeline_entry_index: usize,
    pub scene_timeline_status: String,
    pub pulses: u64,
    pub clock_accumulator: f64,
    pub external_clock_pulses: u64,
    pub performance_capture_active: bool,
    pub performance_playback_active: bool,
    pub performance_playback_cursor: usize,
    pub performance_loop_pass: u8,
    pub performance_status: String,
    pub song_playback_active: bool,
    pub song_clip_index: usize,
    pub song_transpose: i8,
    outputs: Vec<TransportOutput>,
    /// Zeitpunkt der gerade verarbeiteten Pulsposition innerhalb des Fensters.
    output_offset: f64,
    /// Zuletzt gesendeter Wert je Automationsspur (nach Spur-ID).
    /// Zuletzt gesendeter Wert je Automationsspur; eine Liste statt einer
    /// Map, weil `clear` hier den Speicher behält.
    automation_sent: Vec<(usize, u8)>,
}

impl Default for Transport {
    fn default() -> Self {
        Self {
            engine: PreviewEngine::default(),
            live_skips: BTreeSet::new(),
            queued_scene: None,
            scene_status: "SCENE 01 AKTIV".to_owned(),
            scene_timeline_playback_active: false,
            scene_timeline_entry_index: 0,
            scene_timeline_status: "SZENEN-TIMELINE BEREIT".to_owned(),
            pulses: 0,
            clock_accumulator: 0.0,
            external_clock_pulses: 0,
            performance_capture_active: false,
            performance_playback_active: false,
            performance_playback_cursor: 0,
            performance_loop_pass: 1,
            performance_status: "PERFORMANCE-TAKE BEREIT".to_owned(),
            song_playback_active: false,
            song_clip_index: 0,
            song_transpose: 0,
            outputs: Vec::new(),
            output_offset: 0.0,
            automation_sent: Vec::new(),
        }
    }
}

/// Schreibt eine Statuszeile in den vorhandenen Puffer. Nach dem ersten
/// Durchlauf reicht dessen Platz, und der Audio-Thread des Plug-ins fordert
/// für Statuszeilen keinen Speicher mehr an.
fn set_status(status: &mut String, text: std::fmt::Arguments<'_>) {
    use std::fmt::Write;
    status.clear();
    let _ = status.write_fmt(text);
}

impl Transport {
    /// Gibt alle seit dem letzten Aufruf angefallenen Ausgaben in Reihenfolge zurück.
    pub fn take_outputs(&mut self) -> Vec<TransportOutput> {
        std::mem::take(&mut self.outputs)
    }

    /// Wie [`Self::take_outputs`], hängt aber an `out` an und behält den
    /// eigenen Puffer: Nach dem Aufwärmen fordert das keinen Speicher an.
    pub fn drain_outputs_into(&mut self, out: &mut Vec<TransportOutput>) {
        out.append(&mut self.outputs);
    }

    fn panic(&mut self) {
        self.outputs.push(TransportOutput::Panic {
            offset_seconds: self.output_offset,
        });
    }

    fn realtime(&mut self, status: u8) {
        self.realtime_at(status, self.output_offset);
    }

    fn realtime_at(&mut self, status: u8, offset_seconds: f64) {
        self.outputs.push(TransportOutput::Realtime {
            status,
            offset_seconds,
        });
    }

    pub fn record_performance_action(&mut self, project: &mut Project, action: PerformanceAction) {
        if !self.performance_capture_active || self.performance_playback_active {
            return;
        }
        let event = PerformanceEvent {
            pulse: self.pulses,
            action,
        };
        if project
            .performance_timeline
            .last()
            .is_some_and(|last| *last == event)
        {
            return;
        }
        project.performance_timeline.push(event);
        project
            .performance_timeline
            .sort_by_key(|event| event.pulse);
        project.sync_active_performance_take();
        set_status(
            &mut self.performance_status,
            format_args!(
                "AUFNAHME · {} EVENTS · PULS {}",
                project.performance_timeline.len(),
                self.pulses
            ),
        );
    }

    pub fn set_live_skip(
        &mut self,
        project: &mut Project,
        lane: usize,
        step: usize,
        enabled: bool,
    ) {
        let changed = if enabled {
            self.live_skips.insert((lane, step))
        } else {
            self.live_skips.remove(&(lane, step))
        };
        if changed {
            self.record_performance_action(
                project,
                PerformanceAction::LiveSkip {
                    lane,
                    step,
                    enabled,
                },
            );
        }
    }

    pub fn clear_live_skips_recorded(&mut self, project: &mut Project) {
        let skips: Vec<(usize, usize)> = self.live_skips.iter().copied().collect();
        for (lane, step) in skips {
            self.set_live_skip(project, lane, step, false);
        }
    }

    pub fn start_performance_playback(&mut self, project: &mut Project) {
        if project.performance_timeline.is_empty() {
            self.performance_status = "KEIN TAKE ZUM ABSPIELEN".to_owned();
            return;
        }
        self.performance_capture_active = false;
        self.performance_playback_active = false;
        self.engine.stop();
        self.panic();
        self.live_skips.clear();
        self.queued_scene = None;
        self.pulses = 0;
        self.clock_accumulator = 0.0;
        self.external_clock_pulses = 0;
        self.performance_playback_cursor = 0;
        self.performance_loop_pass = 1;
        self.performance_playback_active = true;
        self.apply_performance_events_through(project, 0);
        if self.performance_playback_active {
            self.toggle_transport(project);
            self.performance_status = "TAKE LÄUFT · PULS 0".to_owned();
        }
    }

    /// Wendet eine Take-Aktion an, ohne sie erneut aufzuzeichnen.
    fn apply_take_action(&mut self, project: &mut Project, action: PerformanceAction) {
        match action {
            PerformanceAction::SceneLaunch { scene_id } => {
                if let Some(index) = project.scenes.iter().position(|scene| scene.id == scene_id) {
                    self.apply_scene_now(project, index);
                }
            }
            PerformanceAction::PatternChange {
                chain_id,
                pattern_id,
            } => {
                let chain = project.chains.iter().position(|item| item.id == chain_id);
                let pattern = project
                    .patterns
                    .iter()
                    .position(|item| item.id == pattern_id);
                if let (Some(chain), Some(pattern)) = (chain, pattern) {
                    let _ = project.apply_chain_pattern(chain, pattern);
                }
            }
            PerformanceAction::LiveSkip {
                lane,
                step,
                enabled,
            } => {
                if enabled {
                    self.live_skips.insert((lane, step));
                } else {
                    self.live_skips.remove(&(lane, step));
                }
            }
            PerformanceAction::TransportStart | PerformanceAction::TransportStop => {}
        }
    }

    fn apply_song_clip(&mut self, project: &mut Project, index: usize) {
        // Nur die benötigten Felder kopieren; der Clip selbst trägt einen
        // Namen, dessen Kopie Speicher anfordern würde.
        let Some((transition, transpose, source, total_pulses)) =
            project.song_clips.get(index).map(|clip| {
                (
                    clip.transition,
                    clip.transpose,
                    clip.source,
                    clip.total_pulses(),
                )
            })
        else {
            return;
        };
        self.panic();
        if transition == ClipTransition::Restart {
            self.engine.stop();
            self.engine.start();
        }
        self.song_transpose = transpose;
        self.live_skips.clear();
        match source {
            SongClipSource::Scene { scene_id } => {
                self.apply_take_action(project, PerformanceAction::SceneLaunch { scene_id });
            }
            SongClipSource::Take { take_id } => {
                let actions: Vec<_> = project
                    .performance_takes
                    .iter()
                    .find(|take| take.id == take_id)
                    .map(|take| {
                        take.expanded_actions(total_pulses)
                            .into_iter()
                            .filter(|(pulse, _)| *pulse == 0)
                            .map(|(_, action)| action)
                            .collect()
                    })
                    .unwrap_or_default();
                for action in actions {
                    self.apply_take_action(project, action);
                }
            }
        }
    }

    pub fn start_song_playback(&mut self, project: &mut Project) {
        self.start_song_playback_at(project, 0);
    }

    /// Startet den Song an einer beliebigen Pulsposition, etwa an einem Marker.
    ///
    /// Der Clip an dieser Stelle wird angewendet und alle seine Take-Ereignisse
    /// bis zur Startposition nachgeholt, damit Szene, Patterns und Live-Skips
    /// dem Stand entsprechen, den eine Wiedergabe von vorn dort hätte. Die
    /// Ketten selbst beginnen wie bei jedem Start an ihrem ersten Step.
    pub fn start_song_playback_at(&mut self, project: &mut Project, pulse: u64) {
        let length = project.song_length_pulses();
        if project.song_clips.is_empty() || length == 0 {
            return;
        }
        self.stop_transport(project);
        let pulse = pulse.min(length - 1);
        // Clip an der Startposition suchen, ohne eine Liste aller Anfänge.
        let mut index = 0;
        let mut clip_start = 0;
        let mut start = 0;
        for (candidate, clip) in project.song_clips.iter().enumerate() {
            if start > pulse {
                break;
            }
            index = candidate;
            clip_start = start;
            start += clip.total_pulses();
        }
        self.pulses = pulse;
        self.song_playback_active = true;
        self.song_clip_index = index;
        self.apply_song_clip(project, index);
        if pulse > clip_start {
            self.update_song_playback(project, clip_start, pulse);
        }
        // Jede Automationsspur sofort auf ihren Wert an der Startposition setzen.
        self.automation_sent.clear();
        self.emit_automation(project);
        self.engine.start();
    }

    /// Sendet für jede Automationsspur den Wert an der aktuellen Songposition,
    /// sofern er sich seit dem letzten Senden geändert hat.
    fn emit_automation(&mut self, project: &Project) {
        for lane in &project.automation_lanes {
            let Some(channel) = project.automation_channel(lane) else {
                continue;
            };
            let Some(value) = lane.value_at(self.pulses) else {
                continue;
            };
            match self
                .automation_sent
                .iter_mut()
                .find(|(id, _)| *id == lane.id)
            {
                Some((_, sent)) if *sent == value => continue,
                Some((_, sent)) => *sent = value,
                None => self.automation_sent.push((lane.id, value)),
            }
            self.outputs.push(TransportOutput::ControlChange {
                channel,
                controller: lane.controller,
                value,
                offset_seconds: self.output_offset,
            });
        }
    }

    fn apply_scene_timeline_entry(&mut self, project: &mut Project, entry_index: usize) {
        let Some(entry) = project.scene_timeline.get(entry_index).cloned() else {
            return;
        };
        let Some(scene_index) = project
            .scenes
            .iter()
            .position(|scene| scene.id == entry.scene_id)
        else {
            self.scene_timeline_status = "TIMELINE-FEHLER · SZENE FEHLT".to_owned();
            return;
        };
        self.apply_scene_now(project, scene_index);
        let name = project.scenes[scene_index].name.clone();
        set_status(
            &mut self.scene_timeline_status,
            format_args!(
                "ABSCHNITT {:02} · {name} · {} TAKTE",
                entry_index + 1,
                entry.bars
            ),
        );
    }

    pub fn start_scene_timeline_playback(&mut self, project: &mut Project) {
        if project.scene_timeline.is_empty() {
            self.scene_timeline_status = "KEINE SZENEN IN DER TIMELINE".to_owned();
            return;
        }
        self.stop_transport(project);
        self.pulses = 0;
        self.scene_timeline_playback_active = true;
        self.scene_timeline_entry_index = 0;
        self.apply_scene_timeline_entry(project, 0);
        self.engine.start();
    }

    pub fn update_scene_timeline_playback(&mut self, project: &mut Project, current: u64) {
        if !self.scene_timeline_playback_active {
            return;
        }
        if current >= project.scene_timeline_length_pulses() {
            self.scene_timeline_status = "SZENEN-TIMELINE ABGESCHLOSSEN".to_owned();
            self.stop_transport(project);
            return;
        }
        let mut start = 0;
        let mut found = 0;
        for (index, entry) in project.scene_timeline.iter().enumerate() {
            if current < start + entry.total_pulses() {
                found = index;
                break;
            }
            start += entry.total_pulses();
        }
        if found != self.scene_timeline_entry_index {
            self.scene_timeline_entry_index = found;
            self.apply_scene_timeline_entry(project, found);
        }
    }

    fn update_song_playback(&mut self, project: &mut Project, previous: u64, current: u64) {
        if !self.song_playback_active {
            return;
        }
        let total = project.song_length_pulses();
        if current >= total {
            self.song_playback_active = false;
            self.stop_transport(project);
            return;
        }
        let mut start = 0;
        let mut found = 0;
        for (index, clip) in project.song_clips.iter().enumerate() {
            if current < start + clip.total_pulses() {
                found = index;
                break;
            }
            start += clip.total_pulses();
        }
        if found != self.song_clip_index {
            self.song_clip_index = found;
            self.apply_song_clip(project, found);
        }
        let Some(clip) = project.song_clips.get(found) else {
            return;
        };
        if let SongClipSource::Take { take_id } = clip.source {
            let actions = project
                .performance_takes
                .iter()
                .find(|take| take.id == take_id)
                .map(|take| take.expanded_actions(clip.total_pulses()))
                .unwrap_or_default();
            let previous_local = previous.saturating_sub(start);
            let current_local = current.saturating_sub(start);
            for action in actions
                .into_iter()
                .filter(|(pulse, _)| *pulse > previous_local && *pulse <= current_local)
                .map(|(_, action)| action)
            {
                self.apply_take_action(project, action);
            }
        }
    }

    pub fn stop_performance_playback(&mut self) {
        self.performance_playback_active = false;
        self.performance_playback_cursor = 0;
        self.performance_loop_pass = 1;
        self.engine.stop();
        self.panic();
        self.pulses = 0;
        self.clock_accumulator = 0.0;
        self.external_clock_pulses = 0;
        self.performance_status = "TAKE GESTOPPT".to_owned();
    }

    fn apply_performance_events_through(&mut self, project: &mut Project, current_pulse: u64) {
        if !self.performance_playback_active {
            return;
        }
        let loop_block = project.active_performance_loop().cloned();
        let can_repeat = loop_block
            .as_ref()
            .is_some_and(|block| self.performance_loop_pass < block.passes);
        let mut stop_at_end = false;
        while let Some(event) = project
            .performance_timeline
            .get(self.performance_playback_cursor)
            .cloned()
        {
            if event.pulse > current_pulse {
                break;
            }
            self.performance_playback_cursor += 1;
            match event.action {
                PerformanceAction::TransportStop => {
                    stop_at_end = !can_repeat
                        || loop_block
                            .as_ref()
                            .is_none_or(|block| event.pulse < block.end_pulse);
                }
                action => self.apply_take_action(project, action),
            }
        }
        if let Some(block) = loop_block
            && current_pulse >= block.end_pulse
            && self.performance_loop_pass < block.passes
        {
            self.performance_loop_pass += 1;
            self.engine.stop();
            self.panic();
            self.engine.start();
            self.live_skips.clear();
            self.pulses = block.start_pulse;
            self.performance_playback_cursor = 0;
            self.apply_performance_events_through(project, block.start_pulse);
            set_status(
                &mut self.performance_status,
                format_args!(
                    "TAKE-SCHLEIFE · DURCHLAUF {} / {}",
                    self.performance_loop_pass, block.passes
                ),
            );
            return;
        }
        if stop_at_end {
            self.performance_playback_active = false;
            self.engine.stop();
            self.panic();
            set_status(
                &mut self.performance_status,
                format_args!("TAKE BEENDET · PULS {current_pulse}"),
            );
        } else {
            set_status(
                &mut self.performance_status,
                format_args!("TAKE LÄUFT · PULS {current_pulse}"),
            );
        }
    }

    pub fn request_scene(&mut self, project: &mut Project, scene_index: usize) {
        if !self.engine.playing
            || project.scene_launch_quantization == SceneLaunchQuantization::Immediate
        {
            self.apply_scene_now(project, scene_index);
        } else {
            self.queued_scene = Some(scene_index);
            let name = project
                .scenes
                .get(scene_index)
                .map_or("SZENE", |scene| scene.name.as_str());
            set_status(&mut self.scene_status, format_args!("{name} VORGEMERKT"));
        }
    }

    fn apply_scene_now(&mut self, project: &mut Project, scene_index: usize) {
        match project.apply_scene(scene_index) {
            Ok(()) => {
                self.queued_scene = None;
                if let Some(scene_id) = project.scenes.get(scene_index).map(|scene| scene.id) {
                    self.record_performance_action(
                        project,
                        PerformanceAction::SceneLaunch { scene_id },
                    );
                }
                let name = project
                    .scenes
                    .get(scene_index)
                    .map_or("SZENE", |scene| scene.name.as_str());
                set_status(&mut self.scene_status, format_args!("{name} AKTIV"));
            }
            Err(error) => set_status(
                &mut self.scene_status,
                format_args!("SZENENFEHLER · {error}"),
            ),
        }
    }

    fn maybe_launch_queued_scene(
        &mut self,
        project: &mut Project,
        previous_pulse: u64,
        current_pulse: u64,
    ) {
        let Some(scene_index) = self.queued_scene else {
            return;
        };
        let Some(boundary) = project.scene_launch_quantization.pulses() else {
            self.apply_scene_now(project, scene_index);
            return;
        };
        if quantization_boundary_crossed(previous_pulse, current_pulse, boundary) {
            self.apply_scene_now(project, scene_index);
        }
    }

    /// Verarbeitet alle Ereignisse zwischen `previous` und der aktuellen Pulsposition.
    ///
    /// Die Position wird vor jedem Schritt neu gelesen, weil eine Take-Schleife
    /// sie während der Verarbeitung auf ihren Startpuls zurücksetzen kann.
    fn process_pulse_window(&mut self, project: &mut Project, previous: u64) {
        self.maybe_launch_queued_scene(project, previous, self.pulses);
        self.apply_performance_events_through(project, self.pulses);
        self.update_song_playback(project, previous, self.pulses);
        self.update_scene_timeline_playback(project, self.pulses);
    }

    /// Bewegt die Transportzeit weiter und liefert die Sekunden, um die die
    /// Step-Engine vorrücken soll.
    ///
    /// Jeder Puls wird einzeln verarbeitet. Szenen-, Clip- und Take-Ereignisse
    /// erhalten dadurch den exakten Zeitpunkt ihres Pulses im Fenster, auch wenn
    /// ein Fenster viele Pulse umfasst. Stoppt der Transport unterwegs (Songende,
    /// Timeline-Ende, Take-Ende), endet die Verarbeitung an genau diesem Puls.
    pub fn advance_clock(&mut self, project: &mut Project, delta_seconds: f64) -> f64 {
        if !self.engine.playing {
            self.external_clock_pulses = 0;
            return 0.0;
        }
        match project.midi_clock_mode {
            MidiClockMode::Follower => {
                let pulses = std::mem::take(&mut self.external_clock_pulses);
                for _ in 0..pulses {
                    if !self.step_one_pulse(project) {
                        break;
                    }
                }
                f64::from(pulses as u32) * 60.0 / (f64::from(project.bpm) * PPQN)
            }
            MidiClockMode::Internal | MidiClockMode::Master => {
                let pulses_per_second = f64::from(project.bpm) / 60.0 * PPQN;
                let carried = self.clock_accumulator;
                self.clock_accumulator += delta_seconds.max(0.0) * pulses_per_second;
                let pulses = self.clock_accumulator.floor() as u64;
                self.clock_accumulator -= pulses as f64;
                for k in 1..=pulses {
                    // Puls k fällt genau dann, wenn der Akkumulator k erreicht.
                    self.output_offset = ((k as f64 - carried) / pulses_per_second).max(0.0);
                    if project.midi_clock_mode == MidiClockMode::Master {
                        self.realtime(MIDI_CLOCK);
                    }
                    if !self.step_one_pulse(project) {
                        break;
                    }
                }
                self.output_offset = 0.0;
                delta_seconds
            }
        }
    }

    /// Rückt einen Puls vor; liefert `false`, wenn der Transport dabei stoppt.
    fn step_one_pulse(&mut self, project: &mut Project) -> bool {
        let previous = self.pulses;
        self.pulses = self.pulses.wrapping_add(1);
        self.process_pulse_window(project, previous);
        if self.song_playback_active {
            self.emit_automation(project);
        }
        self.engine.playing
    }

    pub fn toggle_transport(&mut self, project: &mut Project) {
        if self.engine.playing {
            self.engine.pause();
            if project.midi_clock_mode == MidiClockMode::Master {
                self.realtime(MIDI_STOP);
            }
        } else {
            if project.midi_clock_mode == MidiClockMode::Master {
                self.realtime(if self.pulses == 0 {
                    MIDI_START
                } else {
                    MIDI_CONTINUE
                });
            }
            self.engine.start();
            self.record_performance_action(project, PerformanceAction::TransportStart);
        }
    }

    pub fn stop_transport(&mut self, project: &mut Project) {
        if self.engine.playing || self.performance_capture_active {
            self.record_performance_action(project, PerformanceAction::TransportStop);
        }
        self.performance_capture_active = false;
        self.performance_playback_active = false;
        self.song_playback_active = false;
        self.scene_timeline_playback_active = false;
        self.performance_playback_cursor = 0;
        if project.midi_clock_mode == MidiClockMode::Master {
            self.realtime(MIDI_STOP);
        }
        self.engine.stop();
        self.panic();
        self.pulses = 0;
        self.clock_accumulator = 0.0;
        self.external_clock_pulses = 0;
        self.automation_sent.clear();
    }
}

pub fn quantization_boundary_crossed(previous: u64, current: u64, boundary: u64) -> bool {
    boundary > 0 && previous / boundary < current / boundary
}

#[cfg(test)]
mod tests {
    use super::{
        MIDI_CLOCK, MIDI_CONTINUE, MIDI_START, MIDI_STOP, Transport, TransportOutput,
        quantization_boundary_crossed,
    };
    use crate::model::{
        MidiClockMode, PerformanceAction, PerformanceEvent, PerformanceLoop, Project,
        SceneLaunchQuantization, SongClipSource,
    };

    fn project(clock: MidiClockMode) -> Project {
        let mut project = Project::demo();
        project.bpm = 120.0;
        project.midi_clock_mode = clock;
        project.performance_timeline.clear();
        project.sync_active_performance_take();
        project.song_clips.clear();
        project
    }

    /// Schiebt exakt `pulses` externe Clock-Pulse durch den Transport.
    fn feed(transport: &mut Transport, project: &mut Project, pulses: u64) -> f64 {
        transport.external_clock_pulses += pulses;
        transport.advance_clock(project, 0.0)
    }

    /// Statusbytes aller Realtime-Ausgaben; Panic erscheint als `0`.
    fn kinds(outputs: &[TransportOutput]) -> Vec<u8> {
        outputs
            .iter()
            .map(|output| match output {
                TransportOutput::Realtime { status, .. } => *status,
                TransportOutput::Panic { .. } => 0,
                TransportOutput::ControlChange { .. } => 0xB0,
            })
            .collect()
    }

    fn has_panic(outputs: &[TransportOutput]) -> bool {
        outputs
            .iter()
            .any(|output| matches!(output, TransportOutput::Panic { .. }))
    }

    fn event(pulse: u64, action: PerformanceAction) -> PerformanceEvent {
        PerformanceEvent { pulse, action }
    }

    fn skip(enabled: bool) -> PerformanceAction {
        PerformanceAction::LiveSkip {
            lane: 0,
            step: 3,
            enabled,
        }
    }

    #[test]
    fn stopped_transport_ignores_elapsed_time() {
        let mut project = project(MidiClockMode::Internal);
        let mut transport = Transport::default();
        assert_eq!(transport.advance_clock(&mut project, 1.0), 0.0);
        assert_eq!(transport.pulses, 0);
    }

    #[test]
    fn internal_clock_turns_seconds_into_pulses_and_keeps_fractions() {
        let mut project = project(MidiClockMode::Internal);
        let mut transport = Transport::default();
        transport.toggle_transport(&mut project);

        // 120 BPM · 24 PPQN = 48 Pulse pro Sekunde.
        assert_eq!(transport.advance_clock(&mut project, 0.5), 0.5);
        assert_eq!(transport.pulses, 24);

        transport.advance_clock(&mut project, 0.01);
        assert_eq!(transport.pulses, 24, "0,48 Pulse dürfen noch nicht zählen");
        transport.advance_clock(&mut project, 0.02);
        assert_eq!(transport.pulses, 25, "der Rest muss erhalten bleiben");
    }

    #[test]
    fn master_clock_sends_start_pulses_continue_and_stop() {
        let mut project = project(MidiClockMode::Master);
        let mut transport = Transport::default();

        transport.toggle_transport(&mut project);
        assert_eq!(kinds(&transport.take_outputs()), vec![MIDI_START]);

        transport.advance_clock(&mut project, 0.125);
        assert_eq!(kinds(&transport.take_outputs()), vec![MIDI_CLOCK; 6]);

        transport.toggle_transport(&mut project);
        assert_eq!(kinds(&transport.take_outputs()), vec![MIDI_STOP]);
        transport.toggle_transport(&mut project);
        assert_eq!(kinds(&transport.take_outputs()), vec![MIDI_CONTINUE]);

        transport.stop_transport(&mut project);
        assert_eq!(kinds(&transport.take_outputs()), vec![MIDI_STOP, 0]);
        assert_eq!(transport.pulses, 0);
        assert!(!transport.engine.playing);
    }

    #[test]
    fn master_clock_pulses_carry_their_exact_position_in_the_window() {
        let mut project = project(MidiClockMode::Master);
        let mut transport = Transport::default();
        transport.toggle_transport(&mut project);
        transport.take_outputs();

        // 48 Pulse pro Sekunde; das zweite Fenster beginnt mit einem Rest von 0,5 Puls.
        let windows = [0.0104_1666_6666_6667, 0.0625];
        let mut window_start = 0.0;
        let mut times = Vec::new();
        for delta in windows {
            transport.advance_clock(&mut project, delta);
            for output in transport.take_outputs() {
                times.push(window_start + output.offset_seconds());
            }
            window_start += delta;
        }
        assert_eq!(times.len(), 3);
        for (index, time) in times.iter().enumerate() {
            let expected = (index + 1) as f64 / 48.0;
            assert!((time - expected).abs() < 1e-9, "Puls {index}: {time}");
        }
    }

    #[test]
    fn panic_at_a_song_clip_change_is_placed_on_the_clip_boundary() {
        let mut project = project(MidiClockMode::Internal);
        let scene_id = project.scenes[0].id;
        for _ in 0..2 {
            let clip = project.add_song_clip(SongClipSource::Scene { scene_id });
            project.song_clips[clip].bars = 1;
            project.song_clips[clip].repeats = 1;
        }
        let mut transport = Transport::default();
        transport.start_song_playback(&mut project);
        transport.take_outputs();

        // Ein Takt bei 120 BPM dauert 2 s; das Fenster endet 0,25 s dahinter.
        transport.advance_clock(&mut project, 1.75);
        assert!(transport.take_outputs().is_empty());
        transport.advance_clock(&mut project, 0.5);
        let outputs = transport.take_outputs();
        assert_eq!(transport.song_clip_index, 1);
        let panic = outputs
            .iter()
            .find(|output| matches!(output, TransportOutput::Panic { .. }))
            .expect("Clipwechsel sendet Panic");
        assert!((panic.offset_seconds() - 0.25).abs() < 1e-9);
    }

    #[test]
    fn internal_clock_sends_no_realtime_messages() {
        let mut project = project(MidiClockMode::Internal);
        let mut transport = Transport::default();
        transport.toggle_transport(&mut project);
        transport.advance_clock(&mut project, 0.5);
        assert!(transport.take_outputs().is_empty());
    }

    #[test]
    fn follower_derives_engine_time_from_external_pulses() {
        let mut project = project(MidiClockMode::Follower);
        let mut transport = Transport::default();
        transport.toggle_transport(&mut project);
        let seconds = feed(&mut transport, &mut project, 24);
        assert!((seconds - 0.5).abs() < 1e-12);
        assert_eq!(transport.pulses, 24);
        assert_eq!(transport.external_clock_pulses, 0);
    }

    #[test]
    fn queued_scene_launches_exactly_on_the_next_bar() {
        let mut project = project(MidiClockMode::Follower);
        project.scene_launch_quantization = SceneLaunchQuantization::NextBar;
        let second = project.duplicate_scene(0).expect("Szene duplizieren");
        project.apply_scene(0).expect("Szene 1 aktivieren");
        let mut transport = Transport::default();
        transport.toggle_transport(&mut project);

        feed(&mut transport, &mut project, 10);
        transport.request_scene(&mut project, second);
        assert_eq!(transport.queued_scene, Some(second));
        assert_eq!(project.active_scene, Some(0));

        feed(&mut transport, &mut project, 85);
        assert_eq!(project.active_scene, Some(0), "Puls 95 ist noch Takt 1");

        feed(&mut transport, &mut project, 1);
        assert_eq!(project.active_scene, Some(second));
        assert_eq!(transport.queued_scene, None);
    }

    #[test]
    fn scene_requests_apply_immediately_while_stopped() {
        let mut project = project(MidiClockMode::Internal);
        project.scene_launch_quantization = SceneLaunchQuantization::NextBar;
        let second = project.duplicate_scene(0).expect("Szene duplizieren");
        let mut transport = Transport::default();
        transport.request_scene(&mut project, second);
        assert_eq!(project.active_scene, Some(second));
        assert_eq!(transport.queued_scene, None);
    }

    #[test]
    fn capture_records_actions_at_their_pulse_and_playback_replays_them() {
        let mut project = project(MidiClockMode::Follower);
        let mut transport = Transport {
            performance_capture_active: true,
            ..Transport::default()
        };

        transport.toggle_transport(&mut project);
        feed(&mut transport, &mut project, 48);
        transport.set_live_skip(&mut project, 0, 3, true);
        feed(&mut transport, &mut project, 48);
        transport.stop_transport(&mut project);

        let expected = vec![
            event(0, PerformanceAction::TransportStart),
            event(48, skip(true)),
            event(96, PerformanceAction::TransportStop),
        ];
        assert_eq!(project.performance_timeline, expected);
        assert_eq!(
            project.performance_takes[project.active_performance_take].events,
            expected
        );
        assert!(!transport.performance_capture_active);

        transport.set_live_skip(&mut project, 0, 3, false);
        transport.take_outputs();
        transport.start_performance_playback(&mut project);
        assert!(transport.performance_playback_active);
        assert!(transport.engine.playing);
        assert!(has_panic(&transport.take_outputs()));

        feed(&mut transport, &mut project, 47);
        assert!(transport.live_skips.is_empty());
        feed(&mut transport, &mut project, 1);
        assert!(transport.live_skips.contains(&(0, 3)));

        feed(&mut transport, &mut project, 48);
        assert!(!transport.performance_playback_active);
        assert!(!transport.engine.playing);
        assert_eq!(
            project.performance_timeline, expected,
            "Wiedergabe darf nichts nachträglich aufzeichnen"
        );
    }

    #[test]
    fn take_loop_repeats_its_block_for_the_configured_passes() {
        let mut project = project(MidiClockMode::Follower);
        project.performance_timeline = vec![
            event(0, PerformanceAction::TransportStart),
            event(24, skip(true)),
            event(72, skip(false)),
            event(96, PerformanceAction::TransportStop),
        ];
        project.sync_active_performance_take();
        let take = project.active_performance_take;
        project.performance_takes[take].loop_block = Some(PerformanceLoop {
            start_pulse: 0,
            end_pulse: 96,
            passes: 2,
        });
        let mut transport = Transport::default();
        transport.start_performance_playback(&mut project);
        transport.take_outputs();

        feed(&mut transport, &mut project, 24);
        assert!(transport.live_skips.contains(&(0, 3)));

        feed(&mut transport, &mut project, 72);
        assert_eq!(transport.performance_loop_pass, 2);
        assert_eq!(transport.pulses, 0);
        assert!(transport.performance_playback_active);
        assert!(transport.live_skips.is_empty());
        assert!(has_panic(&transport.take_outputs()));

        feed(&mut transport, &mut project, 24);
        assert!(transport.live_skips.contains(&(0, 3)));

        feed(&mut transport, &mut project, 72);
        assert!(!transport.performance_playback_active);
        assert!(!transport.engine.playing);
    }

    #[test]
    fn song_playback_switches_clips_on_their_boundaries_and_stops_after_the_last() {
        let mut project = project(MidiClockMode::Follower);
        let first_scene = project.scenes[0].id;
        let second = project.duplicate_scene(0).expect("Szene duplizieren");
        let second_scene = project.scenes[second].id;
        for (scene_id, transpose) in [(first_scene, 0), (second_scene, 5)] {
            let clip = project.add_song_clip(SongClipSource::Scene { scene_id });
            project.song_clips[clip].bars = 1;
            project.song_clips[clip].repeats = 1;
            project.song_clips[clip].transpose = transpose;
        }
        let mut transport = Transport::default();

        transport.start_song_playback(&mut project);
        assert!(transport.song_playback_active);
        assert!(transport.engine.playing);
        assert_eq!(project.active_scene, Some(0));
        transport.take_outputs();

        feed(&mut transport, &mut project, 95);
        assert_eq!(transport.song_clip_index, 0);
        feed(&mut transport, &mut project, 1);
        assert_eq!(transport.song_clip_index, 1);
        assert_eq!(project.active_scene, Some(second));
        assert_eq!(transport.song_transpose, 5);
        assert!(has_panic(&transport.take_outputs()));

        feed(&mut transport, &mut project, 96);
        assert!(!transport.song_playback_active);
        assert!(!transport.engine.playing);
    }

    #[test]
    fn song_starts_at_a_marker_inside_the_right_clip() {
        let mut project = project(MidiClockMode::Follower);
        let first_scene = project.scenes[0].id;
        let second = project.duplicate_scene(0).expect("Szene duplizieren");
        let second_scene = project.scenes[second].id;
        let take = project.active_performance_take;
        project.performance_timeline = vec![
            event(0, PerformanceAction::TransportStart),
            event(48, skip(true)),
            event(200, skip(false)),
        ];
        project.sync_active_performance_take();
        let take_id = project.performance_takes[take].id;
        let intro = project.add_song_clip(SongClipSource::Scene {
            scene_id: first_scene,
        });
        project.song_clips[intro].bars = 2;
        let main = project.add_song_clip(SongClipSource::Take { take_id });
        project.song_clips[main].bars = 4;
        project.song_clips[main].repeats = 1;
        let outro = project.add_song_clip(SongClipSource::Scene {
            scene_id: second_scene,
        });
        project.song_clips[outro].bars = 2;
        let mut transport = Transport::default();

        // Takt 3 (Puls 288) liegt im Take-Clip, 96 Pulse nach dessen Beginn:
        // Der Live-Skip bei Puls 48 des Takes muss nachgeholt sein.
        transport.start_song_playback_at(&mut project, 288);
        assert!(transport.song_playback_active);
        assert!(transport.engine.playing);
        assert_eq!(transport.song_clip_index, 1);
        assert_eq!(transport.pulses, 288);
        assert!(transport.live_skips.contains(&(0, 3)));

        // Takt 7 liegt im Outro und aktiviert dessen Szene.
        transport.start_song_playback_at(&mut project, 6 * 96);
        assert_eq!(transport.song_clip_index, 2);
        assert_eq!(project.active_scene, Some(second));
        assert!(transport.live_skips.is_empty());

        // Hinter dem Songende wird auf den letzten Puls begrenzt.
        transport.start_song_playback_at(&mut project, 10_000);
        assert_eq!(transport.pulses, project.song_length_pulses() - 1);
    }

    fn cc_values(outputs: &[TransportOutput]) -> Vec<(u8, f64)> {
        outputs
            .iter()
            .filter_map(|output| match output {
                TransportOutput::ControlChange {
                    value,
                    offset_seconds,
                    ..
                } => Some((*value, *offset_seconds)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn song_automation_sends_changed_values_on_their_pulse() {
        let mut project = project(MidiClockMode::Internal);
        let scene_id = project.scenes[0].id;
        let clip = project.add_song_clip(SongClipSource::Scene { scene_id });
        project.song_clips[clip].bars = 4;
        let chain_id = project.chains[0].id;
        let lane = project.add_automation_lane(chain_id, 74);
        project.automation_lanes[lane].set_point(0, 0);
        project.automation_lanes[lane].set_point(96, 96);
        let mut transport = Transport::default();

        transport.start_song_playback(&mut project);
        assert_eq!(cc_values(&transport.take_outputs()), vec![(0, 0.0)]);

        // Ein Viertel (24 Pulse, 0,5 s): Werte 1 bis 24, je auf ihrem Puls.
        transport.advance_clock(&mut project, 0.5);
        let values = cc_values(&transport.take_outputs());
        assert_eq!(values.len(), 24);
        for (index, (value, offset)) in values.iter().enumerate() {
            assert_eq!(usize::from(*value), index + 1);
            assert!((offset - (index + 1) as f64 / 48.0).abs() < 1e-9);
        }

        // Nach dem letzten Punkt ändert sich nichts mehr: keine weiteren CCs.
        transport.advance_clock(&mut project, 2.0);
        let after: Vec<u8> = cc_values(&transport.take_outputs())
            .into_iter()
            .map(|(value, _)| value)
            .collect();
        assert_eq!(after.last(), Some(&96));
        transport.advance_clock(&mut project, 1.0);
        assert!(cc_values(&transport.take_outputs()).is_empty());

        // Start mitten im Song setzt sofort den Wert an dieser Stelle.
        transport.start_song_playback_at(&mut project, 48);
        assert_eq!(cc_values(&transport.take_outputs()), vec![(48, 0.0)]);
    }

    #[test]
    fn automation_is_silent_outside_song_playback() {
        let mut project = project(MidiClockMode::Internal);
        let lane = project.add_automation_lane(project.chains[0].id, 1);
        project.automation_lanes[lane].set_point(0, 0);
        project.automation_lanes[lane].set_point(96, 127);
        let mut transport = Transport::default();
        transport.toggle_transport(&mut project);
        transport.advance_clock(&mut project, 1.0);
        assert!(cc_values(&transport.take_outputs()).is_empty());
    }

    #[test]
    fn boundary_check_only_fires_when_a_boundary_is_crossed() {
        assert!(!quantization_boundary_crossed(23, 23, 24));
        assert!(quantization_boundary_crossed(23, 24, 24));
        assert!(!quantization_boundary_crossed(24, 47, 24));
        assert!(quantization_boundary_crossed(95, 97, 96));
        assert!(!quantization_boundary_crossed(0, 500, 0));
    }
}
