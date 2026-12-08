//! Generator für ganze Szenen: Jede Reihe spielt ihre Rolle aus dem
//! Generatorplan, und alle Rollen hören aufeinander.
//!
//! Abgestimmt wird auf drei Ebenen:
//! - **Harmonie:** Eine gemeinsame Akkordfolge über den Takt. Der Bass setzt
//!   auf schweren Zählzeiten den Grundton, Akkordpulse spielen den Akkord,
//!   Melodien landen auf schweren Zählzeiten auf Akkordtönen.
//! - **Rhythmus:** Der Bass weicht den Kicks aus (außer auf 1 und 3), die
//!   Gegenmelodie antwortet dem Ostinato statt gleichzeitig zu reden.
//! - **Energie:** Ein Regler skaliert Dichte und Hitze aller Rollen zugleich.

use crate::generator::{GenerationMode, generate_lane};
use crate::model::{
    GenerationPlan, GeneratorRole, LaneKind, Project, STEPS_PER_LANE, Step, StepState,
};

/// Schritte pro Akkord, wenn die Folge `count` Akkorde hat.
fn chord_index(count: usize, step: usize) -> usize {
    (step * count.max(1) / STEPS_PER_LANE).min(count.max(1) - 1)
}

/// Tonklassen (0–11) des Akkords auf `step`: Dreiklang aus der Skala,
/// Grundton zuerst.
pub fn chord_at(plan: &GenerationPlan, step: usize) -> [u8; 3] {
    let degrees = plan.progression.degrees();
    let degree = degrees[chord_index(degrees.len(), step)];
    let intervals = plan.scale.intervals();
    let pc = |offset: usize| (plan.root + intervals[(degree + offset) % intervals.len()]) % 12;
    [pc(0), pc(2), pc(4)]
}

/// Nächstgelegene Tonhöhe mit einer der Tonklassen, möglichst im Bereich.
fn nearest(pitch: u8, classes: &[u8], min: u8, max: u8) -> u8 {
    let fits = |candidate: i16| {
        (0..=127).contains(&candidate) && classes.contains(&((candidate % 12) as u8))
    };
    let pitch = i16::from(pitch);
    let mut fallback = None;
    for distance in 0..=12 {
        for candidate in [pitch - distance, pitch + distance] {
            if !fits(candidate) {
                continue;
            }
            if (i16::from(min)..=i16::from(max)).contains(&candidate) {
                return candidate as u8;
            }
            fallback.get_or_insert(candidate as u8);
        }
    }
    fallback.unwrap_or(pitch.clamp(0, 127) as u8)
}

/// Plan mit Energie: Bei 50 bleiben die Rollenprofile wie eingestellt.
fn energised(plan: &GenerationPlan) -> GenerationPlan {
    let energy = f32::from(plan.scene_energy.min(100)) / 100.0;
    let mut plan = plan.clone();
    for config in &mut plan.lane_configs {
        config.density = (f32::from(config.density) * (0.4 + 1.2 * energy))
            .round()
            .clamp(1.0, 100.0) as u8;
        config.heat = (f32::from(config.heat) * (0.5 + energy))
            .round()
            .clamp(0.0, 100.0) as u8;
    }
    plan
}

fn harmonise(plan: &GenerationPlan, role: GeneratorRole, min: u8, max: u8, steps: &mut [Step]) {
    for (index, step) in steps.iter_mut().enumerate() {
        if step.state != StepState::Active || step.notes.is_empty() {
            continue;
        }
        let chord = chord_at(plan, index);
        let strong = index.is_multiple_of(4);
        match role {
            GeneratorRole::BassPulse => {
                let classes: &[u8] = if strong { &chord[..1] } else { &chord };
                for note in &mut step.notes {
                    note.pitch = nearest(note.pitch, classes, min, max);
                }
            }
            GeneratorRole::ChordPulse => {
                // Grundton nahe der bisherigen tiefsten Note, darüber Terz und Quinte.
                let template = step.notes[0].clone();
                let lowest = step.notes.iter().map(|note| note.pitch).min().unwrap_or(60);
                let mut pitch = nearest(lowest, &chord[..1], min, max);
                let mut notes = vec![pitch];
                for class in &chord[1..] {
                    let mut next = pitch + 1;
                    while next < 127 && next % 12 != *class {
                        next += 1;
                    }
                    pitch = next.min(127);
                    notes.push(pitch);
                }
                step.notes = notes
                    .into_iter()
                    .map(|pitch| crate::model::NoteEvent {
                        pitch,
                        ..template.clone()
                    })
                    .collect();
            }
            GeneratorRole::Ostinato | GeneratorRole::Arpeggio if strong => {
                for note in &mut step.notes {
                    note.pitch = nearest(note.pitch, &chord, min, max);
                }
            }
            GeneratorRole::CounterMelody | GeneratorRole::MelodicSatellite
                if index.is_multiple_of(8) =>
            {
                for note in &mut step.notes {
                    note.pitch = nearest(note.pitch, &chord, min, max);
                }
            }
            _ => {}
        }
        step.notes.sort_by_key(|note| note.pitch);
        step.notes.dedup_by_key(|note| note.pitch);
    }
}

fn is_active(step: &Step) -> bool {
    step.state == StepState::Active && !step.notes.is_empty()
}

/// Erzeugt die Steps aller Reihen. Reihen mit `keep[i] == true` behalten
/// ihre aktuellen Steps, hören aber trotzdem mit: Ihre Kicks und Ostinati
/// zählen für die rhythmische Abstimmung.
pub fn generate_scene(project: &Project, keep: &[bool]) -> Vec<Vec<Step>> {
    let mut base = project.generation_plan.clone();
    while base.lane_configs.len() < project.lanes.len() {
        let index = base.lane_configs.len();
        base.lane_configs
            .push(crate::model::LaneGeneratorConfig::for_lane(
                index,
                project.lanes[index].kind,
            ));
    }
    let plan = energised(&base);
    let kept = |index: usize| keep.get(index).copied().unwrap_or(false);
    let mut lanes: Vec<Vec<Step>> = project
        .lanes
        .iter()
        .enumerate()
        .map(|(index, lane)| {
            if kept(index) {
                return lane.steps.clone();
            }
            // Ohne aktuelle Steps greifen keine Sperren: Eine neue Szene
            // beginnt frisch.
            generate_lane(&plan, index, lane.kind, &[], GenerationMode::Generate)
        })
        .collect();

    // Kicks aller Drumreihen, auch behaltener.
    let kicks: Vec<bool> = (0..STEPS_PER_LANE)
        .map(|step| {
            project.lanes.iter().enumerate().any(|(index, lane)| {
                lane.kind == LaneKind::Drums
                    && lanes[index].get(step).is_some_and(|step| {
                        is_active(step)
                            && step.notes.iter().any(|note| matches!(note.pitch, 35 | 36))
                    })
            })
        })
        .collect();
    let role = |index: usize| plan.lane_configs[index].role;
    let ostinato: Vec<bool> = (0..STEPS_PER_LANE)
        .map(|step| {
            (0..lanes.len()).any(|index| {
                project.lanes[index].kind == LaneKind::Melody
                    && role(index) == GeneratorRole::Ostinato
                    && lanes[index].get(step).is_some_and(is_active)
            })
        })
        .collect();

    for (index, steps) in lanes.iter_mut().enumerate() {
        if kept(index) || project.lanes[index].kind != LaneKind::Melody {
            continue;
        }
        let before = steps.clone();
        match role(index) {
            GeneratorRole::BassPulse => {
                // Der Bass schiebt sich hinter die Kick, statt mit ihr zu
                // kollidieren; auf 1 und 3 dürfen beide zusammen.
                for step in (0..STEPS_PER_LANE).rev() {
                    if !kicks[step] || step.is_multiple_of(8) || !is_active(&steps[step]) {
                        continue;
                    }
                    let moved = std::mem::take(&mut steps[step]);
                    let next = step + 1;
                    if next < STEPS_PER_LANE && !kicks[next] && steps[next].state == StepState::Rest
                    {
                        steps[next] = moved;
                    }
                }
            }
            GeneratorRole::CounterMelody => {
                // Antworten statt dazwischenreden: Wo das Ostinato spielt,
                // schweigt die Gegenstimme, außer auf der Eins.
                for step in 1..STEPS_PER_LANE {
                    if ostinato[step] && is_active(&steps[step]) {
                        steps[step] = Step::rest();
                    }
                }
            }
            _ => {}
        }
        if !steps.iter().any(is_active) {
            *steps = before;
        }
        // Harmonie zuletzt, damit verschobene Noten zu ihrem neuen Platz passen.
        let config = &plan.lane_configs[index];
        harmonise(
            &plan,
            config.role,
            config.min_pitch,
            config.max_pitch,
            steps,
        );
    }
    lanes
}

/// Legt für jede Kette ein neues Pattern aus den erzeugten Reihen an und
/// fasst sie in einer neuen Szene zusammen.
pub fn create_scene(
    project: &mut Project,
    lanes: &[Vec<Step>],
    name: &str,
) -> Result<usize, String> {
    if lanes.len() != project.lanes.len() || lanes.iter().any(|steps| steps.len() != STEPS_PER_LANE)
    {
        return Err("Erzeugte Szene passt nicht zu den Reihen".to_owned());
    }
    project.sync_all_active_patterns();
    let name = name.trim().to_uppercase();
    for chain_index in 0..project.chains.len() {
        let chain = project.chains[chain_index].clone();
        let lane_steps = chain
            .lane_ids
            .iter()
            .map(|lane| lanes[*lane].clone())
            .collect();
        project.add_chain_pattern(chain_index, format!("{name} · {}", chain.name), lane_steps)?;
    }
    Ok(project.add_scene(name))
}

#[cfg(test)]
mod tests {
    use super::{chord_at, create_scene, generate_scene, is_active};
    use crate::model::{ChordProgression, GeneratorRole, LaneKind, MusicalScale, Project};

    fn project() -> Project {
        let mut project = Project::demo();
        project.ensure_generation_plan();
        project.generation_plan.root = 2;
        project.generation_plan.scale = MusicalScale::Dorian;
        project.generation_plan.progression = ChordProgression::Cadence;
        project
    }

    fn lanes_with(project: &Project, role: GeneratorRole) -> Vec<usize> {
        (0..project.lanes.len())
            .filter(|index| {
                project.lanes[*index].kind == LaneKind::Melody
                    && project.generation_plan.lane_configs[*index].role == role
            })
            .collect()
    }

    #[test]
    fn chords_follow_the_progression_in_the_scale() {
        let plan = project().generation_plan;
        // D dorisch: D F A, B D F, G B D, A C E.
        assert_eq!(chord_at(&plan, 0), [2, 5, 9]);
        assert_eq!(chord_at(&plan, 4), [11, 2, 5]);
        assert_eq!(chord_at(&plan, 8), [7, 11, 2]);
        assert_eq!(chord_at(&plan, 15), [9, 0, 4]);
    }

    #[test]
    fn older_projects_get_default_energy_and_progression() {
        let mut value: serde_json::Value =
            serde_json::from_str(&Project::demo().to_json().unwrap()).unwrap();
        let plan = value["generation_plan"].as_object_mut().unwrap();
        plan.remove("scene_energy");
        plan.remove("progression");
        let project = Project::from_json(&value.to_string()).unwrap();
        assert_eq!(project.generation_plan.scene_energy, 50);
        assert_eq!(
            project.generation_plan.progression,
            ChordProgression::Pendulum
        );
    }

    #[test]
    fn same_plan_same_scene() {
        let project = project();
        let keep = vec![false; project.lanes.len()];
        assert_eq!(
            generate_scene(&project, &keep),
            generate_scene(&project, &keep)
        );
    }

    #[test]
    fn bass_and_chords_agree_with_the_harmony() {
        for seed in 1..20 {
            let mut project = project();
            project.generation_plan.seed = seed;
            let lanes = generate_scene(&project, &vec![false; project.lanes.len()]);
            for lane in lanes_with(&project, GeneratorRole::BassPulse) {
                for (step, value) in lanes[lane].iter().enumerate() {
                    if is_active(value) && step % 4 == 0 {
                        let root = chord_at(&project.generation_plan, step)[0];
                        assert!(
                            value.notes.iter().all(|note| note.pitch % 12 == root),
                            "Seed {seed}, Bass auf {step}: {:?}",
                            value.notes
                        );
                    }
                }
            }
            for lane in lanes_with(&project, GeneratorRole::ChordPulse) {
                for (step, value) in lanes[lane].iter().enumerate() {
                    if is_active(value) {
                        let mut classes: Vec<u8> =
                            value.notes.iter().map(|note| note.pitch % 12).collect();
                        classes.sort_unstable();
                        let mut chord = chord_at(&project.generation_plan, step).to_vec();
                        chord.sort_unstable();
                        assert_eq!(classes, chord, "Seed {seed}, Akkord auf {step}");
                    }
                }
            }
        }
    }

    #[test]
    fn bass_steps_out_of_the_kicks_way() {
        for seed in 1..20 {
            let mut project = project();
            project.generation_plan.seed = seed;
            let lanes = generate_scene(&project, &vec![false; project.lanes.len()]);
            let kick = |step: usize| {
                project.lanes.iter().enumerate().any(|(index, lane)| {
                    lane.kind == LaneKind::Drums
                        && is_active(&lanes[index][step])
                        && lanes[index][step].notes.iter().any(|note| note.pitch == 36)
                })
            };
            for lane in lanes_with(&project, GeneratorRole::BassPulse) {
                for (step, value) in lanes[lane].iter().enumerate() {
                    if step % 8 != 0 && kick(step) {
                        assert!(!is_active(value), "Seed {seed}, Schritt {step}");
                    }
                }
            }
        }
    }

    #[test]
    fn energy_raises_density_and_kept_lanes_stay() {
        let count = |energy: u8| {
            let mut project = project();
            project.generation_plan.scene_energy = energy;
            generate_scene(&project, &vec![false; project.lanes.len()])
                .iter()
                .flatten()
                .filter(|step| is_active(step))
                .count()
        };
        assert!(count(90) > count(10), "{} vs {}", count(90), count(10));

        let project = project();
        let mut keep = vec![false; project.lanes.len()];
        keep[6] = true;
        let lanes = generate_scene(&project, &keep);
        assert_eq!(lanes[6], project.lanes[6].steps);
    }

    #[test]
    fn creating_a_scene_adds_patterns_and_activates_it() {
        let mut project = project();
        let scenes = project.scenes.len();
        let patterns = project.patterns.len();
        let lanes = generate_scene(&project, &vec![false; project.lanes.len()]);
        let index = create_scene(&mut project, &lanes, "kosmos").unwrap();
        assert_eq!(project.scenes.len(), scenes + 1);
        assert_eq!(project.patterns.len(), patterns + project.chains.len());
        assert_eq!(project.scenes[index].name, "KOSMOS");
        for (lane, steps) in lanes.iter().enumerate() {
            assert_eq!(&project.lanes[lane].steps, steps);
        }
    }
}
