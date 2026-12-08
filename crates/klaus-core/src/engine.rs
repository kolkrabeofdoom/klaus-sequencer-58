use std::collections::BTreeSet;

use crate::model::{
    Chain, Direction, LANE_COUNT, Project, STEPS_PER_LANE, Step, StepDivision, StepState,
};

#[derive(Debug, Clone)]
pub struct PreviewEngine {
    pub playing: bool,
    pub lane_positions: [usize; LANE_COUNT],
    pub lane_active: [bool; LANE_COUNT],
    runtimes: Vec<ChainRuntime>,
    emit_current_step: bool,
}

#[derive(Debug, Clone)]
struct ChainRuntime {
    flat_position: usize,
    elapsed_seconds: f64,
    ping_pong_forward: bool,
    advances: u64,
    random_state: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StepTrigger {
    pub chain: usize,
    pub lane: usize,
    pub step: usize,
    /// Durchlauf der Kette ab Start, gemessen in spielbaren Steps; wie im MIDI-Export.
    pub cycle: u64,
    /// Sekunden nach Beginn des Zeitfensters, das an [`PreviewEngine::update`]
    /// übergeben wurde, zu denen der Step beginnt.
    pub offset_seconds: f64,
    /// Wie lange der Step mit Swing dauert; Ratchets teilen diese Länge.
    pub duration_seconds: f64,
}

impl Default for PreviewEngine {
    fn default() -> Self {
        Self {
            playing: false,
            lane_positions: [0; LANE_COUNT],
            lane_active: [false; LANE_COUNT],
            runtimes: Vec::new(),
            emit_current_step: false,
        }
    }
}

impl PreviewEngine {
    pub fn start(&mut self) {
        if !self.playing {
            self.emit_current_step = true;
        }
        self.playing = true;
    }

    /// `true` zwischen `start()` und dem ersten `update()` danach.
    pub fn is_starting(&self) -> bool {
        self.playing && self.emit_current_step
    }

    pub fn pause(&mut self) {
        self.playing = false;
    }

    pub fn toggle(&mut self) {
        if self.playing {
            self.pause();
        } else {
            self.start();
        }
    }

    pub fn stop(&mut self) {
        self.playing = false;
        self.lane_positions = [0; LANE_COUNT];
        self.lane_active = [false; LANE_COUNT];
        self.runtimes.clear();
        self.emit_current_step = false;
    }

    /// Bewegt alle Ketten um `delta_seconds` weiter.
    ///
    /// Das Zeitfenster beginnt beim vorherigen Aufruf und endet `delta_seconds`
    /// später. Jeder Trigger nennt in `offset_seconds`, wann innerhalb dieses
    /// Fensters sein Step beginnt; dadurch lassen sich Noten exakt vorausplanen.
    pub fn update(
        &mut self,
        project: &Project,
        live_skips: &BTreeSet<(usize, usize)>,
        delta_seconds: f64,
    ) -> Vec<StepTrigger> {
        let mut triggers = Vec::new();
        self.update_into(project, live_skips, delta_seconds, &mut triggers);
        triggers
    }

    /// Wie [`Self::update`], hängt die Trigger aber an `triggers` an. Mit einem
    /// vorab reservierten Puffer fordert das im laufenden Betrieb keinen
    /// Speicher an; dafür ist es im Audio-Thread des Plug-ins da.
    pub fn update_into(
        &mut self,
        project: &Project,
        live_skips: &BTreeSet<(usize, usize)>,
        delta_seconds: f64,
        triggers: &mut Vec<StepTrigger>,
    ) {
        self.sync_runtimes(project, live_skips);
        if !self.playing {
            return;
        }

        if self.emit_current_step {
            for (chain_index, runtime) in self.runtimes.iter().enumerate() {
                if let Some(trigger) = trigger_at(project, chain_index, runtime, live_skips, 0.0) {
                    triggers.push(trigger);
                }
            }
            self.emit_current_step = false;
        }

        for (chain_index, chain) in project.chains.iter().enumerate() {
            let Some(runtime) = self.runtimes.get_mut(chain_index) else {
                continue;
            };
            let delta_seconds = delta_seconds.max(0.0);
            runtime.elapsed_seconds += delta_seconds;
            loop {
                let duration = swung_step_seconds(
                    project.bpm,
                    chain.division,
                    chain.swing,
                    runtime.flat_position,
                );
                if runtime.elapsed_seconds < duration {
                    break;
                }
                runtime.elapsed_seconds -= duration;
                if advance_runtime(runtime, project, chain, live_skips).is_some()
                    && let Some(trigger) = trigger_at(
                        project,
                        chain_index,
                        runtime,
                        live_skips,
                        (delta_seconds - runtime.elapsed_seconds).max(0.0),
                    )
                {
                    triggers.push(trigger);
                }
            }
        }

        self.refresh_lane_indicators(project);
    }

    fn sync_runtimes(&mut self, project: &Project, live_skips: &BTreeSet<(usize, usize)>) {
        if self.runtimes.len() == project.chains.len() {
            self.refresh_lane_indicators(project);
            return;
        }
        // Puffer behalten statt neu anlegen: Nach einem Stopp setzt das
        // Plug-in im Audio-Thread wieder an, ohne Speicher anzufordern.
        self.runtimes.clear();
        self.runtimes
            .extend(project.chains.iter().enumerate().map(|(index, chain)| {
                let start = initial_position(project, chain, live_skips);
                ChainRuntime {
                    flat_position: start,
                    elapsed_seconds: 0.0,
                    ping_pong_forward: chain.direction != Direction::Reverse,
                    advances: 0,
                    random_state: 58_u64
                        .wrapping_add(index as u64)
                        .wrapping_mul(0x9E37_79B9_7F4A_7C15),
                }
            }));
        self.refresh_lane_indicators(project);
    }

    fn refresh_lane_indicators(&mut self, project: &Project) {
        self.lane_active = [false; LANE_COUNT];
        for (chain, runtime) in project.chains.iter().zip(&self.runtimes) {
            if let Some((lane, step)) = flat_to_lane_step(chain, runtime.flat_position)
                && lane < LANE_COUNT
            {
                self.lane_positions[lane] = step;
                self.lane_active[lane] = true;
            }
        }
    }
}

pub fn division_seconds(bpm: f32, division: StepDivision) -> f64 {
    let beat = 60.0 / f64::from(bpm.max(20.0));
    match division {
        StepDivision::Quarter => beat,
        StepDivision::Eighth => beat / 2.0,
        StepDivision::EighthTriplet => beat / 3.0,
        StepDivision::Sixteenth => beat / 4.0,
        StepDivision::SixteenthTriplet => beat / 6.0,
        StepDivision::ThirtySecond => beat / 8.0,
    }
}

pub fn swung_step_seconds(bpm: f32, division: StepDivision, swing: f32, position: usize) -> f64 {
    let base = division_seconds(bpm, division);
    let swing = f64::from(swing.clamp(0.5, 0.75));
    if position.is_multiple_of(2) {
        base * 2.0 * swing
    } else {
        base * 2.0 * (1.0 - swing)
    }
}

pub fn next_timed_index(steps: &[Step], current: usize) -> usize {
    if steps.is_empty() {
        return 0;
    }
    for offset in 1..=steps.len() {
        let candidate = (current + offset) % steps.len();
        if steps[candidate].state != StepState::Skip {
            return candidate;
        }
    }
    current.min(steps.len() - 1)
}

/// Seed der Step-Probability; identisch in Live-Wiedergabe und MIDI-Export.
pub const PROBABILITY_SEED: u64 = 58;

/// Entscheidet, ob ein aktiver Step in Durchlauf `cycle` erklingt:
/// Probability und A:B-Bedingung müssen beide zustimmen.
pub fn step_fires(step: &Step, lane: usize, step_index: usize, cycle: u64) -> bool {
    step.condition
        .is_none_or(|condition| condition.fires(cycle))
        && probability_hits(PROBABILITY_SEED, lane, step_index, cycle, step.probability)
}

pub fn probability_hits(seed: u64, lane: usize, step: usize, cycle: u64, probability: u8) -> bool {
    if probability >= 100 {
        return true;
    }
    if probability == 0 {
        return false;
    }
    let mut value = seed
        ^ (lane as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (step as u64).rotate_left(17)
        ^ cycle.rotate_left(33);
    value ^= value >> 12;
    value ^= value << 25;
    value ^= value >> 27;
    let roll = value.wrapping_mul(0x2545_F491_4F6C_DD1D) % 100;
    roll < u64::from(probability)
}

fn initial_position(
    project: &Project,
    chain: &Chain,
    live_skips: &BTreeSet<(usize, usize)>,
) -> usize {
    let length = chain.lane_ids.len() * STEPS_PER_LANE;
    if length == 0 {
        return 0;
    }
    let playable = |position: &usize| !position_is_skipped(project, chain, *position, live_skips);
    if chain.direction == Direction::Reverse {
        (0..length).rev().find(playable)
    } else {
        (0..length).find(playable)
    }
    .unwrap_or(0)
}

fn advance_runtime(
    runtime: &mut ChainRuntime,
    project: &Project,
    chain: &Chain,
    live_skips: &BTreeSet<(usize, usize)>,
) -> Option<usize> {
    let length = chain.lane_ids.len() * STEPS_PER_LANE;
    if length == 0 {
        return None;
    }

    let next = match chain.direction {
        Direction::Forward => (1..=length)
            .map(|offset| (runtime.flat_position + offset) % length)
            .find(|position| !position_is_skipped(project, chain, *position, live_skips)),
        Direction::Reverse => (1..=length)
            .map(|offset| (runtime.flat_position + length - (offset % length)) % length)
            .find(|position| !position_is_skipped(project, chain, *position, live_skips)),
        Direction::PingPong => {
            let mut candidate = runtime.flat_position;
            let mut found = None;
            for _ in 0..(length.saturating_mul(2).max(1)) {
                if runtime.ping_pong_forward {
                    if candidate + 1 >= length {
                        runtime.ping_pong_forward = false;
                        candidate = candidate.saturating_sub(1);
                    } else {
                        candidate += 1;
                    }
                } else if candidate == 0 {
                    runtime.ping_pong_forward = true;
                    candidate = (candidate + 1).min(length - 1);
                } else {
                    candidate -= 1;
                }
                if !position_is_skipped(project, chain, candidate, live_skips) {
                    found = Some(candidate);
                    break;
                }
            }
            found
        }
        Direction::Random => {
            // Ohne Zwischenliste: Im Audio-Thread des Plug-ins darf hier
            // kein Speicher angefordert werden.
            let playable =
                |position: &usize| !position_is_skipped(project, chain, *position, live_skips);
            let count = (0..length).filter(playable).count();
            if count == 0 {
                None
            } else {
                runtime.random_state ^= runtime.random_state >> 12;
                runtime.random_state ^= runtime.random_state << 25;
                runtime.random_state ^= runtime.random_state >> 27;
                let index =
                    runtime.random_state.wrapping_mul(0x2545_F491_4F6C_DD1D) as usize % count;
                (0..length).filter(playable).nth(index)
            }
        }
    };

    if let Some(position) = next {
        runtime.flat_position = position;
        runtime.advances = runtime.advances.wrapping_add(1);
    }
    next
}

fn trigger_at(
    project: &Project,
    chain_index: usize,
    runtime: &ChainRuntime,
    live_skips: &BTreeSet<(usize, usize)>,
    offset_seconds: f64,
) -> Option<StepTrigger> {
    let chain = project.chains.get(chain_index)?;
    let (lane, step) = flat_to_lane_step(chain, runtime.flat_position)?;
    // Ein Durchlauf dauert so viele Steps, wie gerade spielbar sind. Dieselbe
    // Zählung nutzt der MIDI-Export, damit Probability und A:B übereinstimmen.
    let playable = (0..chain.lane_ids.len() * STEPS_PER_LANE)
        .filter(|position| !position_is_skipped(project, chain, *position, live_skips))
        .count()
        .max(1);
    Some(StepTrigger {
        chain: chain_index,
        lane,
        step,
        cycle: runtime.advances / playable as u64,
        offset_seconds,
        duration_seconds: swung_step_seconds(
            project.bpm,
            chain.division,
            chain.swing,
            runtime.flat_position,
        ),
    })
}

fn flat_to_lane_step(chain: &Chain, flat_position: usize) -> Option<(usize, usize)> {
    let lane_offset = flat_position / STEPS_PER_LANE;
    let lane = *chain.lane_ids.get(lane_offset)?;
    Some((lane, flat_position % STEPS_PER_LANE))
}

fn position_is_skipped(
    project: &Project,
    chain: &Chain,
    flat_position: usize,
    live_skips: &BTreeSet<(usize, usize)>,
) -> bool {
    let Some((lane, step)) = flat_to_lane_step(chain, flat_position) else {
        return true;
    };
    live_skips.contains(&(lane, step))
        || project
            .lanes
            .get(lane)
            .and_then(|lane| lane.steps.get(step))
            .is_none_or(|step| step.state == StepState::Skip)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{PreviewEngine, division_seconds, swung_step_seconds};
    use crate::model::{Direction, Project, StepDivision};

    #[test]
    fn chained_rows_play_sequentially_instead_of_in_parallel() {
        let mut project = Project::demo();
        project
            .link_lane_with_next(0)
            .expect("prepare chained rows");
        let mut engine = PreviewEngine::default();
        engine.toggle();
        let initial = engine.update(&project, &BTreeSet::new(), 0.0);
        assert!(
            initial
                .iter()
                .any(|trigger| trigger.chain == 0 && trigger.lane == 0)
        );
        assert!(
            !initial
                .iter()
                .any(|trigger| trigger.chain == 0 && trigger.lane == 1)
        );

        let step = division_seconds(project.bpm, StepDivision::Sixteenth);
        let later = engine.update(&project, &BTreeSet::new(), step * 16.1);
        assert!(
            later
                .iter()
                .any(|trigger| trigger.chain == 0 && trigger.lane == 1)
        );
    }

    #[test]
    fn reverse_direction_starts_at_the_end_of_a_chain() {
        let mut project = Project::demo();
        project
            .link_lane_with_next(0)
            .expect("prepare chained rows");
        project.chains[0].direction = Direction::Reverse;
        let mut engine = PreviewEngine::default();
        engine.toggle();
        let triggers = engine.update(&project, &BTreeSet::new(), 0.0);
        assert!(
            triggers
                .iter()
                .any(|trigger| trigger.chain == 0 && trigger.lane == 1 && trigger.step == 15)
        );
    }

    #[test]
    fn step_offsets_do_not_depend_on_how_time_is_sliced() {
        let mut project = Project::demo();
        project.bpm = 120.0;
        project.chains[0].division = StepDivision::Sixteenth;
        project.chains[0].swing = 0.5;
        project.chains[0].direction = Direction::Forward;
        project.lanes[0].steps = vec![crate::model::Step::active_with_pitch(60); 16];
        let step = division_seconds(project.bpm, StepDivision::Sixteenth);

        let mut engine = PreviewEngine::default();
        engine.toggle();
        let mut window_start = 0.0;
        let mut starts = Vec::new();
        // Absichtlich krumme, wechselnde Fenstergrößen wie bei einem unruhigen Takt.
        let slices = [0.001, 0.0137, 0.002, 0.031, 0.0005, 0.017];
        for index in 0..1000 {
            let delta = slices[index % slices.len()];
            for trigger in engine.update(&project, &BTreeSet::new(), delta) {
                if trigger.chain == 0 {
                    starts.push(window_start + trigger.offset_seconds);
                }
            }
            window_start += delta;
        }
        assert!(starts.len() > 80);
        for (index, start) in starts.iter().enumerate() {
            let expected = step * index as f64;
            assert!(
                (start - expected).abs() < 1e-9,
                "Step {index}: {start} statt {expected}"
            );
        }
    }

    #[test]
    fn a_pass_lasts_as_many_steps_as_are_playable() {
        let mut project = Project::demo();
        project.chains[0].direction = Direction::Forward;
        project.lanes[0].steps = vec![crate::model::Step::active_with_pitch(60); 16];
        for skipped in [3, 7, 11] {
            project.lanes[0].steps[skipped].state = crate::model::StepState::Skip;
        }
        let step = division_seconds(project.bpm, project.chains[0].division);
        let mut engine = PreviewEngine::default();
        engine.toggle();
        let mut cycles = Vec::new();
        for _ in 0..27 {
            for trigger in engine.update(&project, &BTreeSet::new(), step) {
                if trigger.chain == 0 {
                    cycles.push(trigger.cycle);
                }
            }
        }
        // 13 spielbare Steps: Steps 0 bis 12 gehören zu Durchlauf 0, ab 13 zu 1.
        assert_eq!(cycles[12], 0);
        assert_eq!(cycles[13], 1);
        assert_eq!(cycles[26], 2);
    }

    #[test]
    fn swing_preserves_the_duration_of_a_step_pair() {
        let straight = division_seconds(120.0, StepDivision::Sixteenth);
        let first = swung_step_seconds(120.0, StepDivision::Sixteenth, 0.62, 0);
        let second = swung_step_seconds(120.0, StepDivision::Sixteenth, 0.62, 1);
        assert!((first + second - straight * 2.0).abs() < 0.000_001);
        assert!(first > second);
    }
}
