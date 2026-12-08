//! Spielt das Plug-in einen Song genauso wie der MIDI-Export ihn schreibt?
//!
//! Für jedes Beispielprojekt aus dem Installer gibt es zwei unabhängige
//! Wege durch denselben Song: der Export rechnet in Ticks
//! über die ganze Songlänge, der `Player` blockweise im Takt einer DAW. Bei
//! 120 BPM und 48 kHz ist ein Export-Tick genau 50 Samples lang, also lassen
//! sich beide Ergebnisse direkt vergleichen.

use klaus_core::midi_export::{EXPORT_PPQ, song_note_events};
use klaus_core::model::Project;
use klaus_core::persistence::load_project;
use klaus_plugin::player::{Block, Player};

const RATE: f64 = 48_000.0;
const SAMPLES_PER_TICK: u64 = 50;

/// Die Beispielprojekte aus dem Installer; jedes hat einen Song.
fn songs() -> Vec<(String, Project)> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../installer/beispiele");
    let mut songs: Vec<_> = std::fs::read_dir(&dir)
        .expect("Beispielordner")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "klaus58"))
        .map(|path| {
            let mut project = load_project(&path).expect("Beispiel lädt");
            // Bei 120 BPM ist ein Tick genau 50 Samples.
            project.bpm = 120.0;
            let name = path.file_stem().unwrap().to_string_lossy().into_owned();
            (name, project)
        })
        .collect();
    songs.sort_by(|a, b| a.0.cmp(&b.0));
    assert!(songs.len() >= 3, "Beispielprojekte fehlen");
    songs
}

/// Note-On/Off des Players als (Tick, Daten), Note-Offs auf Ticks gerundet.
fn played(project: Project, block_size: u32) -> Vec<(u64, [u8; 3])> {
    let length_beats = project.song_length_pulses() as f64 / 24.0;
    let mut player = Player::new(project);
    assert!(player.song_mode());
    let mut out = Vec::new();
    let mut notes = Vec::new();
    let mut start = 0_u64;
    while (start as f64) / RATE * 2.0 < length_beats + 1.0 {
        out.clear();
        player.process(
            &Block {
                playing: true,
                tempo: Some(120.0),
                pos_beats: Some(start as f64 / RATE * 2.0),
                loop_beats: None,
                samples: block_size,
                sample_rate: RATE,
            },
            &mut out,
        );
        for event in &out {
            if matches!(event.data[0] & 0xF0, 0x80 | 0x90) {
                let sample = start + u64::from(event.timing);
                let tick = (sample + SAMPLES_PER_TICK / 2) / SAMPLES_PER_TICK;
                notes.push((tick, event.data));
            }
        }
        start += u64::from(block_size);
    }
    notes.sort();
    notes
}

fn is_on(data: &[u8; 3]) -> bool {
    data[0] & 0xF0 == 0x90 && data[2] > 0
}

#[test]
fn player_plays_the_example_songs_like_the_midi_export() {
    assert_eq!(
        EXPORT_PPQ, 480,
        "Umrechnung setzt 480 Ticks pro Viertel voraus"
    );
    for ((name, song), block_size) in songs().into_iter().zip([256, 441, 1024]) {
        let exported = song_note_events(&song).expect("Export");
        let played = played(song, block_size);
        assert!(
            exported.iter().filter(|(_, data)| is_on(data)).count() > 50,
            "{name}: zu wenige Noten für einen aussagekräftigen Vergleich"
        );
        for kind in ["Note-On", "Note-Off"] {
            let pick = |notes: &[(u64, [u8; 3])]| -> Vec<(u64, [u8; 3])> {
                let mut picked: Vec<_> = notes
                    .iter()
                    .copied()
                    .filter(|(_, data)| is_on(data) == (kind == "Note-On"))
                    // Note-Off als 0x80 oder 0x90 mit Velocity 0 ist dasselbe.
                    .map(|(tick, data)| {
                        (
                            tick,
                            [data[0] & 0x0F, data[1], data[2] * u8::from(is_on(&data))],
                        )
                    })
                    .collect();
                picked.sort_by_key(|(tick, data)| (data[0], data[1], *tick));
                picked
            };
            let (played, exported) = (pick(&played), pick(&exported));
            assert_eq!(played.len(), exported.len(), "{name}: Anzahl {kind}");
            // Der Export rundet Swing-Längen auf ganze Ticks, die Wiedergabe
            // rechnet exakt: Beim Anschlag ist ein Tick (gut 1 ms bei 120 BPM)
            // Abweichung erlaubt, beim Loslassen zwei, weil dort Anschlag und
            // Gate-Länge je für sich gerundet sind.
            let tolerance = if kind == "Note-On" { 1 } else { 2 };
            for (index, (played, exported)) in played.iter().zip(&exported).enumerate() {
                assert_eq!(played.1, exported.1, "{name}: {kind} {index}");
                assert!(
                    played.0.abs_diff(exported.0) <= tolerance,
                    "{name}, Blockgröße {block_size}: {kind} {index} bei Tick {} statt {}",
                    played.0,
                    exported.0
                );
            }
        }
    }
}
