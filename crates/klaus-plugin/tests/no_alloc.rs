//! Der Audio-Thread darf keinen Speicher anfordern: Eine Allokation kann
//! beliebig lange dauern und im schlimmsten Fall einen Aussetzer verursachen.
//! Ein zählender Allokator prüft das für den laufenden Betrieb.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use klaus_core::model::Project;
use klaus_plugin::player::{Block, Player};

struct Counting;

thread_local! {
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}

// SAFETY: reicht alles an den System-Allokator weiter und zählt nur mit.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = ALLOCATIONS.try_with(|count| count.set(count.get() + 1));
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let _ = ALLOCATIONS.try_with(|count| count.set(count.get() + 1));
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn allocations() -> usize {
    ALLOCATIONS.with(Cell::get)
}

fn block(beats: f64, playing: bool, loop_beats: Option<(f64, f64)>) -> Block {
    Block {
        playing,
        tempo: Some(120.0),
        pos_beats: Some(beats),
        loop_beats,
        samples: 512,
        sample_rate: 48_000.0,
    }
}

#[test]
fn steady_playback_jumps_loops_and_stops_do_not_allocate() {
    let mut project = Project::demo();
    project.song_clips.clear();
    let mut player = Player::new(project);
    let mut out = Vec::with_capacity(4096);
    let beats_per_block = 512.0 / 48_000.0 * 2.0;

    // Aufwärmen: Beim ersten Start darf die Engine ihre Puffer anlegen.
    for index in 0..400 {
        out.clear();
        player.process(
            &block(f64::from(index) * beats_per_block, true, None),
            &mut out,
        );
    }
    out.clear();
    player.process(&block(0.0, false, None), &mut out);

    let before = allocations();
    for index in 0..2_000 {
        out.clear();
        player.process(
            &block(f64::from(index) * beats_per_block, true, None),
            &mut out,
        );
    }
    assert_eq!(allocations() - before, 0, "Wiedergabe");

    let before = allocations();
    for index in 0..2_000 {
        let beats = (f64::from(index) * beats_per_block) % 6.0;
        out.clear();
        player.process(&block(beats, true, Some((0.0, 6.0))), &mut out);
    }
    assert_eq!(allocations() - before, 0, "Loop");

    let before = allocations();
    for jump in [17.25, 3.0, 64.5, 0.0] {
        out.clear();
        player.process(&block(jump, true, None), &mut out);
    }
    out.clear();
    player.process(&block(0.0, false, None), &mut out);
    assert_eq!(allocations() - before, 0, "Sprünge und Stopp");
}

#[test]
fn song_with_scene_changes_does_not_allocate_after_one_pass() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../installer/beispiele/Kosmische Kadenz.klaus58");
    let project = klaus_core::persistence::load_project(&path).expect("Beispiel lädt");
    let length_beats = project.song_length_pulses() as f64 / 24.0;
    let mut player = Player::new(project);
    let mut out = Vec::with_capacity(4096);
    let beats_per_block = 512.0 / 48_000.0 * 2.0;
    let blocks = (length_beats / beats_per_block) as u32 + 50;

    let pass = |player: &mut Player, out: &mut Vec<_>| {
        for index in 0..blocks {
            out.clear();
            player.process(&block(f64::from(index) * beats_per_block, true, None), out);
        }
        for jump in [17.25, 3.0, 40.5, 0.0] {
            out.clear();
            player.process(&block(jump, true, None), out);
        }
        out.clear();
        player.process(&block(0.0, false, None), out);
    };

    // Der erste Durchlauf darf Puffer anlegen, der zweite nicht mehr.
    pass(&mut player, &mut out);
    let before = allocations();
    pass(&mut player, &mut out);
    assert_eq!(allocations() - before, 0, "Song mit Szenenwechseln");
}

#[test]
fn live_scene_launches_mutes_and_transpose_do_not_allocate() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../installer/beispiele/Kosmische Kadenz.klaus58");
    let mut project = klaus_core::persistence::load_project(&path).expect("Beispiel lädt");
    project.song_clips.clear();
    let scenes = project.scenes.len();
    let mut player = Player::new(project);
    let mut out = Vec::with_capacity(4096);
    let beats_per_block = 512.0 / 48_000.0 * 2.0;

    let pass = |player: &mut Player, out: &mut Vec<_>| {
        for index in 0..3_000_u32 {
            if index % 300 == 0 {
                player.request_scene(index as usize / 300 % scenes);
                player.transpose = (index / 300 % 5) as i8 - 2;
                player.param_mutes[(index / 300 % 8) as usize] ^= true;
            }
            out.clear();
            player.process(&block(f64::from(index) * beats_per_block, true, None), out);
        }
    };
    pass(&mut player, &mut out);
    let before = allocations();
    pass(&mut player, &mut out);
    assert_eq!(allocations() - before, 0, "Szenen, Stumm und Transposition");
}

#[test]
fn arpeggiator_fed_by_input_notes_does_not_allocate() {
    use klaus_core::model::ArpMode;
    use klaus_plugin::arp::{ArpRunner, InputNote};

    let mut project = Project::demo();
    let settings = &mut project.chains[0].arpeggiator;
    settings.enabled = true;
    settings.mode = ArpMode::UpDown;
    settings.octaves = 4;
    settings.ratchets = 3;
    let mut runner = ArpRunner::default();
    let mut out = Vec::with_capacity(4096);

    let pass = |runner: &mut ArpRunner, out: &mut Vec<_>| {
        for block in 0..2_000_u32 {
            let pitch = 48 + (block / 50 % 24) as u8;
            let inputs = [
                InputNote {
                    timing: 7,
                    on: block % 50 == 0,
                    pitch,
                    velocity: 90,
                },
                InputNote {
                    timing: 300,
                    on: false,
                    pitch: pitch.saturating_sub(1),
                    velocity: 0,
                },
            ];
            let inputs = if block % 25 == 0 { &inputs[..] } else { &[] };
            out.clear();
            runner.process(&project, Some(0), inputs, 512, 48_000.0, out);
        }
    };
    pass(&mut runner, &mut out);
    let before = allocations();
    pass(&mut runner, &mut out);
    assert_eq!(allocations() - before, 0, "Arpeggiator");
}
