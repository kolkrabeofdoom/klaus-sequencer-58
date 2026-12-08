//! Beschriftungen und kleine Bedienhelfer, die mehrere Panels teilen.

use super::*;

pub(super) fn root_name(root: u8) -> &'static str {
    [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ][usize::from(root % 12)]
}

pub(super) fn performance_position_label(pulse: u64) -> String {
    let bar = pulse / 96 + 1;
    let beat = (pulse % 96) / 24 + 1;
    let tick = pulse % 24;
    format!("TAKT {bar:02} · {beat}.{tick:02}")
}

pub(super) fn performance_action_label(action: &PerformanceAction, project: &Project) -> String {
    match action {
        PerformanceAction::SceneLaunch { scene_id } => {
            let name = project
                .scenes
                .iter()
                .find(|scene| scene.id == *scene_id)
                .map_or("UNBEKANNTE SZENE", |scene| scene.name.as_str());
            format!("SZENE · {name}")
        }
        PerformanceAction::PatternChange {
            chain_id,
            pattern_id,
        } => {
            let chain = project
                .chains
                .iter()
                .find(|chain| chain.id == *chain_id)
                .map_or("UNBEKANNTE KETTE", |chain| chain.name.as_str());
            let pattern = project
                .patterns
                .iter()
                .find(|pattern| pattern.id == *pattern_id)
                .map_or("UNBEKANNTES PATTERN", |pattern| pattern.name.as_str());
            format!("PATTERN · {chain} · {pattern}")
        }
        PerformanceAction::LiveSkip {
            lane,
            step,
            enabled,
        } => format!(
            "LIVE-SKIP · REIHE {} · STEP {:02} · {}",
            lane + 1,
            step + 1,
            if *enabled { "AN" } else { "AUS" }
        ),
        PerformanceAction::TransportStart => "TRANSPORT · START".to_owned(),
        PerformanceAction::TransportStop => "TRANSPORT · STOPP".to_owned(),
    }
}

pub(super) fn all_scales() -> [MusicalScale; 11] {
    [
        MusicalScale::Major,
        MusicalScale::NaturalMinor,
        MusicalScale::HarmonicMinor,
        MusicalScale::Dorian,
        MusicalScale::Phrygian,
        MusicalScale::Lydian,
        MusicalScale::Mixolydian,
        MusicalScale::MajorPentatonic,
        MusicalScale::MinorPentatonic,
        MusicalScale::WholeTone,
        MusicalScale::Chromatic,
    ]
}

pub(super) fn scale_label(scale: MusicalScale) -> &'static str {
    match scale {
        MusicalScale::Major => "MAJOR",
        MusicalScale::NaturalMinor => "NATURAL MINOR",
        MusicalScale::HarmonicMinor => "HARMONIC MINOR",
        MusicalScale::Dorian => "DORIAN",
        MusicalScale::Phrygian => "PHRYGIAN",
        MusicalScale::Lydian => "LYDIAN",
        MusicalScale::Mixolydian => "MIXOLYDIAN",
        MusicalScale::MajorPentatonic => "MAJOR PENTATONIC",
        MusicalScale::MinorPentatonic => "MINOR PENTATONIC",
        MusicalScale::WholeTone => "WHOLE TONE",
        MusicalScale::Chromatic => "CHROMATIC",
    }
}

pub(super) fn roles_for_kind(kind: LaneKind) -> &'static [GeneratorRole] {
    const MELODY: &[GeneratorRole] = &[
        GeneratorRole::BassPulse,
        GeneratorRole::Ostinato,
        GeneratorRole::Arpeggio,
        GeneratorRole::ChordPulse,
        GeneratorRole::CounterMelody,
        GeneratorRole::MelodicSatellite,
    ];
    const DRUMS: &[GeneratorRole] = &[GeneratorRole::DrumPulse, GeneratorRole::DrumPercussion];
    if kind == LaneKind::Drums {
        DRUMS
    } else {
        MELODY
    }
}

pub(super) fn role_label(role: GeneratorRole) -> &'static str {
    match role {
        GeneratorRole::BassPulse => "BASS-PULS",
        GeneratorRole::Ostinato => "OSTINATO",
        GeneratorRole::Arpeggio => "ARPEGGIO",
        GeneratorRole::ChordPulse => "AKKORD-PULS",
        GeneratorRole::CounterMelody => "GEGENMELODIE",
        GeneratorRole::MelodicSatellite => "MELODISCHER SATELLIT",
        GeneratorRole::DrumPulse => "DRUM-PULS",
        GeneratorRole::DrumPercussion => "PERCUSSION-SATELLIT",
    }
}

pub(super) fn generation_mode_label(mode: GenerationMode) -> &'static str {
    match mode {
        GenerationMode::Generate => "ERZEUGT",
        GenerationMode::Mutate => "MUTIERT",
    }
}

pub(super) fn note_name(pitch: u8, kind: LaneKind) -> String {
    if kind == LaneKind::Drums {
        return match pitch {
            36 => "KICK".to_owned(),
            37 => "RIM".to_owned(),
            38 => "SNARE".to_owned(),
            39 => "CLAP".to_owned(),
            40 => "SNARE 2".to_owned(),
            41 => "TOM".to_owned(),
            42 => "CLOSED HH".to_owned(),
            43 => "TOM 2".to_owned(),
            _ => format!("MIDI {pitch}"),
        };
    }
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let octave = i16::from(pitch) / 12 - 1;
    format!("{}{}", NAMES[pitch as usize % 12], octave)
}

pub(super) fn direction_label(direction: Direction) -> &'static str {
    match direction {
        Direction::Forward => "VORWÄRTS",
        Direction::Reverse => "RÜCKWÄRTS",
        Direction::PingPong => "PING-PONG",
        Direction::Random => "ZUFALL",
    }
}

pub(super) fn clock_mode_label(mode: MidiClockMode) -> &'static str {
    match mode {
        MidiClockMode::Internal => "INTERNAL",
        MidiClockMode::Master => "MASTER",
        MidiClockMode::Follower => "FOLLOWER",
    }
}

pub(super) fn scene_quantization_label(quantization: SceneLaunchQuantization) -> &'static str {
    match quantization {
        SceneLaunchQuantization::Immediate => "SOFORT",
        SceneLaunchQuantization::NextStep => "NÄCHSTER STEP",
        SceneLaunchQuantization::NextBeat => "NÄCHSTER BEAT",
        SceneLaunchQuantization::NextBar => "NÄCHSTER TAKT",
    }
}

pub(super) fn division_label(division: StepDivision) -> &'static str {
    match division {
        StepDivision::Quarter => "1/4",
        StepDivision::Eighth => "1/8",
        StepDivision::EighthTriplet => "1/8T",
        StepDivision::Sixteenth => "1/16",
        StepDivision::SixteenthTriplet => "1/16T",
        StepDivision::ThirtySecond => "1/32",
    }
}

pub(super) fn input_mode_label(mode: InputMode) -> &'static str {
    match mode {
        InputMode::Live => "LIVE-INSTRUMENT",
        InputMode::ChordCapture => "AKKORD CAPTURE",
        InputMode::StepRecord => "STEP RECORD",
        InputMode::QuantizedLive => "LIVE RECORD · QUANTISIERT",
    }
}

pub(super) fn arp_mode_label(mode: ArpMode) -> &'static str {
    match mode {
        ArpMode::Up => "AUFWÄRTS",
        ArpMode::Down => "ABWÄRTS",
        ArpMode::UpDown => "AUF + AB",
        ArpMode::Random => "ZUFALL",
        ArpMode::AsPlayed => "SPIELREIHENFOLGE",
    }
}

pub(super) fn midi_status_label(status: &MidiStatus) -> (String, Color32) {
    match status {
        MidiStatus::Disconnected => ("GETRENNT".to_owned(), theme::MUTED),
        MidiStatus::Connecting(name) => (format!("VERBINDE {name}"), theme::ORANGE),
        MidiStatus::Connected(name) => (format!("VERBUNDEN · {name}"), theme::ACID),
        MidiStatus::Error(error) => (error.clone(), theme::DANGER),
    }
}

#[allow(dead_code)]
pub(super) fn touch_target(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(44.0, 44.0), Sense::click());
    if ui.is_rect_visible(rect) {
        ui.painter().rect_filled(rect, 6.0, theme::PANEL_RAISED);
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(12.0),
            Color32::WHITE,
        );
    }
    response
}

/// Touchfreundlicher Auswahlknopf, etwa für IMMER / A:B im Inspector.
pub(super) fn touch_choice(ui: &mut egui::Ui, selected: bool, label: &str) -> egui::Response {
    ui.add_sized(
        [100.0, 36.0],
        egui::Button::new(RichText::new(label).size(11.0))
            .selected(selected)
            .fill(if selected {
                theme::PANEL_RAISED
            } else {
                theme::PANEL
            }),
    )
}
