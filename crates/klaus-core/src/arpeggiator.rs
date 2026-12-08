//! Live-Arpeggiator.
//!
//! Die Oberfläche pflegt die gehaltenen und gelatchten Noten, der
//! Sequencer-Thread lässt den Arpeggiator laufen. Wie die Step-Engine liefert
//! [`Arpeggiator::advance`] jede Note mit ihrem genauen Zeitpunkt innerhalb des
//! übergebenen Zeitfensters, sodass sich Arp-Noten exakt vorausplanen lassen.

use std::collections::{BTreeMap, BTreeSet};

use crate::engine::division_seconds;
use crate::model::{ArpMode, ArpeggiatorSettings, Project};

/// Eine einzelne Arp-Note; Ratchets ergeben mehrere Einträge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArpNote {
    /// Sekunden nach Beginn des Zeitfensters.
    pub offset_seconds: f64,
    pub channel: u8,
    pub pitch: u8,
    pub velocity: u8,
    pub gate_seconds: f64,
}

#[derive(Debug, Clone)]
pub struct Arpeggiator {
    /// Aktuell auf dem MIDI-Eingang gehaltene Noten.
    pub held_notes: BTreeSet<u8>,
    /// Noten, die im Latch-Modus weiterklingen.
    pub latched_notes: BTreeSet<u8>,
    /// Reihenfolge, in der Noten gespielt wurden (für „wie gespielt“).
    pub note_order: Vec<u8>,
    pub velocities: BTreeMap<u8, u8>,
    /// Kette, auf der der Arpeggiator spielt: die in der Oberfläche gewählte.
    pub chain: Option<usize>,
    pub running: bool,
    elapsed: f64,
    cursor: usize,
    random_state: u64,
}

impl Default for Arpeggiator {
    fn default() -> Self {
        Self {
            held_notes: BTreeSet::new(),
            latched_notes: BTreeSet::new(),
            note_order: Vec::new(),
            velocities: BTreeMap::new(),
            chain: None,
            running: false,
            elapsed: 0.0,
            cursor: 0,
            random_state: 58,
        }
    }
}

impl Arpeggiator {
    /// Die Noten, aus denen gerade arpeggiert wird.
    pub fn active_notes(&self, latch: bool) -> BTreeSet<u8> {
        let mut active = self.held_notes.clone();
        if latch {
            active.extend(&self.latched_notes);
        }
        active
    }

    /// Leert den Latch; gehaltene Noten bleiben erhalten.
    pub fn clear_latch(&mut self) {
        self.latched_notes.clear();
        let held = &self.held_notes;
        self.note_order.retain(|pitch| held.contains(pitch));
        self.velocities.retain(|pitch, _| held.contains(pitch));
        self.running = false;
    }

    /// Lässt den Arpeggiator `delta_seconds` weiterlaufen.
    ///
    /// Startet er gerade, klingt die erste Note sofort am Fensterbeginn.
    pub fn advance(&mut self, project: &Project, delta_seconds: f64) -> Vec<ArpNote> {
        let mut notes = Vec::new();
        let Some(chain) = self.chain.and_then(|index| project.chains.get(index)) else {
            self.running = false;
            return notes;
        };
        let settings = chain.arpeggiator.clone();
        let channel = chain.route.channel.clamp(1, 16);
        if !settings.enabled {
            self.reset();
            return notes;
        }
        let sequence = build_arp_sequence(
            &self.active_notes(settings.latch),
            &self.note_order,
            settings.mode,
            settings.octaves,
        );
        if sequence.is_empty() {
            self.reset();
            return notes;
        }

        let interval = division_seconds(project.bpm, settings.division);
        let delta_seconds = delta_seconds.max(0.0);
        self.elapsed += delta_seconds;
        if !self.running {
            self.trigger(&sequence, channel, interval, &settings, 0.0, &mut notes);
            self.running = true;
        }
        while self.elapsed >= interval {
            self.elapsed -= interval;
            let offset = (delta_seconds - self.elapsed).max(0.0);
            self.trigger(&sequence, channel, interval, &settings, offset, &mut notes);
        }
        notes
    }

    fn reset(&mut self) {
        self.elapsed = 0.0;
        self.cursor = 0;
        self.running = false;
    }

    fn trigger(
        &mut self,
        sequence: &[u8],
        channel: u8,
        interval: f64,
        settings: &ArpeggiatorSettings,
        offset_seconds: f64,
        notes: &mut Vec<ArpNote>,
    ) {
        let index = if settings.mode == ArpMode::Random {
            self.random_state ^= self.random_state >> 12;
            self.random_state ^= self.random_state << 25;
            self.random_state ^= self.random_state >> 27;
            self.random_state = self.random_state.wrapping_mul(0x2545_F491_4F6C_DD1D);
            self.random_state as usize % sequence.len()
        } else {
            self.cursor % sequence.len()
        };
        let pitch = sequence[index];
        self.cursor = self.cursor.wrapping_add(1);
        let velocity = self
            .velocities
            .iter()
            .min_by_key(|(source_pitch, _)| source_pitch.abs_diff(pitch))
            .map_or(100, |(_, velocity)| *velocity);
        let ratchets = settings.ratchets.clamp(1, 8);
        let slice = interval / f64::from(ratchets);
        let gate_seconds =
            (slice * f64::from(settings.gate.clamp(0.05, 1.0))).clamp(0.001, slice * 0.98);
        for ratchet in 0..ratchets {
            notes.push(ArpNote {
                offset_seconds: offset_seconds + slice * f64::from(ratchet),
                channel,
                pitch,
                velocity,
                gate_seconds,
            });
        }
    }
}

pub fn build_arp_sequence(
    active_notes: &BTreeSet<u8>,
    played_order: &[u8],
    mode: ArpMode,
    octaves: u8,
) -> Vec<u8> {
    let mut base: Vec<u8> = if mode == ArpMode::AsPlayed {
        played_order
            .iter()
            .copied()
            .filter(|pitch| active_notes.contains(pitch))
            .collect()
    } else {
        active_notes.iter().copied().collect()
    };
    for pitch in active_notes {
        if !base.contains(pitch) {
            base.push(*pitch);
        }
    }
    if base.is_empty() {
        return Vec::new();
    }
    if mode != ArpMode::AsPlayed {
        base.sort_unstable();
    }

    let mut expanded = Vec::new();
    for octave in 0..octaves.clamp(1, 4) {
        for pitch in &base {
            let transposed = u16::from(*pitch) + u16::from(octave) * 12;
            if transposed <= 127 {
                expanded.push(transposed as u8);
            }
        }
    }
    match mode {
        ArpMode::Down => expanded.reverse(),
        ArpMode::UpDown if expanded.len() > 2 => {
            let return_path: Vec<u8> = expanded[1..expanded.len() - 1]
                .iter()
                .rev()
                .copied()
                .collect();
            expanded.extend(return_path);
        }
        ArpMode::Up | ArpMode::Random | ArpMode::AsPlayed | ArpMode::UpDown => {}
    }
    expanded
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{Arpeggiator, build_arp_sequence};
    use crate::model::{ArpMode, Project, StepDivision};

    fn arp_project() -> Project {
        let mut project = Project::demo();
        project.bpm = 120.0;
        let settings = &mut project.chains[0].arpeggiator;
        settings.enabled = true;
        settings.mode = ArpMode::Up;
        settings.latch = false;
        settings.octaves = 1;
        settings.division = StepDivision::Sixteenth;
        settings.ratchets = 1;
        project
    }

    fn holding(notes: &[u8]) -> Arpeggiator {
        let mut arp = Arpeggiator {
            chain: Some(0),
            ..Arpeggiator::default()
        };
        for pitch in notes {
            arp.held_notes.insert(*pitch);
            arp.note_order.push(*pitch);
            arp.velocities.insert(*pitch, 90);
        }
        arp
    }

    #[test]
    fn arpeggio_up_down_avoids_duplicate_turning_notes() {
        let notes = BTreeSet::from([60, 64, 67]);
        assert_eq!(
            build_arp_sequence(&notes, &[], ArpMode::UpDown, 1),
            vec![60, 64, 67, 64]
        );
    }

    #[test]
    fn arpeggio_expands_octaves_without_exceeding_midi_range() {
        let notes = BTreeSet::from([120]);
        assert_eq!(build_arp_sequence(&notes, &[], ArpMode::Up, 4), vec![120]);
    }

    #[test]
    fn as_played_preserves_input_order() {
        let notes = BTreeSet::from([60, 64, 67]);
        assert_eq!(
            build_arp_sequence(&notes, &[67, 60, 64], ArpMode::AsPlayed, 1),
            vec![67, 60, 64]
        );
    }

    #[test]
    fn notes_keep_their_grid_regardless_of_window_sizes() {
        let project = arp_project();
        let mut arp = holding(&[60, 64, 67]);
        let slices = [0.001, 0.0137, 0.0004, 0.025, 0.0031];
        let mut window_start = 0.0;
        let mut played = Vec::new();
        for index in 0..300 {
            let delta = slices[index % slices.len()];
            for note in arp.advance(&project, delta) {
                played.push((window_start + note.offset_seconds, note.pitch));
            }
            window_start += delta;
        }
        assert!(played.len() > 20);
        for (index, (time, pitch)) in played.iter().enumerate() {
            assert!((time - 0.125 * index as f64).abs() < 1e-9, "Note {index}");
            assert_eq!(*pitch, [60, 64, 67][index % 3]);
        }
    }

    #[test]
    fn ratchets_split_the_interval_evenly() {
        let mut project = arp_project();
        project.chains[0].arpeggiator.ratchets = 4;
        let mut arp = holding(&[60]);
        let notes = arp.advance(&project, 0.001);
        let offsets: Vec<f64> = notes.iter().map(|note| note.offset_seconds).collect();
        assert_eq!(offsets.len(), 4);
        for (index, offset) in offsets.iter().enumerate() {
            assert!((offset - 0.03125 * index as f64).abs() < 1e-12);
        }
    }

    #[test]
    fn releasing_all_notes_stops_and_latch_keeps_playing() {
        let mut project = arp_project();
        let mut arp = holding(&[60, 64]);
        assert!(!arp.advance(&project, 0.001).is_empty());
        arp.held_notes.clear();
        assert!(arp.advance(&project, 0.2).is_empty());
        assert!(!arp.running);

        project.chains[0].arpeggiator.latch = true;
        arp.latched_notes.insert(62);
        assert_eq!(arp.advance(&project, 0.001)[0].pitch, 62);
        arp.clear_latch();
        assert!(arp.advance(&project, 0.2).is_empty());
    }

    #[test]
    fn disabled_or_unassigned_arpeggiator_stays_silent() {
        let mut project = arp_project();
        let mut arp = holding(&[60]);
        arp.chain = None;
        assert!(arp.advance(&project, 0.5).is_empty());
        arp.chain = Some(0);
        project.chains[0].arpeggiator.enabled = false;
        assert!(arp.advance(&project, 0.5).is_empty());
    }
}
