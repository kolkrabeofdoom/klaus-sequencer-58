//! Bearbeiten mehrerer Steps auf einmal: Auswahl, Kopieren, Einfügen, Leeren
//! und Transponieren. Reine Funktionen ohne Oberfläche, damit sie sich direkt
//! testen lassen.

use crate::model::{LaneKind, STEPS_PER_LANE, Step};

/// Zusammenhängender Bereich von Steps einer Reihe, beide Enden eingeschlossen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepRange {
    pub start: usize,
    pub end: usize,
}

impl StepRange {
    /// Bereich zwischen zwei Steps, egal in welcher Reihenfolge angetippt.
    pub fn between(a: usize, b: usize) -> Self {
        let last = STEPS_PER_LANE - 1;
        let (a, b) = (a.min(last), b.min(last));
        Self {
            start: a.min(b),
            end: a.max(b),
        }
    }

    pub fn single(step: usize) -> Self {
        Self::between(step, step)
    }

    pub fn len(self) -> usize {
        self.end - self.start + 1
    }

    /// Ein Bereich enthält immer mindestens einen Step.
    pub fn is_empty(self) -> bool {
        false
    }

    pub fn contains(self, step: usize) -> bool {
        (self.start..=self.end).contains(&step)
    }

    pub fn label(self) -> String {
        if self.start == self.end {
            format!("STEP {:02}", self.start + 1)
        } else {
            format!("STEPS {:02}–{:02}", self.start + 1, self.end + 1)
        }
    }
}

/// Kopierte Steps samt Reihentyp, damit Drumnoten nicht als Melodie landen.
#[derive(Debug, Clone, PartialEq)]
pub struct StepClipboard {
    pub kind: LaneKind,
    pub steps: Vec<Step>,
}

pub fn copy(steps: &[Step], range: StepRange, kind: LaneKind) -> StepClipboard {
    StepClipboard {
        kind,
        steps: steps[range.start..=range.end.min(steps.len() - 1)].to_vec(),
    }
}

pub fn clear(steps: &mut [Step], range: StepRange) {
    let end = range.end.min(steps.len() - 1);
    for step in &mut steps[range.start..=end] {
        *step = Step::rest();
    }
}

/// Fügt die Zwischenablage ab `at` ein und überschreibt dabei. Was über das
/// Reihenende hinausragen würde, entfällt. Liefert den eingefügten Bereich.
pub fn paste(
    steps: &mut [Step],
    at: usize,
    clipboard: &StepClipboard,
    kind: LaneKind,
) -> Result<StepRange, String> {
    if clipboard.kind != kind {
        return Err(match clipboard.kind {
            LaneKind::Drums => "DRUM-STEPS PASSEN NICHT IN EINE MELODIEREIHE".to_owned(),
            LaneKind::Melody => "MELODIE-STEPS PASSEN NICHT IN EINE DRUMREIHE".to_owned(),
        });
    }
    if clipboard.steps.is_empty() || at >= steps.len() {
        return Err("NICHTS ZUM EINFÜGEN".to_owned());
    }
    let count = clipboard.steps.len().min(steps.len() - at);
    steps[at..at + count].clone_from_slice(&clipboard.steps[..count]);
    Ok(StepRange::between(at, at + count - 1))
}

/// Verschiebt alle Noten im Bereich um `semitones`. Würde eine Note den
/// MIDI-Bereich verlassen, bleibt alles unverändert.
pub fn transpose(steps: &mut [Step], range: StepRange, semitones: i16) -> Result<(), String> {
    let end = range.end.min(steps.len() - 1);
    let selected = &mut steps[range.start..=end];
    let out_of_range = selected
        .iter()
        .flat_map(|step| &step.notes)
        .any(|note| !(0..=127).contains(&(i16::from(note.pitch) + semitones)));
    if out_of_range {
        return Err("TRANSPONIEREN VERLÄSST DEN MIDI-BEREICH".to_owned());
    }
    for note in selected.iter_mut().flat_map(|step| &mut step.notes) {
        note.pitch = (i16::from(note.pitch) + semitones) as u8;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{StepClipboard, StepRange, clear, copy, paste, transpose};
    use crate::model::{LaneKind, Step, StepState};

    fn lane() -> Vec<Step> {
        (0..16)
            .map(|index| Step::active_with_pitch(48 + index as u8))
            .collect()
    }

    #[test]
    fn ranges_are_ordered_and_clamped() {
        assert_eq!(StepRange::between(9, 3), StepRange { start: 3, end: 9 });
        assert_eq!(StepRange::between(14, 40).end, 15);
        assert_eq!(StepRange::between(2, 5).len(), 4);
        assert_eq!(StepRange::between(2, 5).label(), "STEPS 03–06");
        assert_eq!(StepRange::single(0).label(), "STEP 01");
    }

    #[test]
    fn copy_and_paste_overwrite_and_stop_at_the_lane_end() {
        let mut steps = lane();
        steps[2].ratchets = 3;
        let clipboard = copy(&steps, StepRange::between(1, 3), LaneKind::Melody);
        assert_eq!(clipboard.steps.len(), 3);

        let pasted = paste(&mut steps, 14, &clipboard, LaneKind::Melody).expect("einfügen");
        assert_eq!(pasted, StepRange::between(14, 15));
        assert_eq!(steps[14].notes[0].pitch, 49);
        assert_eq!(steps[15].notes[0].pitch, 50);
        assert_eq!(steps[15].ratchets, 3);
        assert_eq!(steps[13].notes[0].pitch, 61, "davor bleibt unberührt");
    }

    #[test]
    fn paste_refuses_mixing_drums_and_melody() {
        let mut steps = lane();
        let drums = StepClipboard {
            kind: LaneKind::Drums,
            steps: vec![Step::active_with_pitch(36)],
        };
        assert!(paste(&mut steps, 0, &drums, LaneKind::Melody).is_err());
        assert_eq!(steps[0].notes[0].pitch, 48);
    }

    #[test]
    fn clear_turns_steps_into_rests() {
        let mut steps = lane();
        clear(&mut steps, StepRange::between(4, 5));
        assert_eq!(steps[4], Step::rest());
        assert_eq!(steps[5].state, StepState::Rest);
        assert_eq!(steps[6].state, StepState::Active);
    }

    #[test]
    fn transpose_moves_all_notes_or_none() {
        let mut steps = lane();
        transpose(&mut steps, StepRange::between(0, 1), 12).expect("Oktave hoch");
        assert_eq!(steps[0].notes[0].pitch, 60);
        assert_eq!(steps[2].notes[0].pitch, 50, "außerhalb der Auswahl");

        steps[3].notes[0].pitch = 120;
        let before = steps.clone();
        assert!(transpose(&mut steps, StepRange::between(2, 3), 12).is_err());
        assert_eq!(steps, before);
    }
}
