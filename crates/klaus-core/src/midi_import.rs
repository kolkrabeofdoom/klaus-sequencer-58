//! Import von Standard-MIDI-Dateien (Type 0 und 1) als neue Szene.
//!
//! Jede Spur und jeder MIDI-Kanal darin wird ein „Part“. Ein Part landet in
//! einer Kette: gerastet auf deren Step-Teilung, ab einem wählbaren Takt, so
//! viele Steps, wie die Reihen der Kette fassen. Schlagzeug auf Kanal 10 wird
//! über das Geräteprofil der Kette auf passende Noten umgelegt.

use crate::model::{
    Chain, DeviceProfile, LaneKind, NoteEvent, Project, STEPS_PER_LANE, Step, StepDivision,
    StepState,
};

/// Größte Datei, die gelesen wird; schützt vor versehentlich gewählten Riesen.
const MAX_FILE_BYTES: usize = 16 * 1024 * 1024;
pub const DRUM_CHANNEL: u8 = 10;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedNote {
    pub tick: u64,
    pub length: u64,
    pub pitch: u8,
    pub velocity: u8,
}

/// Noten einer Spur auf einem MIDI-Kanal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedPart {
    pub name: String,
    /// MIDI-Kanal 1–16.
    pub channel: u8,
    pub notes: Vec<ImportedNote>,
}

impl ImportedPart {
    pub fn is_drums(&self) -> bool {
        self.channel == DRUM_CHANNEL
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImportedSong {
    pub format: u16,
    /// Ticks pro Viertel.
    pub ppq: u16,
    /// Erstes Tempo der Datei, falls vorhanden.
    pub bpm: Option<f32>,
    pub parts: Vec<ImportedPart>,
}

impl ImportedSong {
    /// Anzahl angefangener 4/4-Takte.
    pub fn bars(&self) -> u64 {
        let end = self
            .parts
            .iter()
            .flat_map(|part| &part.notes)
            .map(|note| note.tick + note.length.max(1))
            .max()
            .unwrap_or(0);
        end.div_ceil(u64::from(self.ppq) * 4).max(1)
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    cursor: usize,
}

impl<'a> Reader<'a> {
    fn byte(&mut self) -> Result<u8, String> {
        let byte = *self
            .bytes
            .get(self.cursor)
            .ok_or("MIDI-Datei endet mitten in einem Ereignis")?;
        self.cursor += 1;
        Ok(byte)
    }

    fn take(&mut self, length: usize) -> Result<&'a [u8], String> {
        let end = self
            .cursor
            .checked_add(length)
            .filter(|end| *end <= self.bytes.len())
            .ok_or("MIDI-Datei ist abgeschnitten")?;
        let slice = &self.bytes[self.cursor..end];
        self.cursor = end;
        Ok(slice)
    }

    fn vlq(&mut self) -> Result<u64, String> {
        let mut value = 0u64;
        for _ in 0..4 {
            let byte = self.byte()?;
            value = (value << 7) | u64::from(byte & 0x7F);
            if byte & 0x80 == 0 {
                return Ok(value);
            }
        }
        Err("Ungültige Längenangabe in der MIDI-Datei".to_owned())
    }

    fn done(&self) -> bool {
        self.cursor >= self.bytes.len()
    }
}

/// Liest eine Standard-MIDI-Datei.
pub fn parse(bytes: &[u8]) -> Result<ImportedSong, String> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err("MIDI-Datei ist größer als 16 MB".to_owned());
    }
    let mut reader = Reader { bytes, cursor: 0 };
    if reader.take(4)? != b"MThd" {
        return Err("Keine Standard-MIDI-Datei (MThd fehlt)".to_owned());
    }
    let header_length = u32::from_be_bytes(reader.take(4)?.try_into().unwrap_or_default());
    if header_length < 6 {
        return Err("MIDI-Header ist zu kurz".to_owned());
    }
    let header = reader.take(header_length as usize)?;
    let format = u16::from_be_bytes([header[0], header[1]]);
    let division = u16::from_be_bytes([header[4], header[5]]);
    if format > 2 {
        return Err(format!("Unbekanntes MIDI-Format {format}"));
    }
    if division & 0x8000 != 0 {
        return Err("SMPTE-Zeitbasis wird nicht unterstützt, nur Ticks pro Viertel".to_owned());
    }
    if division == 0 {
        return Err("MIDI-Datei hat keine Zeitauflösung".to_owned());
    }

    let mut bpm = None;
    let mut parts = Vec::new();
    let mut track_number = 0usize;
    while !reader.done() {
        let id = reader.take(4)?;
        let length = u32::from_be_bytes(reader.take(4)?.try_into().unwrap_or_default());
        let chunk = reader.take(length as usize)?;
        if id != b"MTrk" {
            // Unbekannte Chunks überspringt der Standard ausdrücklich.
            continue;
        }
        track_number += 1;
        let (name, tempo, mut track_parts) = parse_track(chunk)?;
        if bpm.is_none() {
            bpm = tempo;
        }
        let name = name.unwrap_or_else(|| format!("SPUR {track_number}"));
        let several = track_parts.len() > 1;
        for part in &mut track_parts {
            part.name = if several {
                format!("{name} · KANAL {}", part.channel)
            } else {
                name.clone()
            };
        }
        parts.extend(track_parts);
    }
    if track_number == 0 {
        return Err("MIDI-Datei enthält keine Spur".to_owned());
    }
    Ok(ImportedSong {
        format,
        ppq: division,
        bpm,
        parts,
    })
}

type TrackResult = (Option<String>, Option<f32>, Vec<ImportedPart>);

fn parse_track(chunk: &[u8]) -> Result<TrackResult, String> {
    let mut reader = Reader {
        bytes: chunk,
        cursor: 0,
    };
    let mut tick = 0u64;
    let mut running = None;
    let mut name = None;
    let mut tempo = None;
    // Offene Noten je (Kanal, Tonhöhe): Startzeit und Velocity, älteste zuerst.
    let mut open: Vec<((u8, u8), u64, u8)> = Vec::new();
    let mut notes: Vec<(u8, ImportedNote)> = Vec::new();
    let close = |open: &mut Vec<((u8, u8), u64, u8)>,
                 notes: &mut Vec<(u8, ImportedNote)>,
                 key: (u8, u8),
                 tick: u64| {
        if let Some(index) = open.iter().position(|(open_key, _, _)| *open_key == key) {
            let (_, start, velocity) = open.remove(index);
            notes.push((
                key.0,
                ImportedNote {
                    tick: start,
                    length: tick - start,
                    pitch: key.1,
                    velocity,
                },
            ));
        }
    };
    while !reader.done() {
        tick += reader.vlq()?;
        let mut status = reader.byte()?;
        match status {
            0xFF => {
                let kind = reader.byte()?;
                let length = reader.vlq()? as usize;
                let data = reader.take(length)?;
                match kind {
                    0x03 if name.is_none() => {
                        let text = String::from_utf8_lossy(data).trim().to_uppercase();
                        if !text.is_empty() {
                            name = Some(text);
                        }
                    }
                    0x51 if length == 3 && tempo.is_none() => {
                        let micros =
                            u32::from(data[0]) << 16 | u32::from(data[1]) << 8 | u32::from(data[2]);
                        if micros > 0 {
                            tempo = Some(60_000_000.0 / micros as f32);
                        }
                    }
                    0x2F => break,
                    _ => {}
                }
                continue;
            }
            0xF0 | 0xF7 => {
                let length = reader.vlq()? as usize;
                reader.take(length)?;
                running = None;
                continue;
            }
            _ => {}
        }
        let first = if status & 0x80 == 0 {
            let data = status;
            status = running.ok_or("MIDI-Datenbyte ohne Statusbyte")?;
            data
        } else {
            if status >= 0xF0 {
                return Err(format!(
                    "Unerwartetes Systemereignis {status:#04X} in einer Spur"
                ));
            }
            running = Some(status);
            reader.byte()?
        };
        let channel = (status & 0x0F) + 1;
        match status & 0xF0 {
            0xC0 | 0xD0 => {}
            kind => {
                let second = reader.byte()?;
                let key = (channel, first & 0x7F);
                match kind {
                    0x90 if second > 0 => open.push((key, tick, second.min(127))),
                    0x80 | 0x90 => close(&mut open, &mut notes, key, tick),
                    _ => {}
                }
            }
        }
    }
    // Nie beendete Noten enden mit der Spur.
    while let Some((key, _, _)) = open.first().copied() {
        close(&mut open, &mut notes, key, tick);
    }
    notes.sort_by_key(|(channel, note)| (*channel, note.tick, note.pitch));
    let mut parts: Vec<ImportedPart> = Vec::new();
    for (channel, note) in notes {
        match parts.iter_mut().find(|part| part.channel == channel) {
            Some(part) => part.notes.push(note),
            None => parts.push(ImportedPart {
                name: String::new(),
                channel,
                notes: vec![note],
            }),
        }
    }
    Ok((name, tempo, parts))
}

/// Grobe General-MIDI-Familie einer Drumnote, um zwischen Belegungen zu
/// übersetzen: 0 Kick, 1 Snare, 2 Rim, 3 Clap, 4 geschlossene HH, 5 offene HH,
/// 6 tiefes Tom, 7 mittleres Tom, 8 hohes Tom, 9 Crash, 10 Ride, 11 Cowbell,
/// 12 Tambourin, 13 Claves.
fn gm_family(pitch: u8) -> Option<u8> {
    Some(match pitch {
        35 | 36 => 0,
        38 | 40 => 1,
        37 => 2,
        39 => 3,
        42 | 44 => 4,
        46 => 5,
        41 | 43 | 45 => 6,
        47 | 48 => 7,
        50 => 8,
        49 | 52 | 55 | 57 => 9,
        51 | 53 | 59 => 10,
        56 => 11,
        54 => 12,
        75 => 13,
        _ => return None,
    })
}

/// Ersatzfamilie, wenn das Gerät die eigentliche nicht hat.
fn fallback_family(family: u8) -> Option<u8> {
    Some(match family {
        2 | 3 => 1,
        5 => 4,
        6 => 7,
        7 => 6,
        8 => 7,
        9 => 10,
        10 => 9,
        _ => return None,
    })
}

/// Legt eine GM-Drumnote auf die Belegung des Geräts um. `None`, wenn das
/// Gerät nichts Passendes hat.
pub fn map_drum_pitch(pitch: u8, profile: &DeviceProfile) -> Option<u8> {
    if profile.drum_notes.iter().any(|note| note.pitch == pitch) {
        return Some(pitch);
    }
    let find = |family: u8| {
        profile
            .drum_notes
            .iter()
            .find(|note| gm_family(note.pitch) == Some(family))
            .map(|note| note.pitch)
    };
    let family = gm_family(pitch)?;
    find(family).or_else(|| fallback_family(family).and_then(find))
}

/// Länge eines Steps in Ticks der Datei.
fn step_ticks(ppq: u16, division: StepDivision) -> f64 {
    let quarter = f64::from(ppq);
    match division {
        StepDivision::Quarter => quarter,
        StepDivision::Eighth => quarter / 2.0,
        StepDivision::EighthTriplet => quarter / 3.0,
        StepDivision::Sixteenth => quarter / 4.0,
        StepDivision::SixteenthTriplet => quarter / 6.0,
        StepDivision::ThirtySecond => quarter / 8.0,
    }
}

/// Ergebnis für eine Kette: Steps je Reihe plus Zählung.
#[derive(Debug, Clone, PartialEq)]
pub struct ChainImport {
    pub lane_steps: Vec<Vec<Step>>,
    pub placed: usize,
    pub skipped: usize,
}

/// Rastet einen Part auf die Steps einer Kette, beginnend bei `start_bar`
/// (ab 0, 4/4). Noten außerhalb des Fensters und Drumnoten ohne Gegenstück im
/// Geräteprofil zählen als übersprungen.
pub fn chain_steps(
    song: &ImportedSong,
    part: &ImportedPart,
    chain: &Chain,
    start_bar: u32,
) -> ChainImport {
    let lanes = chain.lane_ids.len().max(1);
    let capacity = lanes * STEPS_PER_LANE;
    let mut steps = vec![Step::rest(); capacity];
    let step_length = step_ticks(song.ppq, chain.division);
    let start = u64::from(start_bar) * u64::from(song.ppq) * 4;
    let profile = if part.is_drums() {
        chain.device_profile.as_ref()
    } else {
        None
    };
    let mut placed = 0;
    let mut skipped = 0;
    for note in &part.notes {
        let position = (note.tick as f64 - start as f64) / step_length;
        let index = position.round();
        if index < 0.0 || index >= capacity as f64 {
            skipped += 1;
            continue;
        }
        let pitch = match profile {
            Some(profile) => match map_drum_pitch(note.pitch, profile) {
                Some(pitch) => pitch,
                None => {
                    skipped += 1;
                    continue;
                }
            },
            None => note.pitch,
        };
        let step = &mut steps[index as usize];
        let gate = (note.length as f64 / step_length).clamp(0.05, 0.98) as f32;
        let velocity = note.velocity.clamp(1, 127);
        match step
            .notes
            .iter_mut()
            .find(|existing| existing.pitch == pitch)
        {
            Some(existing) => {
                existing.velocity = existing.velocity.max(velocity);
                existing.gate = existing.gate.max(gate);
            }
            None => step.notes.push(NoteEvent {
                pitch,
                velocity,
                gate,
            }),
        }
        step.state = StepState::Active;
        placed += 1;
    }
    ChainImport {
        lane_steps: steps.chunks(STEPS_PER_LANE).map(<[Step]>::to_vec).collect(),
        placed,
        skipped,
    }
}

/// Schlägt für jede Kette einen Part vor: Schlagzeug-Parts in Drumketten,
/// die übrigen in Melodieketten, jeweils in Dateireihenfolge. Parts, für die
/// keine passende Kette frei ist, nehmen danach die restlichen Ketten.
pub fn suggest_assignment(song: &ImportedSong, project: &Project) -> Vec<Option<usize>> {
    let drum_chain = |chain: &Chain| {
        chain
            .lane_ids
            .first()
            .and_then(|id| project.lanes.get(*id))
            .is_some_and(|lane| lane.kind == LaneKind::Drums)
    };
    let mut assignment = vec![None; project.chains.len()];
    let mut used = vec![false; song.parts.len()];
    for (part_index, part) in song.parts.iter().enumerate() {
        let slot = project
            .chains
            .iter()
            .enumerate()
            .position(|(index, chain)| {
                assignment[index].is_none() && drum_chain(chain) == part.is_drums()
            });
        if let Some(slot) = slot {
            assignment[slot] = Some(part_index);
            used[part_index] = true;
        }
    }
    for (part_index, _) in song.parts.iter().enumerate() {
        if used[part_index] {
            continue;
        }
        if let Some(slot) = assignment.iter().position(Option::is_none) {
            assignment[slot] = Some(part_index);
            used[part_index] = true;
        }
    }
    assignment
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImportReport {
    pub scene_index: usize,
    pub placed: usize,
    pub skipped: usize,
}

/// Legt für jede Kette ein neues Pattern an (leer, wenn ihr kein Part
/// zugeordnet ist) und fasst sie in einer neuen Szene zusammen.
pub fn import_scene(
    project: &mut Project,
    song: &ImportedSong,
    assignment: &[Option<usize>],
    start_bar: u32,
    take_tempo: bool,
    name: &str,
) -> Result<ImportReport, String> {
    if assignment.iter().all(Option::is_none) {
        return Err("Keiner Kette ist eine Spur zugeordnet".to_owned());
    }
    project.sync_all_active_patterns();
    let mut placed = 0;
    let mut skipped = 0;
    let name = name.trim().to_uppercase();
    for chain_index in 0..project.chains.len() {
        let chain = project.chains[chain_index].clone();
        let part = assignment
            .get(chain_index)
            .copied()
            .flatten()
            .and_then(|index| song.parts.get(index));
        let lane_steps = match part {
            Some(part) => {
                let result = chain_steps(song, part, &chain, start_bar);
                placed += result.placed;
                skipped += result.skipped;
                result.lane_steps
            }
            None => vec![vec![Step::rest(); STEPS_PER_LANE]; chain.lane_ids.len()],
        };
        project.add_chain_pattern(chain_index, format!("{name} · {}", chain.name), lane_steps)?;
    }
    if take_tempo && let Some(bpm) = song.bpm {
        project.bpm = bpm.clamp(20.0, 300.0);
    }
    let scene_index = project.add_scene(name);
    Ok(ImportReport {
        scene_index,
        placed,
        skipped,
    })
}

#[cfg(test)]
mod tests {
    use super::{chain_steps, import_scene, map_drum_pitch, parse, suggest_assignment};
    use crate::midi_export::{ExportLayout, export_song_as};
    use crate::model::{DeviceProfile, Project, SongClipSource, StepState};

    /// Baut eine Datei aus Spuren roher Ereignisbytes (mit Deltazeiten).
    fn smf(format: u16, ppq: u16, tracks: &[&[u8]]) -> Vec<u8> {
        let mut bytes = b"MThd".to_vec();
        bytes.extend_from_slice(&6u32.to_be_bytes());
        bytes.extend_from_slice(&format.to_be_bytes());
        bytes.extend_from_slice(&(tracks.len() as u16).to_be_bytes());
        bytes.extend_from_slice(&ppq.to_be_bytes());
        for track in tracks {
            bytes.extend_from_slice(b"MTrk");
            bytes.extend_from_slice(&(track.len() as u32).to_be_bytes());
            bytes.extend_from_slice(track);
        }
        bytes
    }

    #[test]
    fn parses_running_status_zero_velocity_offs_and_splits_channels() {
        // Type 0, 96 PPQ: Name, Tempo 120, Kanal 1 Note 60 mit Running
        // Status und Velocity-0-Off, Kanal 10 Kick.
        let track: &[u8] = &[
            0, 0xFF, 0x03, 4, b'd', b'e', b'm', b'o', //
            0, 0xFF, 0x51, 3, 0x07, 0xA1, 0x20, //
            0, 0x90, 60, 100, //
            24, 60, 0, //
            0, 0x99, 36, 110, //
            12, 0x89, 36, 0, //
            0, 0xFF, 0x2F, 0,
        ];
        let song = parse(&smf(0, 96, &[track])).unwrap();
        assert_eq!(song.ppq, 96);
        assert_eq!(song.bpm.map(f32::round), Some(120.0));
        assert_eq!(song.parts.len(), 2);
        assert_eq!(song.parts[0].name, "DEMO · KANAL 1");
        assert_eq!(song.parts[0].notes[0].length, 24);
        assert!(song.parts[1].is_drums());
        assert_eq!(song.parts[1].notes[0].velocity, 110);
    }

    #[test]
    fn rejects_broken_files_without_panicking() {
        assert!(parse(b"RIFF").is_err());
        assert!(parse(&smf(1, 0x8000 | 25, &[&[0, 0xFF, 0x2F, 0]])).is_err());
        let mut cut = smf(1, 96, &[&[0, 0x90, 60, 100, 0, 0xFF, 0x2F, 0]]);
        cut.truncate(cut.len() - 5);
        assert!(parse(&cut).is_err());
        assert!(
            parse(&smf(1, 96, &[&[0, 60, 100]])).is_err(),
            "Daten ohne Status"
        );
    }

    #[test]
    fn drum_notes_follow_the_device_profile() {
        let tr06 = DeviceProfile::roland_tr06();
        assert_eq!(map_drum_pitch(36, &tr06), Some(36));
        assert_eq!(map_drum_pitch(35, &tr06), Some(36), "Acoustic Kick → Kick");
        assert_eq!(
            map_drum_pitch(44, &tr06),
            Some(42),
            "Pedal-HH → geschlossene HH"
        );
        assert_eq!(map_drum_pitch(39, &tr06), Some(38), "Clap fehlt → Snare");
        assert_eq!(map_drum_pitch(81, &tr06), None);
    }

    #[test]
    fn exported_scene_comes_back_step_for_step() {
        let mut project = Project::demo();
        for lane in &mut project.lanes {
            for step in &mut lane.steps {
                step.probability = 100;
                step.ratchets = 1;
                step.condition = None;
                // Skips verkürzen die Kette; in einer Datei gibt es sie nicht.
                if step.state == StepState::Skip {
                    step.state = StepState::Rest;
                }
            }
        }
        for chain in &mut project.chains {
            chain.swing = 0.5;
        }
        project.sync_all_active_patterns();
        let scene_id = project.scenes[0].id;
        let clip = project.add_song_clip(SongClipSource::Scene { scene_id });
        project.song_clips[clip].bars = 1;
        project.song_clips[clip].repeats = 1;
        let path = std::env::temp_dir().join(format!("klaus58-import-{}.mid", std::process::id()));
        export_song_as(&project, &path, ExportLayout::ChainTracks).unwrap();
        let song = parse(&std::fs::read(&path).unwrap()).unwrap();
        let _ = std::fs::remove_file(&path);

        let assignment = suggest_assignment(&song, &project);
        let mut target = project.clone();
        let report = import_scene(&mut target, &song, &assignment, 0, true, "rückweg").unwrap();
        assert_eq!(target.scenes[report.scene_index].name, "RÜCKWEG");
        assert_eq!(report.skipped, 0);

        // Jede Reihe mit Noten muss nach dem Import dieselben aktiven Steps
        // und Tonhöhen haben wie vorher.
        for (chain_index, chain) in project.chains.iter().enumerate() {
            let Some(part) = assignment[chain_index] else {
                continue;
            };
            let imported = chain_steps(&song, &song.parts[part], chain, 0);
            let original = &project.lanes[chain.lane_ids[0]].steps;
            let pitches = |steps: &[crate::model::Step]| -> Vec<Vec<u8>> {
                steps
                    .iter()
                    .map(|step| {
                        let mut pitches: Vec<u8> = if step.state == StepState::Active {
                            step.notes.iter().map(|note| note.pitch).collect()
                        } else {
                            Vec::new()
                        };
                        pitches.sort_unstable();
                        pitches.dedup();
                        pitches
                    })
                    .collect()
            };
            assert_eq!(
                pitches(&imported.lane_steps[0]),
                pitches(original),
                "Kette {}",
                chain.name
            );
        }
    }

    #[test]
    fn start_bar_and_capacity_limit_the_window() {
        // Zwei Noten bei 4 PPQ: Anfang von Takt 1 und Takt 2.
        let track: &[u8] = &[
            0, 0x90, 60, 90, 1, 0x80, 60, 0, //
            15, 0x90, 62, 90, 1, 0x80, 62, 0, //
            0, 0xFF, 0x2F, 0,
        ];
        let song = parse(&smf(1, 4, &[track])).unwrap();
        let project = Project::demo();
        let chain = &project.chains[0];
        let first = chain_steps(&song, &song.parts[0], chain, 0);
        assert_eq!(
            (first.placed, first.skipped),
            (1, 1),
            "eine Reihe = ein Takt"
        );
        let second = chain_steps(&song, &song.parts[0], chain, 1);
        assert_eq!((second.placed, second.skipped), (1, 1));
        assert_eq!(second.lane_steps[0][0].notes[0].pitch, 62);
        assert_eq!(song.bars(), 2);
    }
}
