//! Ein kleiner CLAP-Host lädt die gebaute Plug-in-Datei, spielt einen
//! simulierten DAW-Transport ab (Wiedergabe, Loop mitten im Block, Sprung,
//! Tempowechsel, Stopp) und vergleicht jede ausgegebene Note mit dem, was der
//! `Player` für dieselben Blöcke direkt berechnet. Stimmen beide überein,
//! verfälscht die Anbindung an CLAP und nice-plug das Timing nicht.

use std::path::PathBuf;
use std::sync::Mutex;

use clack_extensions::state::PluginState;
use clack_host::events::event_types::{NoteOffEvent, NoteOnEvent};
use clack_host::events::event_types::{TransportEvent, TransportFlags};
use clack_host::events::spaces::CoreEventSpace;
use clack_host::events::{EventFlags, EventHeader, Match, Pckn};
use clack_host::prelude::*;
use clack_host::utils::{BeatTime, SecondsTime};

use klaus_core::model::Project;
use klaus_core::persistence::load_project;
use klaus_plugin::demo_project;
use klaus_plugin::player::{Block, Player};

const RATE: f64 = 48_000.0;
const MAX_FRAMES: u32 = 1024;

struct TestShared;

impl SharedHandler<'_> for TestShared {
    fn request_restart(&self) {}
    fn request_process(&self) {}
    fn request_callback(&self) {}
}

struct TestHost;

impl HostHandlers for TestHost {
    type Shared<'a> = TestShared;
    type MainThread<'a> = ();
    type AudioProcessor<'a> = ();
}

/// Cargo baut die Plug-in-Bibliothek für den Test frisch in `deps/`, direkt
/// neben das Testprogramm. Die Kopie eine Ebene höher entsteht nur bei
/// `cargo build` und kann veraltet sein.
fn plugin_path() -> PathBuf {
    let exe = std::env::current_exe().expect("Pfad des Testprogramms");
    let dir = exe.parent().expect("deps-Ordner");
    let name = if cfg!(windows) {
        "klaus_plugin.dll"
    } else if cfg!(target_os = "macos") {
        "libklaus_plugin.dylib"
    } else {
        "libklaus_plugin.so"
    };
    let path = dir.join(name);
    assert!(path.exists(), "{} fehlt", path.display());
    path
}

/// Ein Block aus Sicht der DAW.
#[derive(Clone, Copy)]
struct Step {
    block: Block,
}

/// Eine Note als (Sample ab Beginn, an?, Kanal 0–15, Taste).
type Note = (u64, bool, u8, u8);

fn transport_event(block: &Block) -> TransportEvent {
    let mut flags = TransportFlags::HAS_TEMPO | TransportFlags::HAS_BEATS_TIMELINE;
    if block.playing {
        flags |= TransportFlags::IS_PLAYING;
    }
    let (loop_start, loop_end) = block.loop_beats.unwrap_or((0.0, 0.0));
    if block.loop_beats.is_some() {
        flags |= TransportFlags::IS_LOOP_ACTIVE;
    }
    let tempo = block.tempo.unwrap_or(120.0);
    let beats = block.pos_beats.unwrap_or(0.0);
    TransportEvent {
        header: EventHeader::new_core(0, EventFlags::empty()),
        flags,
        song_pos_beats: BeatTime::from_float(beats),
        song_pos_seconds: SecondsTime::from_float(beats * 60.0 / tempo),
        tempo,
        tempo_inc: 0.0,
        loop_start_beats: BeatTime::from_float(loop_start),
        loop_end_beats: BeatTime::from_float(loop_end),
        loop_start_seconds: SecondsTime::from_float(loop_start * 60.0 / tempo),
        loop_end_seconds: SecondsTime::from_float(loop_end * 60.0 / tempo),
        bar_start: BeatTime::from_float((beats / 4.0).floor() * 4.0),
        bar_number: (beats / 4.0).floor() as i32,
        time_signature_numerator: 4,
        time_signature_denominator: 4,
    }
}

/// Baut eine Session wie in einer DAW: spielen, loopen, springen, Tempo
/// ändern, stoppen, neu starten. Blockgrößen wechseln wie bei echten Hosts.
fn session() -> Vec<Step> {
    let sizes = [512_u32, 480, 1024, 64, 333, 1000];
    let mut steps = Vec::new();
    let mut beats = 0.0_f64;
    let mut tempo = 120.0_f64;
    let push = |steps: &mut Vec<Step>,
                beats: &mut f64,
                tempo: f64,
                playing: bool,
                loop_beats: Option<(f64, f64)>,
                count: usize| {
        for index in 0..count {
            let samples = sizes[(steps.len() + index) % sizes.len()];
            steps.push(Step {
                block: Block {
                    playing,
                    tempo: Some(tempo),
                    pos_beats: Some(*beats),
                    loop_beats,
                    samples,
                    sample_rate: RATE,
                },
            });
            if playing {
                *beats += f64::from(samples) / RATE * tempo / 60.0;
                if let Some((start, end)) = loop_beats
                    && *beats >= end
                {
                    *beats = start + (*beats - end);
                }
            }
        }
    };

    push(&mut steps, &mut beats, tempo, true, None, 150);
    // Loop über anderthalb Takte; das Loopende fällt mitten in Blöcke.
    beats = 2.0;
    push(&mut steps, &mut beats, tempo, true, Some((2.0, 8.0)), 300);
    // Klick ins Lineal.
    beats = 37.75;
    push(&mut steps, &mut beats, tempo, true, None, 100);
    // Tempowechsel.
    tempo = 93.0;
    push(&mut steps, &mut beats, tempo, true, None, 150);
    // Stopp und Neustart vom Anfang.
    push(&mut steps, &mut beats, tempo, false, None, 20);
    beats = 0.0;
    push(&mut steps, &mut beats, tempo, true, None, 100);
    push(&mut steps, &mut beats, tempo, false, None, 5);
    steps
}

/// Was der `Player` ohne Host für dieselben Blöcke ausgibt.
fn expected(session: &[Step], project: Project) -> Vec<Note> {
    let mut player = Player::new(project);
    let mut out = Vec::new();
    let mut notes = Vec::new();
    let mut start = 0_u64;
    for step in session {
        out.clear();
        // CLAP überträgt Positionen als Festkommazahl; der Vergleich rechnet
        // mit denselben gerundeten Werten.
        let fixed = |beats: f64| BeatTime::from_float(beats).to_float();
        let block = Block {
            pos_beats: step.block.pos_beats.map(fixed),
            loop_beats: step
                .block
                .loop_beats
                .map(|(start, end)| (fixed(start), fixed(end))),
            ..step.block
        };
        player.process(&block, &mut out);
        for event in &out {
            let status = event.data[0] & 0xF0;
            let on = status == 0x90 && event.data[2] > 0;
            if on || status == 0x80 || status == 0x90 {
                notes.push((
                    start + u64::from(event.timing),
                    on,
                    event.data[0] & 0x0F,
                    event.data[1],
                ));
            }
        }
        start += u64::from(step.block.samples);
    }
    notes
}

/// Laden und Entladen der Bibliothek ist laut CLAP Sache eines einzigen
/// Threads; Tests laufen aber parallel.
static ENTRY_LOCK: Mutex<()> = Mutex::new(());

/// Was das geladene Plug-in über CLAP ausgibt. `state` ist ein gespeicherter
/// Plug-in-Zustand, den der Host wie beim Öffnen eines DAW-Projekts lädt;
/// `saved` bekommt den Zustand nach der Session.
/// Eine Taste am Eingang: (Block, Sample im Block, an?, Taste).
type KeyPress = (usize, u32, bool, u8);

fn through_clap(session: &[Step], state: Option<&[u8]>, saved: Option<&mut Vec<u8>>) -> Vec<Note> {
    through_clap_with_input(session, state, saved, &[])
}

fn through_clap_with_input(
    session: &[Step],
    state: Option<&[u8]>,
    saved: Option<&mut Vec<u8>>,
    keys: &[KeyPress],
) -> Vec<Note> {
    let _serial = ENTRY_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let host_info = HostInfo::new(
        "Klaus-Testhost",
        "kolkrabeofdoom",
        "https://example.invalid",
        "1.0",
    )
    .expect("Host-Info");
    // SAFETY: Die Datei ist unser eigenes, gerade gebautes Plug-in.
    let entry = unsafe { PluginEntry::load(plugin_path()) }.expect("Plug-in lädt");
    let factory = entry.get_plugin_factory().expect("Plug-in-Fabrik");
    let descriptor = factory
        .plugin_descriptors()
        .find(|descriptor| {
            descriptor
                .id()
                .is_some_and(|id| id.to_bytes() == b"io.github.kolkrabeofdoom.klaus-sequencer-58")
        })
        .expect("Klaus ist in der Datei");
    let id = descriptor.id().expect("ID");

    let mut instance =
        PluginInstance::<TestHost>::new(|_| TestShared, |_| (), &entry, id, &host_info)
            .expect("Instanz");
    let state_ext: Option<PluginState> = instance.plugin_handle().get_extension();
    if let Some(state) = state {
        state_ext
            .expect("Plug-in speichert Zustand")
            .load(&instance.plugin_handle(), &mut &state[..])
            .expect("Zustand lädt");
    }

    let config = PluginAudioConfiguration {
        sample_rate: RATE,
        min_frames_count: 1,
        max_frames_count: MAX_FRAMES,
    };
    let processor = instance.activate(|_, _| (), config).expect("Aktivierung");
    let mut processor = processor.start_processing().expect("Start");

    let mut input_audio = [
        vec![0.0_f32; MAX_FRAMES as usize],
        vec![0.0; MAX_FRAMES as usize],
    ];
    let mut output_audio = [
        vec![0.0_f32; MAX_FRAMES as usize],
        vec![0.0; MAX_FRAMES as usize],
    ];
    let mut input_ports = AudioPorts::with_capacity(2, 1);
    let mut output_ports = AudioPorts::with_capacity(2, 1);
    let mut input_events_buffer = EventBuffer::new();
    let mut output_events_buffer = EventBuffer::new();

    let mut notes = Vec::new();
    let mut start = 0_u64;
    let mut steady_time = 0_u64;
    for (block_index, step) in session.iter().enumerate() {
        let frames = step.block.samples as usize;
        let transport = transport_event(&step.block);
        output_events_buffer.clear();
        input_events_buffer.clear();
        for &(block, time, on, key) in keys {
            if block == block_index {
                let pckn = Pckn::new(0u16, 0u16, u16::from(key), Match::All);
                if on {
                    input_events_buffer.push(&NoteOnEvent::new(time, pckn, 0.7));
                } else {
                    input_events_buffer.push(&NoteOffEvent::new(time, pckn, 0.0));
                }
            }
        }
        let input_events = InputEvents::from_buffer(&input_events_buffer);
        let mut output_events = OutputEvents::from_buffer(&mut output_events_buffer);
        let input = input_ports.with_input_buffers([AudioPortBuffer {
            latency: 0,
            channels: AudioPortBufferType::f32_input_only(
                input_audio
                    .iter_mut()
                    .map(|channel| InputChannel::constant(&mut channel[..frames])),
            ),
        }]);
        let mut output = output_ports.with_output_buffers([AudioPortBuffer {
            latency: 0,
            channels: AudioPortBufferType::f32_output_only(
                output_audio
                    .iter_mut()
                    .map(|channel| &mut channel[..frames]),
            ),
        }]);
        processor
            .process(
                &input,
                &mut output,
                &input_events,
                &mut output_events,
                Some(steady_time),
                Some(&transport),
            )
            .expect("Verarbeitung");

        for event in output_events_buffer.iter() {
            let time = start + u64::from(event.header().time());
            match event.as_core_event() {
                Some(CoreEventSpace::NoteOn(note)) => {
                    let pckn = note.pckn();
                    notes.push((time, true, pckn.raw_channel() as u8, pckn.raw_key() as u8));
                }
                Some(CoreEventSpace::NoteOff(note)) => {
                    let pckn = note.pckn();
                    notes.push((time, false, pckn.raw_channel() as u8, pckn.raw_key() as u8));
                }
                _ => {}
            }
        }
        start += frames as u64;
        steady_time += frames as u64;
    }

    let processor = processor.stop_processing();
    instance.deactivate(processor);
    if let Some(saved) = saved {
        state_ext
            .expect("Plug-in speichert Zustand")
            .save(&instance.plugin_handle(), saved)
            .expect("Zustand speichert");
    }
    notes
}

#[test]
fn plugin_loaded_by_a_clap_host_plays_exactly_like_the_player() {
    let session = session();
    // Gleichzeitige Noten dürfen in beliebiger Reihenfolge kommen, nur nie
    // ein Anschlag vor dem Ende derselben Taste: Deshalb wird nach Zeit,
    // dann Aus vor An, dann Kanal und Taste verglichen.
    let mut expected = expected(&session, demo_project());
    let mut actual = through_clap(&session, None, None);
    expected.sort();
    actual.sort();
    assert!(
        expected.iter().filter(|note| note.1).count() > 100,
        "Die Session soll ordentlich Noten erzeugen"
    );
    for (index, (actual, expected)) in actual.iter().zip(&expected).enumerate() {
        assert_eq!(actual, expected, "Note {index}");
    }
    assert_eq!(actual.len(), expected.len(), "Anzahl der Noten");
}

#[test]
fn every_note_started_through_clap_is_released() {
    let notes = through_clap(&session(), None, None);
    let mut open = std::collections::BTreeMap::<(u8, u8), i32>::new();
    for (time, on, channel, key) in notes {
        let count = open.entry((channel, key)).or_default();
        *count += if on { 1 } else { -1 };
        // In der Reihenfolge, wie die DAW sie bekommt: nie eine Taste doppelt
        // anschlagen und nie eine stumme beenden.
        assert!(
            (0..=1).contains(count),
            "Sample {time}, Kanal {channel}, Taste {key}: {count}"
        );
    }
    assert!(
        open.values().all(|&count| count == 0),
        "hängende Noten: {open:?}"
    );
}

/// Wie eine DAW, die ein gespeichertes Projekt öffnet: Der Zustand enthält
/// ein anderes K.L.A.U.S.-Projekt (hier ein Beispielsong), und das Plug-in
/// spielt danach genau dieses. Beim erneuten Speichern kommt es unverändert
/// wieder heraus.
#[test]
fn project_saved_in_the_daw_comes_back_and_plays() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../installer/beispiele/Pendel in A-Moll.klaus58");
    let song = load_project(&path).expect("Beispiel lädt");

    // Zustand eines frischen Plug-ins holen und das Projekt darin austauschen.
    let mut fresh_state = Vec::new();
    through_clap(&session()[..1], None, Some(&mut fresh_state));
    let mut state = read_state(&fresh_state);
    let fields = state["fields"].as_object_mut().expect("Felder im Zustand");
    let stored = fields.get("project").expect("Projekt im Zustand");
    assert!(stored.is_string(), "Projekt reist als Text");
    fields.insert(
        "project".to_owned(),
        serde_json::Value::String(serde_json::to_string(&song.to_json().unwrap()).unwrap()),
    );
    let state = write_state(&state);

    let session = session();
    let mut saved_again = Vec::new();
    let mut actual = through_clap(&session, Some(&state), Some(&mut saved_again));
    let mut expected = expected(&session, song.clone());
    actual.sort();
    expected.sort();
    assert!(!expected.is_empty());
    assert_eq!(actual, expected, "Plug-in spielt das geladene Projekt");

    let saved_again = read_state(&saved_again);
    let project_json: String =
        serde_json::from_str(saved_again["fields"]["project"].as_str().unwrap()).unwrap();
    assert_eq!(
        klaus_core::persistence::project_from_json(&project_json).unwrap(),
        song,
        "gespeichertes Projekt ist das geladene"
    );
}

/// nice-plug legt vor das JSON des Zustands dessen Länge als 8 Bytes.
fn read_state(bytes: &[u8]) -> serde_json::Value {
    let (length, json) = bytes.split_at(8);
    let length = u64::from_le_bytes(length.try_into().unwrap()) as usize;
    serde_json::from_slice(&json[..length]).expect("Zustand ist JSON")
}

fn write_state(state: &serde_json::Value) -> Vec<u8> {
    let json = serde_json::to_vec(state).unwrap();
    let mut bytes = (json.len() as u64).to_le_bytes().to_vec();
    bytes.extend(json);
    bytes
}

/// Arpeggiator im geladenen Plug-in: Eine gehaltene Taste am Eingang wird
/// arpeggiert statt durchgereicht, die erste Arp-Note sitzt auf dem Sample
/// der Taste, danach im Raster der Arp-Teilung.
#[test]
fn keys_at_the_input_drive_the_arpeggiator() {
    let mut project = demo_project();
    let settings = &mut project.chains[0].arpeggiator;
    settings.enabled = true;
    settings.mode = klaus_core::model::ArpMode::Up;
    settings.octaves = 2;
    settings.ratchets = 1;
    settings.division = klaus_core::model::StepDivision::Sixteenth;
    project.bpm = 120.0;
    // Alle Reihen stumm, damit nur der Arpeggiator spielt.
    for lane in &mut project.lanes {
        lane.muted = true;
    }
    let mut fresh_state = Vec::new();
    through_clap(&session()[..1], None, Some(&mut fresh_state));
    let mut state = read_state(&fresh_state);
    state["fields"]["project"] =
        serde_json::Value::String(serde_json::to_string(&project.to_json().unwrap()).unwrap());
    let state = write_state(&state);

    // DAW steht, Blöcke zu 512 Samples; Taste 60 in Block 2 bei Sample 37.
    let stopped: Vec<Step> = (0..60)
        .map(|_| Step {
            block: Block {
                playing: false,
                tempo: Some(120.0),
                pos_beats: Some(0.0),
                loop_beats: None,
                samples: 512,
                sample_rate: RATE,
            },
        })
        .collect();
    let channel = project.chains[0].route.channel.clamp(1, 16) - 1;
    let notes = through_clap_with_input(&stopped, Some(&state), None, &[(2, 37, true, 60)]);
    let ons: Vec<(u64, u8)> = notes
        .iter()
        .filter(|note| note.1)
        .map(|note| (note.0, note.3))
        .collect();
    assert!(ons.len() >= 4, "{ons:?}");
    assert!(
        notes.iter().all(|note| note.2 == channel),
        "Arp spielt auf dem Kanal der Kette"
    );
    // Sechzehntel bei 120 BPM sind 6000 Samples, zwei Oktaven: 60, 72, 60, ...
    for (index, (at, key)) in ons.iter().enumerate() {
        assert_eq!(*at, 2 * 512 + 37 + index as u64 * 6000, "Arp-Note {index}");
        assert_eq!(*key, [60, 72][index % 2]);
    }
}

/// „Frei laufen“: Hält die DAW an, spielt Klaus nahtlos im Raster weiter;
/// startet sie wieder bei Takt 1, setzt er sich dorthin.
#[test]
fn free_run_keeps_playing_while_the_daw_stands() {
    let mut fresh_state = Vec::new();
    through_clap(&session()[..1], None, Some(&mut fresh_state));
    let mut state = read_state(&fresh_state);
    let params = state["params"]
        .as_object_mut()
        .expect("Parameter im Zustand");
    let free_run = params.get_mut("free_run").expect("Regler „Frei laufen“");
    *free_run = serde_json::json!({ "bool": true });
    let state = write_state(&state);

    let block = |playing: bool, beats: f64| Step {
        block: Block {
            playing,
            tempo: Some(120.0),
            pos_beats: Some(beats),
            loop_beats: None,
            samples: 500,
            sample_rate: RATE,
        },
    };
    let beats_per_block = 500.0 / RATE * 2.0;
    let mut session = Vec::new();
    for index in 0..100 {
        session.push(block(true, f64::from(index) * beats_per_block));
    }
    // DAW steht; ihr Abspielkopf bleibt stehen.
    for _ in 0..200 {
        session.push(block(false, 100.0 * beats_per_block));
    }
    for index in 0..100 {
        session.push(block(true, f64::from(index) * beats_per_block));
    }

    // Erwartet: als liefe die DAW in der Pause einfach weiter.
    let mut continuous = session.clone();
    for (index, step) in continuous.iter_mut().enumerate().skip(100).take(200) {
        step.block.playing = true;
        step.block.pos_beats = Some(index as f64 * beats_per_block);
    }
    let mut expected = expected(&continuous, demo_project());
    let mut actual = through_clap(&session, Some(&state), None);
    expected.sort();
    actual.sort();
    let pause = 100 * 500..300 * 500;
    assert!(
        actual
            .iter()
            .filter(|note| note.1 && pause.contains(&note.0))
            .count()
            > 20,
        "in der Pause spielt Klaus weiter"
    );
    assert_eq!(actual, expected);
}
