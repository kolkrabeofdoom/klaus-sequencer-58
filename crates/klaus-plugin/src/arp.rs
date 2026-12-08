//! Der Arpeggiator im Audio-Thread des Plug-ins.
//!
//! Er spielt genauso wie der Arpeggiator der App (`klaus_core::arpeggiator`),
//! hält seine Noten aber in festen Feldern statt in Mengen und Maps: So
//! fordert er beim Spielen keinen Speicher an. Ein Test vergleicht beide Note
//! für Note.
//!
//! Gefüttert wird er direkt mit den Noten vom Eingang der DAW, auf das
//! Sample genau und auch bei geschlossenem Fenster.

use klaus_core::arpeggiator::ArpNote;
use klaus_core::engine::division_seconds;
use klaus_core::midi_message::{note_off, note_on};
use klaus_core::model::{ArpMode, ArpeggiatorSettings, Project};

use crate::player::OutEvent;

const KEYS: usize = 128;
/// Höchstens 128 Tasten in bis zu vier Oktaven.
const MAX_SEQUENCE: usize = KEYS * 4;

/// Notenvorrat und Lauf des Arpeggiators, ohne Speicheranforderung.
#[derive(Clone)]
pub struct LiveArp {
    held: [bool; KEYS],
    latched: [bool; KEYS],
    /// Anschlagstärke je Taste; `None`, wenn die Taste keine mehr hat.
    velocity: [Option<u8>; KEYS],
    /// Reihenfolge, in der Tasten gespielt wurden (für „wie gespielt“).
    order: [u8; KEYS],
    order_len: usize,
    pub running: bool,
    elapsed: f64,
    cursor: usize,
    random_state: u64,
    sequence: [u8; MAX_SEQUENCE],
    sequence_len: usize,
}

impl Default for LiveArp {
    fn default() -> Self {
        Self {
            held: [false; KEYS],
            latched: [false; KEYS],
            velocity: [None; KEYS],
            order: [0; KEYS],
            order_len: 0,
            running: false,
            elapsed: 0.0,
            cursor: 0,
            random_state: 58,
            sequence: [0; MAX_SEQUENCE],
            sequence_len: 0,
        }
    }
}

impl LiveArp {
    /// Taste gedrückt; wie `handle_midi_input` der App.
    pub fn note_on(&mut self, pitch: u8, velocity: u8, latch: bool) {
        let key = usize::from(pitch.min(127));
        self.held[key] = true;
        self.velocity[key] = Some(velocity);
        if !self.order[..self.order_len].contains(&(key as u8)) && self.order_len < KEYS {
            self.order[self.order_len] = key as u8;
            self.order_len += 1;
        }
        if latch {
            self.latched[key] = true;
        }
    }

    /// Taste losgelassen; im Latch-Modus bleibt sie im Vorrat.
    pub fn note_off(&mut self, pitch: u8, latch: bool) {
        let key = usize::from(pitch.min(127));
        self.held[key] = false;
        if !latch {
            self.remove_from_order(key as u8);
            self.velocity[key] = None;
        }
    }

    /// Leert den Latch; gehaltene Noten bleiben erhalten.
    pub fn clear_latch(&mut self) {
        self.latched = [false; KEYS];
        let held = self.held;
        let mut kept = 0;
        for index in 0..self.order_len {
            let pitch = self.order[index];
            if held[usize::from(pitch)] {
                self.order[kept] = pitch;
                kept += 1;
            }
        }
        self.order_len = kept;
        for (key, velocity) in self.velocity.iter_mut().enumerate() {
            if !held[key] {
                *velocity = None;
            }
        }
        self.running = false;
    }

    fn remove_from_order(&mut self, pitch: u8) {
        let mut kept = 0;
        for index in 0..self.order_len {
            if self.order[index] != pitch {
                self.order[kept] = self.order[index];
                kept += 1;
            }
        }
        self.order_len = kept;
    }

    fn reset(&mut self) {
        self.elapsed = 0.0;
        self.cursor = 0;
        self.running = false;
    }

    fn is_active(&self, key: usize, latch: bool) -> bool {
        self.held[key] || (latch && self.latched[key])
    }

    /// Wie `build_arp_sequence` der App, nur in das feste Feld.
    fn build_sequence(&mut self, settings: &ArpeggiatorSettings) {
        let latch = settings.latch;
        let mut base = [0_u8; KEYS];
        let mut base_len = 0;
        let mut in_base = [false; KEYS];
        if settings.mode == ArpMode::AsPlayed {
            for index in 0..self.order_len {
                let pitch = self.order[index];
                if self.is_active(usize::from(pitch), latch) && !in_base[usize::from(pitch)] {
                    base[base_len] = pitch;
                    in_base[usize::from(pitch)] = true;
                    base_len += 1;
                }
            }
        }
        for (key, seen) in in_base.iter_mut().enumerate() {
            if !*seen && self.is_active(key, latch) {
                base[base_len] = key as u8;
                *seen = true;
                base_len += 1;
            }
        }
        if settings.mode != ArpMode::AsPlayed {
            base[..base_len].sort_unstable();
        }

        let mut len = 0;
        for octave in 0..settings.octaves.clamp(1, 4) {
            for &pitch in &base[..base_len] {
                let transposed = u16::from(pitch) + u16::from(octave) * 12;
                if transposed <= 127 {
                    self.sequence[len] = transposed as u8;
                    len += 1;
                }
            }
        }
        match settings.mode {
            ArpMode::Down => self.sequence[..len].reverse(),
            ArpMode::UpDown if len > 2 => {
                // Rückweg ohne die beiden Wendetöne.
                let forward = len;
                for index in (1..forward - 1).rev() {
                    if len < MAX_SEQUENCE {
                        self.sequence[len] = self.sequence[index];
                        len += 1;
                    }
                }
            }
            _ => {}
        }
        self.sequence_len = len;
    }

    /// Lässt den Arpeggiator `delta_seconds` weiterlaufen; wie `advance` der App.
    pub fn advance_into(
        &mut self,
        project: &Project,
        chain: Option<usize>,
        delta_seconds: f64,
        notes: &mut Vec<ArpNote>,
    ) {
        let Some(chain) = chain.and_then(|index| project.chains.get(index)) else {
            self.running = false;
            return;
        };
        let settings = &chain.arpeggiator;
        let channel = chain.route.channel.clamp(1, 16);
        if !settings.enabled {
            self.reset();
            return;
        }
        self.build_sequence(settings);
        if self.sequence_len == 0 {
            self.reset();
            return;
        }
        let interval = division_seconds(project.bpm, settings.division);
        let delta_seconds = delta_seconds.max(0.0);
        self.elapsed += delta_seconds;
        if !self.running {
            self.trigger(channel, interval, settings, 0.0, notes);
            self.running = true;
        }
        while self.elapsed >= interval {
            self.elapsed -= interval;
            let offset = (delta_seconds - self.elapsed).max(0.0);
            self.trigger(channel, interval, settings, offset, notes);
        }
    }

    fn trigger(
        &mut self,
        channel: u8,
        interval: f64,
        settings: &ArpeggiatorSettings,
        offset_seconds: f64,
        notes: &mut Vec<ArpNote>,
    ) {
        let len = self.sequence_len;
        let index = if settings.mode == ArpMode::Random {
            self.random_state ^= self.random_state >> 12;
            self.random_state ^= self.random_state << 25;
            self.random_state ^= self.random_state >> 27;
            self.random_state = self.random_state.wrapping_mul(0x2545_F491_4F6C_DD1D);
            self.random_state as usize % len
        } else {
            self.cursor % len
        };
        let pitch = self.sequence[index];
        self.cursor = self.cursor.wrapping_add(1);
        // Anschlag der nächstgelegenen Taste, bei Gleichstand der tieferen.
        let velocity = self
            .velocity
            .iter()
            .enumerate()
            .filter_map(|(key, velocity)| velocity.map(|velocity| (key as u8, velocity)))
            .min_by_key(|(key, _)| key.abs_diff(pitch))
            .map_or(100, |(_, velocity)| velocity);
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

/// Eine Note vom Eingang, `timing` Samples nach Blockanfang.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputNote {
    pub timing: u32,
    pub on: bool,
    pub pitch: u8,
    pub velocity: u8,
}

/// Lässt den Arpeggiator blockweise laufen und legt seine Noten aufs Sample.
pub struct ArpRunner {
    pub arp: LiveArp,
    /// Samples seit dem Start des Plug-ins.
    clock: u64,
    pending: Vec<(u64, [u8; 3])>,
    scratch: Vec<ArpNote>,
}

impl Default for ArpRunner {
    fn default() -> Self {
        Self {
            arp: LiveArp::default(),
            clock: 0,
            pending: Vec::with_capacity(256),
            scratch: Vec::with_capacity(64),
        }
    }
}

impl ArpRunner {
    /// Ist für diese Kette ein Arpeggiator an? Dann gehören die Noten vom
    /// Eingang ihm und werden nicht durchgereicht.
    pub fn active(project: &Project, chain: Option<usize>) -> bool {
        chain
            .and_then(|index| project.chains.get(index))
            .is_some_and(|chain| chain.arpeggiator.enabled)
    }

    /// Rechnet einen Block: Eingangsnoten an ihrem Sample einspeisen, Arp
    /// weiterlaufen lassen, fällige Noten an `out` anhängen.
    pub fn process(
        &mut self,
        project: &Project,
        chain: Option<usize>,
        inputs: &[InputNote],
        samples: u32,
        sample_rate: f64,
        out: &mut Vec<OutEvent>,
    ) {
        let latch = chain
            .and_then(|index| project.chains.get(index))
            .is_some_and(|chain| chain.arpeggiator.latch);
        let mut position = 0_u32;
        for input in inputs {
            let timing = input.timing.min(samples);
            self.run(project, chain, position, timing, sample_rate);
            position = timing;
            if input.on {
                self.arp.note_on(input.pitch, input.velocity, latch);
            } else {
                self.arp.note_off(input.pitch, latch);
            }
        }
        self.run(project, chain, position, samples, sample_rate);

        let block_end = self.clock + u64::from(samples);
        let first = out.len();
        let mut index = 0;
        while index < self.pending.len() {
            let (at, data) = self.pending[index];
            if at < block_end {
                out.push(OutEvent {
                    timing: at.saturating_sub(self.clock) as u32,
                    data,
                });
                self.pending.swap_remove(index);
            } else {
                index += 1;
            }
        }
        out[first..]
            .sort_unstable_by_key(|event| (event.timing, event.data[0] & 0xF0 == 0x90, event.data));
        self.clock = block_end;
    }

    fn run(
        &mut self,
        project: &Project,
        chain: Option<usize>,
        from: u32,
        to: u32,
        sample_rate: f64,
    ) {
        if to < from {
            return;
        }
        self.scratch.clear();
        let delta = f64::from(to - from) / sample_rate;
        self.arp
            .advance_into(project, chain, delta, &mut self.scratch);
        let start = self.clock + u64::from(from);
        for note in &self.scratch {
            let on = start + (note.offset_seconds * sample_rate).round() as u64;
            let off =
                start + ((note.offset_seconds + note.gate_seconds) * sample_rate).round() as u64;
            self.pending
                .push((on, note_on(note.channel, note.pitch, note.velocity)));
            self.pending
                .push((off.max(on + 1), note_off(note.channel, note.pitch)));
        }
    }

    /// Leert den Latch und beendet klingende Arp-Noten sofort.
    pub fn clear(&mut self, out: &mut Vec<OutEvent>) {
        self.arp.clear_latch();
        for (_, data) in self.pending.drain(..) {
            if data[0] & 0xF0 == 0x80 {
                out.push(OutEvent { timing: 0, data });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use klaus_core::arpeggiator::{ArpNote, Arpeggiator};
    use klaus_core::model::{ArpMode, Project, StepDivision};

    use super::{ArpRunner, InputNote, LiveArp};

    fn project(mode: ArpMode, latch: bool, octaves: u8, ratchets: u8) -> Project {
        let mut project = Project::demo();
        project.bpm = 120.0;
        let settings = &mut project.chains[0].arpeggiator;
        settings.enabled = true;
        settings.mode = mode;
        settings.latch = latch;
        settings.octaves = octaves;
        settings.division = StepDivision::Sixteenth;
        settings.ratchets = ratchets;
        settings.gate = 0.6;
        project
    }

    /// Spiegelt, was `handle_midi_input` der App mit dem Arpeggiator macht.
    fn core_on(arp: &mut Arpeggiator, pitch: u8, velocity: u8, latch: bool) {
        arp.held_notes.insert(pitch);
        arp.velocities.insert(pitch, velocity);
        if !arp.note_order.contains(&pitch) {
            arp.note_order.push(pitch);
        }
        if latch {
            arp.latched_notes.insert(pitch);
        }
    }

    fn core_off(arp: &mut Arpeggiator, pitch: u8, latch: bool) {
        arp.held_notes.remove(&pitch);
        if !latch {
            arp.note_order.retain(|note| *note != pitch);
            arp.velocities.remove(&pitch);
        }
    }

    /// Taste als (an?, Tonhöhe, Anschlag).
    type Key = (bool, u8, u8);

    /// Gleiche Bedienung für beide Arpeggiatoren, gleiche Noten erwartet.
    #[test]
    fn live_arp_plays_exactly_like_the_app_arpeggiator() {
        let script: &[(f64, Option<Key>)] = &[
            (0.0, Some((true, 64, 90))),
            (0.01, Some((true, 60, 70))),
            (0.03, Some((true, 67, 110))),
            (0.4, None),
            (0.0, Some((false, 60, 0))),
            (0.37, Some((true, 72, 50))),
            (0.5, Some((false, 64, 0))),
            (0.2, None),
            (0.0, Some((false, 67, 0))),
            (0.0, Some((false, 72, 0))),
            (0.3, Some((true, 62, 100))),
            (0.6, None),
        ];
        for mode in [
            ArpMode::Up,
            ArpMode::Down,
            ArpMode::UpDown,
            ArpMode::Random,
            ArpMode::AsPlayed,
        ] {
            for latch in [false, true] {
                for (octaves, ratchets) in [(1, 1), (3, 2), (4, 3)] {
                    let project = project(mode, latch, octaves, ratchets);
                    let mut core = Arpeggiator::default();
                    core.chain = Some(0);
                    let mut live = LiveArp::default();
                    let mut core_notes = Vec::new();
                    let mut live_notes: Vec<ArpNote> = Vec::new();
                    for (step, (delta, action)) in script.iter().enumerate() {
                        // Unruhige Fenster wie in einem echten Audio-Thread.
                        let mut remaining = *delta;
                        let mut slice = 0.0029 + step as f64 * 0.0007;
                        while remaining > 0.0 {
                            let window = remaining.min(slice);
                            core_notes.extend(core.advance(&project, window));
                            live.advance_into(&project, Some(0), window, &mut live_notes);
                            remaining -= window;
                            slice = (slice * 1.7) % 0.013 + 0.0005;
                        }
                        match action {
                            Some((true, pitch, velocity)) => {
                                core_on(&mut core, *pitch, *velocity, latch);
                                live.note_on(*pitch, *velocity, latch);
                            }
                            Some((false, pitch, _)) => {
                                core_off(&mut core, *pitch, latch);
                                live.note_off(*pitch, latch);
                            }
                            None => {}
                        }
                    }
                    if latch {
                        core.clear_latch();
                        live.clear_latch();
                        core_notes.extend(core.advance(&project, 0.3));
                        live.advance_into(&project, Some(0), 0.3, &mut live_notes);
                    }
                    assert!(core_notes.len() > 10, "{mode:?}: zu wenige Noten");
                    assert_eq!(
                        live_notes, core_notes,
                        "{mode:?}, Latch {latch}, {octaves} Oktaven, {ratchets} Ratchets"
                    );
                }
            }
        }
    }

    #[test]
    fn runner_starts_on_the_input_sample_and_keeps_the_grid() {
        let project = project(ArpMode::Up, false, 1, 1);
        let mut runner = ArpRunner::default();
        let mut out = Vec::new();
        let mut ons = Vec::new();
        for block in 0..100_u64 {
            out.clear();
            let inputs: &[InputNote] = if block == 3 {
                &[
                    InputNote {
                        timing: 100,
                        on: true,
                        pitch: 60,
                        velocity: 90,
                    },
                    InputNote {
                        timing: 100,
                        on: true,
                        pitch: 64,
                        velocity: 90,
                    },
                ]
            } else {
                &[]
            };
            runner.process(&project, Some(0), inputs, 480, 48_000.0, &mut out);
            ons.extend(
                out.iter()
                    .filter(|event| event.data[0] & 0xF0 == 0x90)
                    .map(|event| (block * 480 + u64::from(event.timing), event.data[1])),
            );
        }
        // Erster Anschlag am Sample der Taste, dann alle 6000 Samples.
        assert_eq!(ons[0], (3 * 480 + 100, 60));
        for (index, (at, pitch)) in ons.iter().enumerate() {
            assert_eq!(*at, 3 * 480 + 100 + index as u64 * 6000, "Note {index}");
            assert_eq!(*pitch, [60, 64][index % 2]);
        }
    }

    #[test]
    fn disabled_arp_takes_no_input_and_stays_silent() {
        let mut project = project(ArpMode::Up, false, 1, 1);
        project.chains[0].arpeggiator.enabled = false;
        assert!(!ArpRunner::active(&project, Some(0)));
        let mut runner = ArpRunner::default();
        let mut out = Vec::new();
        runner.process(
            &project,
            Some(0),
            &[InputNote {
                timing: 0,
                on: true,
                pitch: 60,
                velocity: 90,
            }],
            48_000,
            48_000.0,
            &mut out,
        );
        assert!(out.is_empty());
    }
}
