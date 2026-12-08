use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use crate::engine::step_fires;
use crate::model::{
    ClipTransition, Direction, LaneKind, PerformanceAction, Project, STEPS_PER_LANE,
    SongClipSource, StepDivision, StepState,
};

const PPQ: u16 = 480;

#[derive(Clone)]
struct Event {
    tick: u64,
    order: u8,
    data: Vec<u8>,
    /// Reihe, aus der eine Note stammt; `None` für Kettenereignisse wie
    /// Programmwechsel, Spurname und CC-Automation.
    lane: Option<usize>,
}

/// Aufteilung des Songs auf MIDI-Spuren.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ExportLayout {
    /// Type 1 mit Tempospur und einer Spur je Kette.
    #[default]
    ChainTracks,
    /// Type 1 mit Tempospur und einer Spur je Reihe, die Noten spielt.
    LaneTracks,
    /// Type 0: alles in einer einzigen Spur.
    SingleTrack,
}

impl ExportLayout {
    pub const ALL: [Self; 3] = [Self::ChainTracks, Self::LaneTracks, Self::SingleTrack];

    pub fn label(self) -> &'static str {
        match self {
            Self::ChainTracks => "TYPE 1 · SPUR JE KETTE",
            Self::LaneTracks => "TYPE 1 · SPUR JE REIHE",
            Self::SingleTrack => "TYPE 0 · EINE SPUR",
        }
    }

    fn format(self) -> u16 {
        match self {
            Self::SingleTrack => 0,
            Self::ChainTracks | Self::LaneTracks => 1,
        }
    }
}

/// Exportiert den Song als Type 1 mit einer Spur je Kette.
pub fn export_song(project: &Project, path: &Path) -> Result<(), String> {
    export_song_as(project, path, ExportLayout::ChainTracks)
}

pub fn export_song_as(project: &Project, path: &Path, layout: ExportLayout) -> Result<(), String> {
    let bytes = render_song(project, layout)?;
    fs::write(path, bytes)
        .map_err(|error| format!("MIDI-Datei konnte nicht geschrieben werden: {error}"))
}

/// Auflösung der exportierten Dateien in Ticks pro Viertel.
pub const EXPORT_PPQ: u16 = PPQ;

/// Alle Note-On/Off des Songs, wie der Export sie schreibt, als
/// (Tick, Daten) nach Zeit sortiert. Damit lässt sich prüfen, ob eine andere
/// Wiedergabe (etwa das Plug-in) Note für Note dasselbe spielt.
pub fn song_note_events(project: &Project) -> Result<Vec<(u64, [u8; 3])>, String> {
    if project.song_clips.is_empty() {
        return Err("Der Song enthält noch keine Clips".to_owned());
    }
    let mut notes = Vec::new();
    for chain_index in 0..project.chains.len() {
        let (events, _) = chain_events(project, chain_index)?;
        notes.extend(events.into_iter().filter_map(|event| {
            let is_note = event.data.len() == 3 && matches!(event.data[0] & 0xF0, 0x80 | 0x90);
            is_note.then(|| (event.tick, [event.data[0], event.data[1], event.data[2]]))
        }));
    }
    notes.sort();
    Ok(notes)
}

fn render_song(project: &Project, layout: ExportLayout) -> Result<Vec<u8>, String> {
    if project.song_clips.is_empty() {
        return Err("Der Song enthält noch keine Clips".to_owned());
    }
    let mut chains = Vec::new();
    for chain_index in 0..project.chains.len() {
        chains.push(chain_events(project, chain_index)?);
    }
    let tracks = match layout {
        ExportLayout::ChainTracks => {
            let mut tracks = vec![tempo_track(project.bpm)];
            for (events, end) in chains {
                tracks.push(encode_track(events, end)?);
            }
            tracks
        }
        ExportLayout::LaneTracks => {
            let mut tracks = vec![tempo_track(project.bpm)];
            for (chain_index, (events, end)) in chains.into_iter().enumerate() {
                for events in split_by_lane(project, chain_index, events) {
                    tracks.push(encode_track(events, end)?);
                }
            }
            tracks
        }
        ExportLayout::SingleTrack => {
            let end = chains.iter().map(|(_, end)| *end).max().unwrap_or(0);
            let mut events = tempo_events(project.bpm);
            for (chain_events, _) in chains {
                // Kettennamen gehören in Type 0 nicht in die einzige Spur.
                events.extend(
                    chain_events
                        .into_iter()
                        .filter(|event| !event.data.starts_with(&[0xFF, 0x03])),
                );
            }
            events.sort_by_key(|event| (event.tick, event.order));
            vec![encode_track(events, end)?]
        }
    };
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"MThd");
    bytes.extend_from_slice(&6u32.to_be_bytes());
    bytes.extend_from_slice(&layout.format().to_be_bytes());
    bytes.extend_from_slice(&(tracks.len() as u16).to_be_bytes());
    bytes.extend_from_slice(&PPQ.to_be_bytes());
    let track_count = tracks.len();
    for track in tracks {
        bytes.extend_from_slice(b"MTrk");
        bytes.extend_from_slice(&(track.len() as u32).to_be_bytes());
        bytes.extend_from_slice(&track);
    }
    validate_smf(&bytes, layout.format(), track_count)?;
    Ok(bytes)
}

/// Verteilt die Ereignisse einer Kette auf je eine Spur pro Reihe. Reihen
/// ohne Noten entfallen. Programmwechsel und Automation landen in der ersten
/// Spur der Kette, damit sie nicht mehrfach gesendet werden.
fn split_by_lane(project: &Project, chain_index: usize, events: Vec<Event>) -> Vec<Vec<Event>> {
    let chain = &project.chains[chain_index];
    let mut order: Vec<usize> = Vec::new();
    for event in &events {
        if let Some(lane) = event.lane
            && !order.contains(&lane)
        {
            order.push(lane);
        }
    }
    // Reihen der Kette in ihrer gewohnten Reihenfolge, Gäste aus
    // Patternwechseln dahinter.
    order.sort_by_key(|lane| {
        chain
            .lane_ids
            .iter()
            .position(|id| id == lane)
            .unwrap_or(usize::MAX)
    });
    if order.is_empty() {
        return vec![events];
    }
    let mut tracks: Vec<Vec<Event>> = order
        .iter()
        .map(|lane| {
            let lane_name = project
                .lanes
                .get(*lane)
                .map_or_else(|| format!("REIHE {}", lane + 1), |lane| lane.name.clone());
            let mut track = Vec::new();
            add_text(
                &mut track,
                0,
                0x03,
                &format!("{} · {lane_name}", chain.name),
            );
            track
        })
        .collect();
    for event in events {
        match event.lane {
            Some(lane) => {
                let index = order.iter().position(|id| *id == lane).unwrap_or(0);
                tracks[index].push(event);
            }
            None if event.data.starts_with(&[0xFF, 0x03]) => {}
            None => tracks[0].push(event),
        }
    }
    for track in &mut tracks {
        track.sort_by_key(|event| (event.tick, event.order));
    }
    tracks
}

fn validate_smf(bytes: &[u8], format: u16, expected_tracks: usize) -> Result<(), String> {
    if bytes.len() < 14
        || &bytes[..4] != b"MThd"
        || u32::from_be_bytes(bytes[4..8].try_into().unwrap_or_default()) != 6
    {
        return Err("Interne MIDI-Prüfung: ungültiger Header".to_owned());
    }
    if u16::from_be_bytes([bytes[8], bytes[9]]) != format
        || usize::from(u16::from_be_bytes([bytes[10], bytes[11]])) != expected_tracks
        || u16::from_be_bytes([bytes[12], bytes[13]]) != PPQ
    {
        return Err("Interne MIDI-Prüfung: Format, Spurzahl oder PPQ stimmen nicht".to_owned());
    }
    let mut cursor = 14usize;
    let mut tracks = 0usize;
    while cursor < bytes.len() {
        if cursor + 8 > bytes.len() || &bytes[cursor..cursor + 4] != b"MTrk" {
            return Err("Interne MIDI-Prüfung: beschädigter Track-Chunk".to_owned());
        }
        let length =
            u32::from_be_bytes(bytes[cursor + 4..cursor + 8].try_into().unwrap_or_default())
                as usize;
        cursor += 8;
        let end = cursor
            .checked_add(length)
            .ok_or("Interne MIDI-Prüfung: Track zu groß")?;
        if end > bytes.len() || length < 4 || !bytes[cursor..end].ends_with(&[0xFF, 0x2F, 0]) {
            return Err("Interne MIDI-Prüfung: Trackende fehlt".to_owned());
        }
        cursor = end;
        tracks += 1;
    }
    if tracks != expected_tracks {
        return Err("Interne MIDI-Prüfung: Trackzahl weicht ab".to_owned());
    }
    Ok(())
}

/// Songname, Tempo und 4/4-Taktart als Ereignisse auf Tick 0.
fn tempo_events(bpm: f32) -> Vec<Event> {
    let micros = (60_000_000.0 / bpm.clamp(20.0, 400.0)).round() as u32;
    let mut events = Vec::new();
    add_text(&mut events, 0, 0x03, "KLAUS");
    let mut tempo = vec![0xFF, 0x51, 3];
    tempo.extend_from_slice(&micros.to_be_bytes()[1..]);
    for data in [tempo, vec![0xFF, 0x58, 4, 4, 2, 24, 8]] {
        events.push(Event {
            tick: 0,
            order: 0,
            data,
            lane: None,
        });
    }
    events
}

fn tempo_track(bpm: f32) -> Vec<u8> {
    let mut track = Vec::new();
    for event in tempo_events(bpm) {
        track.push(0);
        track.extend_from_slice(&event.data);
    }
    track.extend_from_slice(&[0, 0xFF, 0x2F, 0]);
    track
}

#[cfg(test)]
fn render_chain(project: &Project, chain_index: usize) -> Result<Vec<u8>, String> {
    let (events, end) = chain_events(project, chain_index)?;
    encode_track(events, end)
}

/// Alle Ereignisse einer Kette über den ganzen Song, sortiert, plus Endtick.
fn chain_events(project: &Project, chain_index: usize) -> Result<(Vec<Event>, u64), String> {
    let chain = project.chains.get(chain_index).ok_or("Unbekannte Kette")?;
    let chain_name = chain.name.clone();
    let channel = chain.route.channel.clamp(1, 16) - 1;
    let sound = chain.route.sound.clone();
    let mut events = Vec::new();
    add_text(&mut events, 0, 0x03, &chain_name);
    if sound.enabled {
        if let Some(msb) = sound.bank_msb {
            events.push(Event {
                tick: 0,
                order: 0,
                data: vec![0xB0 | channel, 0, msb],
                lane: None,
            });
        }
        if let Some(lsb) = sound.bank_lsb {
            events.push(Event {
                tick: 0,
                order: 0,
                data: vec![0xB0 | channel, 32, lsb],
                lane: None,
            });
        }
        events.push(Event {
            tick: 0,
            order: 0,
            data: vec![0xC0 | channel, sound.program],
            lane: None,
        });
    }
    let mut state = project.clone();
    let mut live_skips = BTreeSet::new();
    let mut clip_start = 0u64;
    let mut sequence_position = 0u64;
    let mut random_state = 58_u64
        .wrapping_add(chain_index as u64)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15);
    for clip in &project.song_clips {
        let clip_ticks = clip.total_pulses() * 20;
        let clip_end = clip_start + clip_ticks;
        if clip.transition == ClipTransition::Restart {
            sequence_position = 0;
        }
        let actions = clip_actions(project, clip.source, clip.total_pulses());
        let mut action_cursor = 0usize;
        let mut tick = 0u64;
        while tick < clip_ticks {
            let pulse = tick / 20;
            while let Some((action_pulse, action)) = actions.get(action_cursor) {
                if *action_pulse > pulse {
                    break;
                }
                apply_action(&mut state, &mut live_skips, action.clone());
                action_cursor += 1;
            }

            let Some(current_chain) = state.chains.get(chain_index).cloned() else {
                break;
            };
            let playable: Vec<usize> = (0..current_chain.lane_ids.len() * STEPS_PER_LANE)
                .filter(|flat| {
                    let lane_offset = flat / STEPS_PER_LANE;
                    let step_index = flat % STEPS_PER_LANE;
                    let Some(lane_id) = current_chain.lane_ids.get(lane_offset) else {
                        return false;
                    };
                    state
                        .lanes
                        .get(*lane_id)
                        .and_then(|lane| lane.steps.get(step_index))
                        .is_some_and(|step| {
                            step.state != StepState::Skip
                                && !live_skips.contains(&(*lane_id, step_index))
                        })
                })
                .collect();
            if playable.is_empty() {
                break;
            }
            let playable_index = direction_index(
                current_chain.direction,
                playable.len(),
                sequence_position,
                &mut random_state,
            );
            let flat = playable[playable_index];
            let lane_id = current_chain.lane_ids[flat / STEPS_PER_LANE];
            let step_index = flat % STEPS_PER_LANE;
            let Some(lane) = state.lanes.get(lane_id) else {
                break;
            };
            let Some(step) = lane.steps.get(step_index) else {
                break;
            };
            let step_ticks = swung_step_ticks(
                current_chain.division,
                current_chain.swing,
                sequence_position as usize,
            );
            let cycle = sequence_position / playable.len() as u64;
            if step.state == StepState::Active && step_fires(step, lane_id, step_index, cycle) {
                let ratchets = u64::from(step.ratchets.clamp(1, 8));
                let slice = (step_ticks / ratchets).max(1);
                for ratchet in 0..ratchets {
                    for note in &step.notes {
                        let pitch = if lane.kind == LaneKind::Melody {
                            (i16::from(note.pitch) + i16::from(clip.transpose)).clamp(0, 127) as u8
                        } else {
                            note.pitch
                        };
                        let on = clip_start + tick + ratchet * slice;
                        if on >= clip_end {
                            continue;
                        }
                        let off = (on
                            + ((slice as f32 * note.gate.clamp(0.05, 0.98)).round() as u64).max(1))
                        .min(clip_end);
                        events.push(Event {
                            tick: on,
                            order: 1,
                            data: vec![0x90 | channel, pitch, note.velocity],
                            lane: Some(lane_id),
                        });
                        events.push(Event {
                            tick: off,
                            order: 0,
                            data: vec![0x80 | channel, pitch, 0],
                            lane: Some(lane_id),
                        });
                    }
                }
            }
            tick += step_ticks;
            sequence_position = sequence_position.wrapping_add(1);
        }
        clip_start += clip_ticks;
    }
    // CC-Automation dieser Kette: ein Ereignis bei jeder Wertänderung, auf
    // denselben Pulsen wie in der Live-Wiedergabe (1 Puls = 20 Ticks).
    let chain_id = project.chains[chain_index].id;
    for lane in project
        .automation_lanes
        .iter()
        .filter(|lane| lane.chain_id == chain_id)
    {
        let mut last = None;
        for pulse in 0..project.song_length_pulses() {
            let Some(value) = lane.value_at(pulse) else {
                break;
            };
            if last == Some(value) {
                continue;
            }
            last = Some(value);
            events.push(Event {
                tick: pulse * 20,
                order: 0,
                data: vec![0xB0 | channel, lane.controller.min(127), value],
                lane: None,
            });
        }
    }
    events.sort_by_key(|event| (event.tick, event.order));
    Ok((events, clip_start))
}

fn clip_actions(
    project: &Project,
    source: SongClipSource,
    duration: u64,
) -> Vec<(u64, PerformanceAction)> {
    match source {
        SongClipSource::Scene { scene_id } => {
            vec![(0, PerformanceAction::SceneLaunch { scene_id })]
        }
        SongClipSource::Take { take_id } => project
            .performance_takes
            .iter()
            .find(|take| take.id == take_id)
            .map(|take| take.expanded_actions(duration))
            .unwrap_or_default(),
    }
}

fn apply_action(
    project: &mut Project,
    live_skips: &mut BTreeSet<(usize, usize)>,
    action: PerformanceAction,
) {
    match action {
        PerformanceAction::SceneLaunch { scene_id } => {
            if let Some(index) = project.scenes.iter().position(|scene| scene.id == scene_id) {
                let _ = project.apply_scene(index);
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
                live_skips.insert((lane, step));
            } else {
                live_skips.remove(&(lane, step));
            }
        }
        PerformanceAction::TransportStart | PerformanceAction::TransportStop => {}
    }
}

fn direction_index(
    direction: Direction,
    length: usize,
    position: u64,
    random_state: &mut u64,
) -> usize {
    match direction {
        Direction::Forward => position as usize % length,
        Direction::Reverse => length - 1 - position as usize % length,
        Direction::PingPong if length > 1 => {
            let phase = position as usize % (2 * length - 2);
            if phase < length {
                phase
            } else {
                2 * length - 2 - phase
            }
        }
        Direction::PingPong => 0,
        Direction::Random if position == 0 => 0,
        Direction::Random => {
            *random_state ^= *random_state >> 12;
            *random_state ^= *random_state << 25;
            *random_state ^= *random_state >> 27;
            random_state.wrapping_mul(0x2545_F491_4F6C_DD1D) as usize % length
        }
    }
}

fn division_ticks(value: StepDivision) -> u64 {
    match value {
        StepDivision::Quarter => 480,
        StepDivision::Eighth => 240,
        StepDivision::EighthTriplet => 160,
        StepDivision::Sixteenth => 120,
        StepDivision::SixteenthTriplet => 80,
        StepDivision::ThirtySecond => 60,
    }
}

fn swung_step_ticks(division: StepDivision, swing: f32, position: usize) -> u64 {
    let base = division_ticks(division) as f32;
    let swing = swing.clamp(0.5, 0.75);
    if position.is_multiple_of(2) {
        (base * 2.0 * swing).round() as u64
    } else {
        (base * 2.0 * (1.0 - swing)).round() as u64
    }
}

fn add_text(events: &mut Vec<Event>, tick: u64, kind: u8, text: &str) {
    let mut data = vec![0xFF, kind];
    write_vlq(text.len() as u64, &mut data);
    data.extend_from_slice(text.as_bytes());
    events.push(Event {
        tick,
        order: 0,
        data,
        lane: None,
    });
}
fn encode_track(events: Vec<Event>, end_tick: u64) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut last = 0;
    for event in events {
        write_vlq(event.tick.saturating_sub(last), &mut out);
        out.extend_from_slice(&event.data);
        last = event.tick;
    }
    write_vlq(end_tick.saturating_sub(last), &mut out);
    out.extend_from_slice(&[0xFF, 0x2F, 0]);
    Ok(out)
}
fn write_vlq(mut value: u64, out: &mut Vec<u8>) {
    let mut buffer = [0u8; 10];
    let mut index = 9;
    buffer[index] = (value & 0x7F) as u8;
    while {
        value >>= 7;
        value != 0
    } {
        index -= 1;
        buffer[index] = ((value & 0x7F) as u8) | 0x80;
    }
    out.extend_from_slice(&buffer[index..]);
}

#[cfg(test)]
mod tests {
    use super::{ExportLayout, direction_index, export_song, render_song, swung_step_ticks};
    use crate::model::{
        Direction, PerformanceAction, PerformanceEvent, PerformanceLoop, PerformanceTake, Project,
        SongClipSource, Step, StepDivision, TrigCondition,
    };
    /// Liest Tick und Tonhöhe aller Note-Ons aus einer Spur von `render_chain`.
    fn note_ons(track: &[u8]) -> Vec<(u64, u8)> {
        let mut notes = Vec::new();
        let mut index = 0;
        let mut tick = 0;
        let read_vlq = |index: &mut usize| {
            let mut value = 0u64;
            loop {
                let byte = track[*index];
                *index += 1;
                value = (value << 7) | u64::from(byte & 0x7F);
                if byte & 0x80 == 0 {
                    return value;
                }
            }
        };
        while index < track.len() {
            tick += read_vlq(&mut index);
            let status = track[index];
            if status == 0xFF {
                index += 2;
                let length = read_vlq(&mut index) as usize;
                index += length;
            } else if matches!(status & 0xF0, 0xC0 | 0xD0) {
                index += 2;
            } else {
                if status & 0xF0 == 0x90 && track[index + 2] > 0 {
                    notes.push((tick, track[index + 1]));
                }
                index += 3;
            }
        }
        notes
    }

    #[test]
    fn ab_conditions_are_exported_in_the_same_passes_as_live() {
        let mut project = Project::demo();
        for lane in &mut project.lanes {
            lane.steps = vec![Step::rest(); 16];
        }
        project.chains[0].division = StepDivision::Sixteenth;
        project.chains[0].swing = 0.5;
        project.chains[0].direction = Direction::Forward;
        project.lanes[0].steps[0] = Step::active_with_pitch(60);
        project.lanes[0].steps[0].condition = Some(TrigCondition::new(1, 2));
        project.lanes[0].steps[8] = Step::active_with_pitch(62);
        project.sync_all_active_patterns();
        let scene_id = project.scenes[0].id;
        let clip = project.add_song_clip(SongClipSource::Scene { scene_id });
        project.song_clips[clip].bars = 4;
        project.song_clips[clip].repeats = 1;

        // Ein Durchlauf = 16 Sechzehntel = 1.920 Ticks bei 480 PPQ.
        let notes = note_ons(&super::render_chain(&project, 0).expect("Spur"));
        let conditioned: Vec<u64> = notes
            .iter()
            .filter(|(_, pitch)| *pitch == 60)
            .map(|(tick, _)| *tick)
            .collect();
        assert_eq!(conditioned, vec![0, 3840]);
        assert_eq!(notes.iter().filter(|(_, pitch)| *pitch == 62).count(), 4);
    }

    #[test]
    fn automation_is_exported_as_control_changes_on_their_ticks() {
        let mut project = Project::demo();
        let scene_id = project.scenes[0].id;
        let clip = project.add_song_clip(SongClipSource::Scene { scene_id });
        project.song_clips[clip].bars = 2;
        let lane = project.add_automation_lane(project.chains[1].id, 71);
        project.automation_lanes[lane].set_point(0, 10);
        project.automation_lanes[lane].set_point(24, 13);
        project.automation_lanes[lane].set_point(96, 13);

        let track = super::render_chain(&project, 1).expect("Spur");
        let mut index = 0;
        let mut tick = 0;
        let mut ccs = Vec::new();
        while index < track.len() {
            let mut delta = 0u64;
            loop {
                let byte = track[index];
                index += 1;
                delta = (delta << 7) | u64::from(byte & 0x7F);
                if byte & 0x80 == 0 {
                    break;
                }
            }
            tick += delta;
            let status = track[index];
            if status == 0xFF {
                let length = usize::from(track[index + 2]);
                index += 3 + length;
            } else if matches!(status & 0xF0, 0xC0 | 0xD0) {
                index += 2;
            } else {
                if status & 0xF0 == 0xB0 && track[index + 1] == 71 {
                    ccs.push((tick, track[index + 2]));
                }
                index += 3;
            }
        }
        // 10 → 13 über 24 Pulse: Änderungen bei Puls 0, 4, 12, 20 (gerundet).
        let values: Vec<u8> = ccs.iter().map(|(_, value)| *value).collect();
        assert_eq!(values, vec![10, 11, 12, 13]);
        assert_eq!(ccs[0].0, 0);
        assert!(ccs.iter().all(|(tick, _)| tick % 20 == 0), "{ccs:?}");
        assert!(ccs.last().is_some_and(|(tick, _)| *tick <= 24 * 20));
    }

    /// Zerlegt eine SMF-Datei in Format und Spuren.
    fn tracks(bytes: &[u8]) -> (u16, Vec<Vec<u8>>) {
        let format = u16::from_be_bytes([bytes[8], bytes[9]]);
        let mut cursor = 14;
        let mut tracks = Vec::new();
        while cursor < bytes.len() {
            let length =
                u32::from_be_bytes(bytes[cursor + 4..cursor + 8].try_into().unwrap()) as usize;
            tracks.push(bytes[cursor + 8..cursor + 8 + length].to_vec());
            cursor += 8 + length;
        }
        (format, tracks)
    }

    fn song() -> Project {
        let mut project = Project::demo();
        let scene_id = project.scenes[0].id;
        let clip = project.add_song_clip(SongClipSource::Scene { scene_id });
        project.song_clips[clip].bars = 2;
        project
    }

    #[test]
    fn lane_layout_splits_each_chain_into_its_playing_lanes() {
        let mut project = song();
        // Kette 1 verkettet zwei Reihen mit Noten.
        project.lanes[0].steps[0] = Step::active_with_pitch(60);
        project.lanes[1].steps[0] = Step::active_with_pitch(38);
        project.chains[0].lane_ids = vec![0, 1];
        let (_, by_chain) = tracks(&render_song(&project, ExportLayout::ChainTracks).unwrap());
        let (format, by_lane) = tracks(&render_song(&project, ExportLayout::LaneTracks).unwrap());
        assert_eq!(format, 1);
        assert!(by_lane.len() > by_chain.len(), "mehr Spuren als Ketten");
        let first: Vec<u8> = note_ons(&by_lane[1]).iter().map(|(_, p)| *p).collect();
        let second: Vec<u8> = note_ons(&by_lane[2]).iter().map(|(_, p)| *p).collect();
        assert!(first.contains(&60) && !first.contains(&38), "{first:?}");
        assert!(second.contains(&38) && !second.contains(&60), "{second:?}");
        let count = |tracks: &[Vec<u8>]| tracks.iter().map(|t| note_ons(t).len()).sum::<usize>();
        assert_eq!(
            count(&by_lane),
            count(&by_chain),
            "keine Note geht verloren"
        );
        // Jede Reihenspur hat genau einen Spurnamen und keine leeren Spuren.
        for track in &by_lane[1..] {
            assert!(!note_ons(track).is_empty() || by_lane.len() == by_chain.len());
            let names = track.windows(2).filter(|w| w == &[0xFF, 0x03]).count();
            assert!(names >= 1);
        }
        // Programmwechsel nur einmal pro Kette.
        let programs = |tracks: &[Vec<u8>]| {
            tracks[1..]
                .iter()
                .map(|t| {
                    t.windows(2)
                        .filter(|w| w[0] == 0 && w[1] & 0xF0 == 0xC0)
                        .count()
                })
                .sum::<usize>()
        };
        assert!(programs(&by_lane) <= programs(&by_chain).max(project.chains.len()));
    }

    #[test]
    fn single_track_layout_is_type_zero_with_all_notes() {
        let project = song();
        let (_, by_chain) = tracks(&render_song(&project, ExportLayout::ChainTracks).unwrap());
        let (format, single) = tracks(&render_song(&project, ExportLayout::SingleTrack).unwrap());
        assert_eq!(format, 0);
        assert_eq!(single.len(), 1);
        let chain_notes: usize = by_chain.iter().map(|t| note_ons(t).len()).sum();
        assert_eq!(note_ons(&single[0]).len(), chain_notes);
        let mut ticks: Vec<u64> = note_ons(&single[0]).iter().map(|(tick, _)| *tick).collect();
        let sorted = {
            let mut sorted = ticks.clone();
            sorted.sort_unstable();
            sorted
        };
        assert_eq!(ticks, sorted, "Ereignisse zeitlich geordnet");
        ticks.dedup();
        assert!(!ticks.is_empty());
    }

    #[test]
    fn exports_type_one_song() {
        let mut project = Project::demo();
        let scene_id = project.scenes[0].id;
        project.add_song_clip(SongClipSource::Scene { scene_id });
        let path = std::env::temp_dir().join("klaus58-export-test.mid");
        export_song(&project, &path).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[..4], b"MThd");
        assert_eq!(u16::from_be_bytes([bytes[8], bytes[9]]), 1);
        assert_eq!(
            u16::from_be_bytes([bytes[10], bytes[11]]) as usize,
            project.chains.len() + 1
        );
        let second = std::env::temp_dir().join("klaus58-export-test-2.mid");
        export_song(&project, &second).unwrap();
        assert_eq!(bytes, std::fs::read(&second).unwrap());
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(second);
    }

    #[test]
    fn directions_and_swing_are_rendered_deterministically() {
        let mut random = 58;
        assert_eq!(
            (0..4)
                .map(|n| direction_index(Direction::Forward, 4, n, &mut random))
                .collect::<Vec<_>>(),
            vec![0, 1, 2, 3]
        );
        assert_eq!(
            (0..4)
                .map(|n| direction_index(Direction::Reverse, 4, n, &mut random))
                .collect::<Vec<_>>(),
            vec![3, 2, 1, 0]
        );
        assert_eq!(
            (0..7)
                .map(|n| direction_index(Direction::PingPong, 4, n, &mut random))
                .collect::<Vec<_>>(),
            vec![0, 1, 2, 3, 2, 1, 0]
        );
        let long = swung_step_ticks(StepDivision::Sixteenth, 0.60, 0);
        let short = swung_step_ticks(StepDivision::Sixteenth, 0.60, 1);
        assert!(long > short);
        assert_eq!(long + short, 240);
    }

    #[test]
    fn take_loops_expand_actions_at_their_real_pulses() {
        let take = PerformanceTake {
            id: 0,
            name: "LOOP".to_owned(),
            events: vec![
                PerformanceEvent {
                    pulse: 24,
                    action: PerformanceAction::LiveSkip {
                        lane: 0,
                        step: 1,
                        enabled: true,
                    },
                },
                PerformanceEvent {
                    pulse: 48,
                    action: PerformanceAction::LiveSkip {
                        lane: 0,
                        step: 1,
                        enabled: false,
                    },
                },
                PerformanceEvent {
                    pulse: 96,
                    action: PerformanceAction::TransportStop,
                },
            ],
            loop_block: Some(PerformanceLoop {
                start_pulse: 24,
                end_pulse: 72,
                passes: 3,
            }),
        };
        let actions = take.expanded_actions(240);
        let pulses: Vec<_> = actions.iter().map(|(pulse, _)| *pulse).collect();
        assert!(pulses.contains(&24));
        assert!(pulses.contains(&72));
        assert!(pulses.contains(&120));
        assert!(
            !actions
                .iter()
                .any(|(_, action)| matches!(action, PerformanceAction::TransportStop))
        );
    }
}
