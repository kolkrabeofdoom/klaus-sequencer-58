use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Color32, Layout, RichText, Sense, Stroke, TextureHandle};

use crate::arpeggiator::{Arpeggiator, build_arp_sequence};
use crate::engine::next_timed_index;
use crate::generator::{GenerationMode, generate_lane};
use crate::library::{
    AppSettings, PROJECT_EXTENSION, ProjectCard, UI_ZOOM_MAX, UI_ZOOM_MIN, default_settings_path,
    load_settings, save_settings,
};
use crate::midi::{
    MidiEvent, MidiInputEvent, MidiInputMessage, MidiInputService, MidiService, MidiStatus,
    NoteInput, control_change, decode_note, note_off, note_on, sound_selection_messages,
};
use crate::midi_export::{ExportLayout, export_song_as};
use crate::model::{
    ArpMode, AutomationLane, Chain, ClipTransition, DeviceProfile, Direction, DrumNote,
    GeneratorRole, LaneGeneratorConfig, LaneKind, MidiClockMode, MusicalScale, NoteEvent,
    PerformanceAction, PerformanceEvent, PerformanceLoop, Project, STEPS_PER_LANE,
    SceneLaunchQuantization, SongClip, SongClipSource, SongMarker, Step, StepDivision, StepState,
    TrigCondition, controller_name,
};
use crate::persistence::{default_autosave_path, load_project, save_project_atomic};
use crate::presets::{ArpPreset, PresetLibrary, default_preset_path, load_presets, save_presets};
use crate::sequencer::{SequencerCore, SequencerThread, SharedCore, lock};
use crate::step_edit::{self, StepClipboard, StepRange};
use crate::take_edit::{self, TakeClipboard};
use crate::theme;
use crate::transport::{Transport, TransportOutput};
pub(crate) use project_browser::ProjectRequest;

mod about;
mod composer;
mod generator_window;
mod import_window;
mod inspector;
mod labels;
mod matrix;
mod midi_io;
mod performance;
mod piano_roll;
mod project_browser;
mod project_io;
mod scene_generator_window;
mod scene_timeline;
mod toolbar;
mod transport_actions;

const PIANO_ROLL_MIN_HEIGHT: f32 = 150.0;
const PIANO_ROLL_DEFAULT_HEIGHT: f32 = 400.0;
/// Höhe, bei der alle acht Matrixreihen ohne Scrollen sichtbar sind. Das
/// geteilte Piano-Roll bekommt anfangs nur, was darüber hinaus frei ist.
const MATRIX_COMFORT_HEIGHT: f32 = 420.0;
/// Unterhalb dieser logischen Fensterhöhe wird das Layout kompakt: Die
/// MIDI-Leiste klappt ein. Trifft etwa 1920 × 1280 bei 150 und 200 %.
const COMPACT_HEIGHT: f32 = 900.0;
/// Unterhalb dieser Höhe startet das geteilte Piano-Roll eingeklappt, damit
/// die Matrix genug Platz behält (1920 × 1280 bei 200 %).
const PIANO_ROLL_COLLAPSE_HEIGHT: f32 = 700.0;
/// Eine Zeile Touch-Tasten (44 px) plus Rand.
const PIANO_ROLL_COLLAPSED_HEIGHT: f32 = 56.0;
/// Unter dieser Breite wandert die MIDI-Clock in die MIDI-Leiste.
const NARROW_WIDTH: f32 = 1100.0;
/// Ab dieser Breite zeigt die Projektleiste den Dateinamen.
const WIDE_WIDTH: f32 = 1200.0;
const MATRIX_MIN_HEIGHT: f32 = 160.0;

/// Ein Finger (oder die Maus) zieht über eine Matrixzeile und setzt alle
/// berührten Steps auf denselben Zustand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PaintStroke {
    lane: usize,
    origin: usize,
    /// Zielzustand: Step aktiv (Edit) bzw. Live-Skip gesetzt (Perform).
    value: bool,
    /// Wurde schon ein zweiter Step berührt? Erst dann ist es ein Strich und
    /// kein Tipp.
    painting: bool,
    visited: [bool; STEPS_PER_LANE],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WorkMode {
    Edit,
    Perform,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InputMode {
    Live,
    ChordCapture,
    StepRecord,
    QuantizedLive,
}

#[derive(Debug, Clone)]
struct GeneratorPreview {
    lane: usize,
    steps: Vec<Step>,
    seed: u64,
    mode: GenerationMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GeneratorAction {
    Generate,
    Variant,
    Mutate,
    Apply,
    Discard,
    ResetProfile,
    OpenSceneGenerator,
}

pub struct KlausApp {
    pub project: Project,
    transport: Transport,
    /// Gemeinsamer Zustand mit dem Sequencer-Thread; wird beim ersten Frame angelegt.
    sequencer_core: Option<SharedCore>,
    sequencer_thread: Option<SequencerThread>,
    mode: WorkMode,
    selected_lane: usize,
    selected_step: usize,
    global_live_skip: bool,
    about_open: bool,
    splash_texture: TextureHandle,
    midi: MidiService,
    midi_ports: Vec<String>,
    selected_output: Option<String>,
    midi_status: MidiStatus,
    autosave_path: PathBuf,
    last_autosave: Instant,
    last_saved_json: String,
    /// Stand beim letzten Speichern oder Öffnen einer Projektdatei; Grundlage
    /// für die Frage nach ungesicherten Änderungen.
    file_saved_json: String,
    settings: AppSettings,
    settings_path: PathBuf,
    project_browser_open: bool,
    /// MIDI-Leiste im kompakten Layout ausgeklappt.
    midi_bar_open: bool,
    /// Geteiltes Piano-Roll eingeklappt; `None` = beim ersten Bild nach
    /// Fensterhöhe entscheiden.
    piano_roll_collapsed: Option<bool>,
    /// Höhe der Notenzeilen relativ zur Touch-Mindestgröße (1,0 bis 2,0).
    piano_row_zoom: f32,
    /// Laufender Malstrich über die Matrix.
    paint_stroke: Option<PaintStroke>,
    /// Fläche der Matrix im letzten Bild (für Layout-Tests und Gesten).
    matrix_rect: egui::Rect,
    recent_cards: Vec<ProjectCard>,
    folder_cards: Vec<ProjectCard>,
    /// Wartet auf die Antwort, was mit ungesicherten Änderungen geschieht.
    pending_request: Option<ProjectRequest>,
    save_status: String,
    midi_input: MidiInputService,
    midi_input_ports: Vec<String>,
    selected_input: Option<String>,
    midi_input_status: MidiStatus,
    input_mode: InputMode,
    midi_thru: bool,
    capture_notes: BTreeMap<u8, u8>,
    arp: Arpeggiator,
    arp_status: String,
    scene_timeline_open: bool,
    selected_scene_timeline_entry: Option<usize>,
    last_external_clock: Option<Instant>,
    clock_status: String,
    project_path: Option<PathBuf>,
    undo_stack: Vec<Project>,
    redo_stack: Vec<Project>,
    history_project: Project,
    generator_open: bool,
    generator_preview: Option<GeneratorPreview>,
    generator_status: String,
    sound_status: String,
    performance_window_open: bool,
    selected_performance_event: Option<usize>,
    composer_open: bool,
    composer_fullscreen: bool,
    piano_roll_window_open: bool,
    piano_roll_fullscreen: bool,
    piano_roll_restore_rect: Option<egui::Rect>,
    /// Anker einer Mehrfachauswahl; `None` heißt: nur der gewählte Step.
    selection_anchor: Option<usize>,
    /// Touch-Modus: Tipps auf die Stepnummern erweitern die Auswahl.
    range_select: bool,
    step_clipboard: Option<StepClipboard>,
    /// Projektübergreifende Preset-Bibliothek und ihr Speicherort.
    preset_library: PresetLibrary,
    preset_path: PathBuf,
    preset_name_input: String,
    preset_status: String,
    device_name_input: String,
    device_status: String,
    piano_roll_status: String,
    selected_song_clip: Option<usize>,
    selected_song_marker: Option<usize>,
    /// Pixel pro Takt in der Composer-Zeitleiste.
    composer_zoom: f32,
    /// Zuletzt angetippter Takt; Ziel für neue Marker und „AB CURSOR“.
    composer_cursor_bar: u32,
    selected_automation_lane: Option<usize>,
    selected_automation_point: Option<usize>,
    /// Gerade gezogener Automationspunkt (Spur, Punkt).
    automation_drag: Option<(usize, usize)>,
    /// Takt-Bereich im Performance-Fenster: Anfang (ab 0) und Ende (exklusiv).
    take_range_start: u32,
    take_range_end: u32,
    /// Zieltakt (ab 0) für Einfügen und Überlagern.
    take_paste_bar: u32,
    take_clipboard: Option<TakeClipboard>,
    /// Pixel pro Takt der Take-Zeitleiste; `None` = an die Breite angepasst.
    performance_zoom: Option<f32>,
    /// Spuraufteilung beim MIDI-Export (Sitzungszustand).
    export_layout: ExportLayout,
    /// Offener MIDI-Importdialog.
    midi_import: Option<import_window::MidiImportDialog>,
    scene_generator_open: bool,
    /// Reihen, die der Szenengenerator unverändert lässt.
    scene_generator_keep: Vec<bool>,
    scene_generator_name: String,
}

impl KlausApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install(&cc.egui_ctx);
        let image = image::load_from_memory(include_bytes!(
            "../../assets/klaussequencer58-info-splash.png"
        ))
        .expect("kanonische Splashgrafik muss lesbar sein")
        .to_rgba8();
        let size = [image.width() as usize, image.height() as usize];
        let color_image = egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw());
        let splash_texture = cc.egui_ctx.load_texture(
            "klaussequencer58-info-splash",
            color_image,
            egui::TextureOptions::LINEAR,
        );

        let settings = load_settings(&default_settings_path());
        cc.egui_ctx
            .set_zoom_factor(settings.ui_zoom.clamp(UI_ZOOM_MIN, UI_ZOOM_MAX));
        let autosave_path = default_autosave_path();
        let (mut project, mut save_status) = if autosave_path.exists() {
            match load_project(&autosave_path) {
                Ok(project) => (project, "AUTOSAVE WIEDERHERGESTELLT".to_owned()),
                Err(error) => (Project::demo(), format!("AUTOSAVE-FEHLER · {error}")),
            }
        } else {
            (Project::demo(), "AUTOSAVE BEREIT".to_owned())
        };
        let promo_capture = std::env::var_os("KLAUS_PROMO_CAPTURE").is_some();
        let timeline_capture = std::env::var_os("KLAUS_TIMELINE_CAPTURE").is_some();
        let composer_capture = std::env::var_os("KLAUS_COMPOSER_CAPTURE").is_some();
        if promo_capture || timeline_capture || composer_capture {
            project = Project::demo();
            save_status = "DEMO-CAPTURE".to_owned();
        }
        if promo_capture {
            let promo_notes: &[(usize, &[u8])] = &[
                (0, &[48, 52, 55]),
                (1, &[50]),
                (2, &[53, 57]),
                (3, &[51, 55, 58]),
                (5, &[52, 55]),
                (6, &[54]),
                (8, &[48, 55]),
                (10, &[50, 53, 57]),
                (13, &[52, 59]),
                (15, &[55]),
            ];
            if let Some(lane) = project.lanes.get_mut(4) {
                for step in &mut lane.steps {
                    *step = Step::rest();
                }
                for (step_index, pitches) in promo_notes {
                    lane.steps[*step_index].state = StepState::Active;
                    lane.steps[*step_index].notes =
                        pitches.iter().copied().map(NoteEvent::new).collect();
                }
            }
            if let Some(chain) = project
                .chains
                .iter_mut()
                .find(|chain| chain.lane_ids.contains(&4))
            {
                chain.route.sound.enabled = true;
                chain.route.sound.bank_msb = Some(87);
                chain.route.sound.bank_lsb = Some(0);
                chain.route.sound.program = 17;
            }
        }
        if timeline_capture {
            let scene_id = project.scenes.first().map_or(0, |scene| scene.id);
            project.performance_timeline = vec![
                PerformanceEvent {
                    pulse: 0,
                    action: PerformanceAction::TransportStart,
                },
                PerformanceEvent {
                    pulse: 48,
                    action: PerformanceAction::LiveSkip {
                        lane: 0,
                        step: 11,
                        enabled: true,
                    },
                },
                PerformanceEvent {
                    pulse: 96,
                    action: PerformanceAction::SceneLaunch { scene_id },
                },
                PerformanceEvent {
                    pulse: 144,
                    action: PerformanceAction::LiveSkip {
                        lane: 0,
                        step: 11,
                        enabled: false,
                    },
                },
                PerformanceEvent {
                    pulse: 192,
                    action: PerformanceAction::TransportStop,
                },
            ];
            project.performance_takes[0].name = "BERLIN NACHT".to_owned();
            project.performance_takes[0].loop_block = Some(PerformanceLoop {
                start_pulse: 48,
                end_pulse: 192,
                passes: 4,
            });
            project.sync_active_performance_take();
            project.add_performance_take(true);
            project.performance_takes[1].name = "BERLIN NACHT · VARIANTE".to_owned();
            project.select_performance_take(0);
        }
        if composer_capture {
            let take_id = project.performance_takes[0].id;
            let scene_id = project.scenes[0].id;
            let first = project.add_song_clip(SongClipSource::Scene { scene_id });
            project.song_clips[first].name = "INTRO".to_owned();
            project.song_clips[first].bars = 4;
            let second = project.add_song_clip(SongClipSource::Take { take_id });
            project.song_clips[second].name = "PULS".to_owned();
            project.song_clips[second].bars = 8;
            project.song_clips[second].repeats = 2;
            project.song_clips[second].transpose = 7;
            let third = project.add_song_clip(SongClipSource::Scene { scene_id });
            project.song_clips[third].name = "FINALE".to_owned();
            project.song_clips[third].bars = 4;
        }

        let preset_path = default_preset_path();
        let (preset_library, preset_status) = match load_presets(&preset_path) {
            Ok(library) => (library, String::new()),
            Err(error) => (PresetLibrary::default(), error),
        };
        let selected_output = project
            .chains
            .iter()
            .find_map(|chain| chain.route.output_name.clone());
        let last_saved_json = project.to_json().unwrap_or_default();
        let history_project = project.clone();
        let selected_lane = if promo_capture { 4 } else { 0 };
        let generator_preview = promo_capture.then(|| GeneratorPreview {
            lane: selected_lane,
            steps: generate_lane(
                &project.generation_plan,
                selected_lane,
                project.lanes[selected_lane].kind,
                &project.lanes[selected_lane].steps,
                GenerationMode::Generate,
            ),
            seed: project.generation_plan.seed,
            mode: GenerationMode::Generate,
        });

        Self {
            project,
            transport: Transport::default(),
            sequencer_core: None,
            sequencer_thread: None,
            mode: WorkMode::Edit,
            selected_lane,
            selected_step: 0,
            global_live_skip: false,
            about_open: !promo_capture && !timeline_capture && !composer_capture,
            splash_texture,
            midi: MidiService::new(),
            midi_ports: Vec::new(),
            selected_output,
            midi_status: MidiStatus::Disconnected,
            autosave_path,
            last_autosave: Instant::now(),
            file_saved_json: last_saved_json.clone(),
            last_saved_json,
            settings,
            settings_path: default_settings_path(),
            project_browser_open: false,
            midi_bar_open: false,
            piano_roll_collapsed: None,
            piano_row_zoom: 1.0,
            paint_stroke: None,
            matrix_rect: egui::Rect::NOTHING,
            recent_cards: Vec::new(),
            folder_cards: Vec::new(),
            pending_request: None,
            save_status,
            midi_input: MidiInputService::new(),
            midi_input_ports: Vec::new(),
            selected_input: None,
            midi_input_status: MidiStatus::Disconnected,
            input_mode: InputMode::Live,
            midi_thru: true,
            capture_notes: BTreeMap::new(),
            arp: Arpeggiator::default(),
            arp_status: "ARP BEREIT".to_owned(),
            scene_timeline_open: false,
            selected_scene_timeline_entry: None,
            last_external_clock: None,
            clock_status: "CLOCK INTERN".to_owned(),
            project_path: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            history_project,
            generator_open: promo_capture,
            generator_preview,
            generator_status: if promo_capture {
                "PROMO-VORSCHAU · SEED 58".to_owned()
            } else {
                "KLAUS WARTET AUF EIN MOTIV".to_owned()
            },
            sound_status: "SOUND-ZIEL BEREIT".to_owned(),
            performance_window_open: timeline_capture,
            selected_performance_event: None,
            composer_open: composer_capture,
            composer_fullscreen: false,
            piano_roll_window_open: false,
            piano_roll_fullscreen: false,
            piano_roll_restore_rect: None,
            selection_anchor: None,
            range_select: false,
            step_clipboard: None,
            preset_library,
            preset_path,
            preset_name_input: String::new(),
            preset_status,
            device_name_input: String::new(),
            device_status: String::new(),
            piano_roll_status: String::new(),
            selected_song_clip: composer_capture.then_some(1),
            selected_song_marker: None,
            composer_zoom: composer::DEFAULT_ZOOM,
            composer_cursor_bar: 0,
            selected_automation_lane: None,
            selected_automation_point: None,
            automation_drag: None,
            take_range_start: 0,
            take_range_end: 1,
            take_paste_bar: 0,
            take_clipboard: None,
            performance_zoom: None,
            export_layout: ExportLayout::default(),
            midi_import: None,
            scene_generator_open: false,
            scene_generator_keep: Vec::new(),
            scene_generator_name: String::new(),
        }
    }
}

impl eframe::App for KlausApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Projekt und Transport für die Dauer dieses Frames vom Sequencer-Thread
        // ausleihen. Der Thread wartet so lange; dank Vorausplanung ist das nicht
        // hörbar, solange ein Frame kürzer ist als die Vorausplanung.
        let core = self.ensure_sequencer();
        let mut shared = lock(&core);
        std::mem::swap(&mut self.project, &mut shared.project);
        std::mem::swap(&mut self.transport, &mut shared.transport);
        std::mem::swap(&mut self.arp, &mut shared.arp);
        if let Some(status) = shared.clock_status.take() {
            self.clock_status = status;
        }
        self.last_external_clock = shared.last_external_clock;
        self.frame(ui);
        self.arp.chain = self.selected_chain_index();
        std::mem::swap(&mut self.project, &mut shared.project);
        std::mem::swap(&mut self.transport, &mut shared.transport);
        std::mem::swap(&mut self.arp, &mut shared.arp);
    }
}

impl KlausApp {
    /// Strg + / − / 0 ändern den Zoom direkt in egui; hier wird er begrenzt
    /// und für den nächsten Start gemerkt.
    fn sync_ui_zoom(&mut self, ctx: &egui::Context) {
        let zoom = ctx.zoom_factor();
        let clamped = zoom.clamp(UI_ZOOM_MIN, UI_ZOOM_MAX);
        if (clamped - zoom).abs() > f32::EPSILON {
            ctx.set_zoom_factor(clamped);
        }
        if (clamped - self.settings.ui_zoom).abs() > 0.001 {
            self.settings.ui_zoom = clamped;
            self.store_settings();
        }
    }
}

/// Kompaktes Layout für kleine logische Fenster, etwa Convertibles bei 150
/// oder 200 % Skalierung.
fn is_compact(ctx: &egui::Context) -> bool {
    ctx.content_rect().height() < COMPACT_HEIGHT
}

impl KlausApp {
    /// Startet beim ersten Frame den Sequencer-Thread und übergibt ihm Projekt
    /// und Transport. Tests, die nur einzelne Panels zeichnen, starten keinen Thread.
    fn ensure_sequencer(&mut self) -> SharedCore {
        if let Some(core) = &self.sequencer_core {
            return Arc::clone(core);
        }
        let project = std::mem::take(&mut self.project);
        let transport = std::mem::take(&mut self.transport);
        let arp = std::mem::take(&mut self.arp);
        let core = Arc::new(Mutex::new(SequencerCore::new(project, transport, arp)));
        self.sequencer_thread = Some(SequencerThread::spawn(
            Arc::clone(&core),
            self.midi.sender(),
            self.midi_input.take_clock_receiver(),
        ));
        self.sequencer_core = Some(Arc::clone(&core));
        core
    }

    /// Holt Projekt und Transport endgültig vom Sequencer-Thread zurück.
    fn shutdown_sequencer(&mut self) {
        if let Some(mut thread) = self.sequencer_thread.take() {
            thread.stop();
        }
        if let Some(core) = self.sequencer_core.take() {
            let mut shared = lock(&core);
            std::mem::swap(&mut self.project, &mut shared.project);
            std::mem::swap(&mut self.transport, &mut shared.transport);
            std::mem::swap(&mut self.arp, &mut shared.arp);
        }
    }

    fn frame(&mut self, root: &mut egui::Ui) {
        let ctx = &root.ctx().clone();
        self.poll_midi_events();
        let save_as = ctx.input(|input| {
            input.modifiers.command && input.modifiers.shift && input.key_pressed(egui::Key::S)
        });
        let save = ctx.input(|input| {
            input.modifiers.command && !input.modifiers.shift && input.key_pressed(egui::Key::S)
        });
        let open = ctx.input(|input| input.modifiers.command && input.key_pressed(egui::Key::O));
        let undo = ctx.input(|input| {
            input.modifiers.command && !input.modifiers.shift && input.key_pressed(egui::Key::Z)
        });
        let redo = ctx.input(|input| {
            input.modifiers.command
                && (input.key_pressed(egui::Key::Y)
                    || (input.modifiers.shift && input.key_pressed(egui::Key::Z)))
        });
        if save_as {
            self.save_project_as();
        } else if save {
            self.save_project();
        }
        if open {
            self.open_project();
        }
        if undo {
            self.undo();
        }
        if redo {
            self.redo();
        }
        self.handle_step_shortcuts(ctx);
        self.sync_ui_zoom(ctx);
        self.capture_history_change();
        self.autosave_if_needed();
        if self.project.midi_clock_mode == MidiClockMode::Follower {
            if self
                .last_external_clock
                .is_none_or(|last| last.elapsed() > Duration::from_secs(1))
            {
                self.clock_status = "WARTE AUF MIDI CLOCK".to_owned();
            }
            // Externe Clock kann den Transport jederzeit starten: Anzeige aktuell halten.
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        // Noten, Arpeggiator und Clock plant der Sequencer-Thread; hier nur die
        // Anzeige der Lauflichter aktuell halten.
        if self.transport.engine.playing {
            ctx.request_repaint();
        }

        self.top_bar(root);
        self.project_bar(root);
        if !is_compact(ctx) || self.midi_bar_open {
            self.midi_bar(root);
        }
        self.scenes_bar(root);
        self.piano_roll(root);
        self.inspector(root);
        self.matrix(root);
        self.piano_roll_window(ctx);
        self.generator_window(ctx);
        self.performance_window(ctx);
        self.midi_import_window(ctx);
        self.scene_generator_window(ctx);
        self.project_browser_window(ctx);
        self.scene_timeline_window(ctx);
        self.composer_window(ctx);
        self.about_window(ctx);
    }
}

impl Drop for KlausApp {
    fn drop(&mut self) {
        self.shutdown_sequencer();
        self.project.sync_all_active_patterns();
        self.project.sync_active_performance_take();
        let _ = save_project_atomic(&self.project, &self.autosave_path);
    }
}

#[cfg(test)]
mod tests {
    /// egui 0.37 verlangt, dass Textur-Änderungen verarbeitet werden; Tests
    /// zeichnen nichts, also werden sie hier verworfen.
    trait RunTest {
        fn run_test(
            &self,
            input: eframe::egui::RawInput,
            run_ui: impl FnMut(&mut eframe::egui::Ui),
        ) -> eframe::egui::FullOutput;
    }

    impl RunTest for eframe::egui::Context {
        fn run_test(
            &self,
            input: eframe::egui::RawInput,
            run_ui: impl FnMut(&mut eframe::egui::Ui),
        ) -> eframe::egui::FullOutput {
            let mut output = self.run_ui(input, run_ui);
            output.textures_delta.clear();
            output
        }
    }

    use super::labels::performance_position_label;
    use crate::model::{DeviceProfile, DrumNote};
    use crate::transport::quantization_boundary_crossed;

    #[test]
    fn note_labels_use_ascii_sharps() {
        assert_eq!(super::labels::root_name(8), "G#");
        assert_eq!(
            super::labels::note_name(56, crate::model::LaneKind::Melody),
            "G#3"
        );
    }

    #[test]
    fn toolbar_panels_reserve_their_touch_control_height() {
        let ctx = eframe::egui::Context::default();
        let cc = eframe::CreationContext::_new_kittest(ctx.clone());
        let mut app = super::KlausApp::new(&cc);
        // Keep Drop's autosave away from the user's project.
        let autosave =
            std::env::temp_dir().join(format!("klaus-layout-test-{}.json", std::process::id()));
        app.autosave_path = autosave.clone();
        app.project = crate::model::Project::demo();
        for width in [1024.0, 1440.0, 1920.0] {
            for system_theme in [eframe::egui::Theme::Light, eframe::egui::Theme::Dark] {
                let input = eframe::egui::RawInput {
                    screen_rect: Some(eframe::egui::Rect::from_min_size(
                        eframe::egui::Pos2::ZERO,
                        eframe::egui::vec2(width, 1120.0),
                    )),
                    system_theme: Some(system_theme),
                    ..Default::default()
                };
                // Include the first frame and subsequent stabilized frames.
                for _ in 0..3 {
                    let output = ctx.run_test(input.clone(), |ui| {
                        let ctx = &ui.ctx().clone();
                        app.top_bar(ui);
                        app.project_bar(ui);
                        app.midi_bar(ui);
                        app.scenes_bar(ui);
                        let mut bottom = 0.0;
                        for (id, minimum) in [
                            ("top_bar", 68.0),
                            ("project_bar", 52.0),
                            ("midi_bar", 102.0),
                            ("scenes_bar", 64.0),
                        ] {
                            let rect = eframe::egui::containers::panel::PanelState::load(
                                ctx,
                                ui.scope_id().with_salt(eframe::egui::IdSalt::new(id)),
                            )
                            .unwrap()
                            .outer_rect;
                            assert!(rect.height() >= minimum, "{id}: {rect:?}");
                            assert!(rect.top() >= bottom, "overlapping panel {id}");
                            bottom = rect.bottom();
                        }
                        assert!(ui.available_rect_before_wrap().height() > 0.0);
                    });
                    for shape in output.shapes {
                        if let eframe::egui::epaint::Shape::Rect(rect) = shape.shape
                            && rect.fill == crate::theme::PANEL_RAISED
                        {
                            assert!(
                                shape.clip_rect.expand(0.5).contains_rect(rect.rect),
                                "toolbar control clipped at width {width}: {:?} by {:?}",
                                rect.rect,
                                shape.clip_rect
                            );
                        }
                    }
                }
            }
        }
        drop(app);
        let _ = std::fs::remove_file(autosave);
    }

    #[test]
    fn chain_matrix_scrolls_when_the_window_is_short() {
        let ctx = eframe::egui::Context::default();
        let cc = eframe::CreationContext::_new_kittest(ctx.clone());
        let mut app = super::KlausApp::new(&cc);
        // Keep Drop's autosave away from the user's project.
        let autosave = std::env::temp_dir().join(format!(
            "klaus-matrix-layout-test-{}.json",
            std::process::id()
        ));
        app.autosave_path = autosave.clone();
        app.project = crate::model::Project::demo();

        let input = eframe::egui::RawInput {
            screen_rect: Some(eframe::egui::Rect::from_min_size(
                eframe::egui::Pos2::ZERO,
                eframe::egui::vec2(1440.0, 720.0),
            )),
            system_theme: Some(eframe::egui::Theme::Dark),
            ..Default::default()
        };
        let mut matrix_size = (0.0, 0.0);
        for _ in 0..3 {
            let _ = ctx.run_test(input.clone(), |ui| {
                app.top_bar(ui);
                app.project_bar(ui);
                app.midi_bar(ui);
                app.scenes_bar(ui);
                app.piano_roll(ui);
                app.inspector(ui);
                matrix_size = app.matrix(ui);
            });
        }

        let (content_height, viewport_height) = matrix_size;
        assert!(viewport_height > 0.0, "matrix viewport has no height");
        assert!(
            content_height > viewport_height,
            "matrix rows must overflow at 720 px: content={content_height}, viewport={viewport_height}"
        );

        drop(app);
        let _ = std::fs::remove_file(autosave);
    }

    #[test]
    fn piano_roll_honors_a_resized_height_and_exposes_more_rows() {
        let ctx = eframe::egui::Context::default();
        let cc = eframe::CreationContext::_new_kittest(ctx.clone());
        let mut app = super::KlausApp::new(&cc);
        // Keep Drop's autosave away from the user's project.
        let autosave = std::env::temp_dir().join(format!(
            "klaus-piano-roll-layout-test-{}.json",
            std::process::id()
        ));
        app.autosave_path = autosave.clone();
        app.project = crate::model::Project::demo();

        let input = eframe::egui::RawInput {
            screen_rect: Some(eframe::egui::Rect::from_min_size(
                eframe::egui::Pos2::ZERO,
                eframe::egui::vec2(1440.0, 1120.0),
            )),
            system_theme: Some(eframe::egui::Theme::Dark),
            ..Default::default()
        };
        let mut default_size = (0.0, 0.0);
        let _ = ctx.run_test(input.clone(), |ui| {
            app.top_bar(ui);
            app.project_bar(ui);
            app.midi_bar(ui);
            app.scenes_bar(ui);
            default_size = app.piano_roll(ui);
        });

        let requested_height = 560.0;
        let mut resized_size = (0.0, 0.0);
        let _ = ctx.run_test(input, |ui| {
            let ctx = &ui.ctx().clone();
            app.top_bar(ui);
            app.project_bar(ui);
            app.midi_bar(ui);
            app.scenes_bar(ui);
            ctx.data_mut(|data| {
                data.insert_persisted(
                    ui.scope_id()
                        .with_salt(eframe::egui::IdSalt::new("piano_roll")),
                    eframe::egui::containers::panel::PanelState {
                        outer_rect: eframe::egui::Rect::from_min_size(
                            eframe::egui::Pos2::ZERO,
                            eframe::egui::vec2(1440.0, requested_height),
                        ),
                    },
                );
            });
            resized_size = app.piano_roll(ui);
        });

        assert!(
            default_size.1 >= 4.0 * 44.0,
            "default piano roll must expose at least four touch rows: {default_size:?}"
        );
        assert!(
            (resized_size.0 - requested_height).abs() <= 1.0,
            "piano roll ignored stored resize: {resized_size:?}"
        );
        assert!(
            resized_size.1 > default_size.1 + 100.0,
            "larger panel did not expose more row space: default={default_size:?}, resized={resized_size:?}"
        );

        drop(app);
        let _ = std::fs::remove_file(autosave);
    }

    #[test]
    fn piano_roll_workspace_opens_with_a_large_editing_area() {
        let ctx = eframe::egui::Context::default();
        let cc = eframe::CreationContext::_new_kittest(ctx.clone());
        let mut app = super::KlausApp::new(&cc);
        // Keep Drop's autosave away from the user's project.
        let autosave = std::env::temp_dir().join(format!(
            "klaus-piano-roll-workspace-test-{}.json",
            std::process::id()
        ));
        app.autosave_path = autosave.clone();
        app.project = crate::model::Project::demo();
        app.piano_roll_window_open = true;

        let input = eframe::egui::RawInput {
            screen_rect: Some(eframe::egui::Rect::from_min_size(
                eframe::egui::Pos2::ZERO,
                eframe::egui::vec2(1440.0, 1000.0),
            )),
            system_theme: Some(eframe::egui::Theme::Dark),
            ..Default::default()
        };
        let mut viewport_height = 0.0;
        for _ in 0..3 {
            let _ = ctx.run_test(input.clone(), |ui| {
                let ctx = &ui.ctx().clone();
                viewport_height = app.piano_roll_window(ctx).unwrap_or_default();
            });
        }
        let windowed_viewport_height = viewport_height;

        app.piano_roll_fullscreen = true;
        for _ in 0..2 {
            let _ = ctx.run_test(input.clone(), |ui| {
                let ctx = &ui.ctx().clone();
                viewport_height = app.piano_roll_window(ctx).unwrap_or_default();
            });
        }

        assert!(app.piano_roll_window_open);
        assert!(
            windowed_viewport_height >= 500.0,
            "piano-roll workspace is too small: {windowed_viewport_height}"
        );
        assert!(
            viewport_height >= windowed_viewport_height + 200.0,
            "fullscreen did not enlarge the editing area: windowed={windowed_viewport_height}, fullscreen={viewport_height}"
        );

        drop(app);
        let _ = std::fs::remove_file(autosave);
    }

    #[test]
    fn scene_timeline_switches_at_bar_boundaries_and_stops_at_the_end() {
        let ctx = eframe::egui::Context::default();
        let cc = eframe::CreationContext::_new_kittest(ctx);
        let mut app = super::KlausApp::new(&cc);
        let autosave = std::env::temp_dir().join(format!(
            "klaus-scene-timeline-test-{}.json",
            std::process::id()
        ));
        app.autosave_path = autosave.clone();
        app.project = crate::model::Project::demo();
        let first_scene_id = app.project.scenes[0].id;
        let second_scene = app.project.duplicate_scene(0).expect("duplicate scene");
        let second_scene_id = app.project.scenes[second_scene].id;
        let first = app
            .project
            .add_scene_timeline_entry(first_scene_id)
            .expect("add first scene");
        let second = app
            .project
            .add_scene_timeline_entry(second_scene_id)
            .expect("add second scene");
        app.project.scene_timeline[first].bars = 1;
        app.project.scene_timeline[second].bars = 1;

        app.start_scene_timeline_playback();
        assert_eq!(app.project.active_scene, Some(0));
        assert!(app.transport.scene_timeline_playback_active);

        app.transport
            .update_scene_timeline_playback(&mut app.project, 96);
        assert_eq!(app.project.active_scene, Some(1));
        assert_eq!(app.transport.scene_timeline_entry_index, 1);

        app.transport
            .update_scene_timeline_playback(&mut app.project, 192);
        assert!(!app.transport.scene_timeline_playback_active);
        assert!(!app.transport.engine.playing);

        drop(app);
        let _ = std::fs::remove_file(autosave);
    }

    /// 1920 × 1280 wie beim HP Elite x2 G4 bei 100, 125, 150 und 200 %, dazu
    /// das kleinste erlaubte Fenster: Nichts ragt seitlich aus dem Bild, jede
    /// Matrixzeile passt in die Breite, und die Matrix zeigt (fast) alle acht
    /// Reihen.
    #[test]
    fn layout_fits_convertible_scales_and_the_minimum_window() {
        use eframe::egui;
        let cases = [
            ("100 %", 1.0_f32, egui::vec2(1920.0, 1280.0), 380.0),
            ("125 %", 1.25, egui::vec2(1536.0, 1024.0), 380.0),
            ("150 %", 1.5, egui::vec2(1280.0, 853.3), 380.0),
            ("200 %", 2.0, egui::vec2(960.0, 640.0), 380.0),
            // Im kleinsten Fenster scrollt die Matrix etwas.
            ("Mindestfenster", 1.0, egui::vec2(900.0, 600.0), 340.0),
        ];
        for (name, scale, size, matrix_height) in cases {
            let (ctx, mut app, autosave) = test_app(&format!("scale-{}", (scale * 100.0) as u32));
            app.about_open = false;
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            };
            input
                .viewports
                .entry(egui::ViewportId::ROOT)
                .or_default()
                .native_pixels_per_point = Some(scale);
            let mut output = None;
            let mut root = egui::Id::NULL;
            for _ in 0..3 {
                output = Some(ctx.run_test(input.clone(), |ui| {
                    root = ui.scope_id();
                    app.frame(ui);
                }));
            }
            let output = output.unwrap();
            // Panelränder dürfen ein paar Punkte überstehen: krumme
            // Skalierungen runden, und egui 0.37 zählt beim rechten Inspector
            // den Rand des Scrollbereichs mit. Sichtbar wird davon nichts, der
            // Inhalt wird am Fensterrand abgeschnitten.
            for id in [
                "top_bar",
                "project_bar",
                "midi_bar",
                "scenes_bar",
                "piano_roll",
                "piano_roll_collapsed",
                "step_inspector",
            ] {
                if let Some(state) = egui::containers::panel::PanelState::load(
                    &ctx,
                    root.with_salt(egui::IdSalt::new(id)),
                ) {
                    assert!(
                        state.outer_rect.right() <= size.x + 6.0
                            && state.outer_rect.bottom() <= size.y + 1.5,
                        "{name}: {id} ragt heraus: {:?}",
                        state.outer_rect
                    );
                }
            }
            let matrix = app.matrix_rect;
            assert!(
                matrix.height() >= matrix_height,
                "{name}: Matrix nur {} hoch",
                matrix.height()
            );
            for shape in &output.shapes {
                if let egui::epaint::Shape::Text(text) = &shape.shape
                    && !text.galley.text().is_empty()
                {
                    let rect = text.visual_bounding_rect();
                    // Sichtbar ist nur, was im Clip-Bereich liegt; der darf
                    // nicht über den Fensterrand hinausreichen.
                    let visible = rect.intersect(shape.clip_rect);
                    assert!(
                        !visible.is_positive() || visible.right() <= size.x + 1.0,
                        "{name}: Text ragt aus dem Fenster: {:?} {rect:?}",
                        text.galley.text()
                    );
                    // Ganz rechts in jeder Matrixzeile stehen M und S: Passen
                    // sie, passen auch alle 16 Steps davor.
                    if matches!(text.galley.text(), "M" | "S")
                        && rect.center().x < matrix.right() + 60.0
                    {
                        assert!(
                            rect.right() <= matrix.right() + 1.0,
                            "{name}: Matrixzeile zu breit, {:?} bei {rect:?}, Matrix {matrix:?}",
                            text.galley.text()
                        );
                    }
                }
            }
            drop(app);
            let _ = std::fs::remove_file(autosave);
        }
    }

    fn test_app(name: &str) -> (eframe::egui::Context, super::KlausApp, std::path::PathBuf) {
        let ctx = eframe::egui::Context::default();
        let cc = eframe::CreationContext::_new_kittest(ctx.clone());
        let mut app = super::KlausApp::new(&cc);
        let autosave =
            std::env::temp_dir().join(format!("klaus-{name}-test-{}.json", std::process::id()));
        app.autosave_path = autosave.clone();
        // Einstellungen des Rechners weder lesen noch überschreiben.
        app.settings = crate::library::AppSettings::default();
        app.settings_path = autosave.with_extension("settings.json");
        ctx.set_zoom_factor(1.0);
        app.project = crate::model::Project::demo();
        (ctx, app, autosave)
    }

    #[test]
    fn project_browser_opens_cards_and_guards_unsaved_changes() {
        let (ctx, mut app, autosave) = test_app("browser");
        let dir = std::env::temp_dir().join(format!("klaus-browser-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        app.settings_path = dir.join("settings.klaus58.json");
        app.settings = crate::library::AppSettings {
            projects_dir: Some(dir.clone()),
            ..Default::default()
        };
        let mut song = crate::model::Project::demo();
        song.title = "Orbit".to_owned();
        let path = dir.join("Orbit.klaus58");
        crate::persistence::save_project_atomic(&song, &path).unwrap();

        // Unverändertes Projekt: Browser zeigt die Karte, Antippen öffnet.
        app.file_saved_json = app.project.to_json().unwrap();
        app.open_project_browser();
        assert_eq!(app.folder_cards.len(), 1);
        let input = eframe::egui::RawInput {
            screen_rect: Some(eframe::egui::Rect::from_min_size(
                eframe::egui::Pos2::ZERO,
                eframe::egui::vec2(1024.0, 768.0),
            )),
            ..Default::default()
        };
        let mut texts = Vec::new();
        for _ in 0..2 {
            let output = ctx.run_test(input.clone(), |ui| app.project_browser_window(ui.ctx()));
            texts = output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    eframe::egui::epaint::Shape::Text(text) => Some(text.galley.text().to_owned()),
                    _ => None,
                })
                .collect();
        }
        assert!(
            texts.iter().any(|text| text == "NEUES PROJEKT"),
            "{texts:?}"
        );
        assert!(texts.iter().any(|text| text == "Orbit"), "{texts:?}");
        app.request_open(super::ProjectRequest::File(path.clone()));
        assert_eq!(app.project.title, "Orbit");
        assert_eq!(app.project_path.as_ref(), Some(&path));
        assert!(!app.project_browser_open);
        assert_eq!(app.settings.recent, vec![path.clone()]);
        assert_eq!(
            crate::library::load_settings(&app.settings_path).recent,
            vec![path.clone()],
            "Zuletzt-Liste ist gespeichert"
        );

        // Geänderte Noten: Erst nachfragen, dann auf Wunsch verwerfen.
        app.project.lanes[0].steps[3] = crate::model::Step::active_with_pitch(61);
        app.request_open(super::ProjectRequest::New);
        assert_eq!(app.pending_request, Some(super::ProjectRequest::New));
        assert_eq!(app.project.title, "Orbit", "noch nichts ersetzt");
        app.pending_request = None;
        app.project = crate::model::Project::demo();
        app.file_saved_json = app.project.to_json().unwrap();
        app.request_open(super::ProjectRequest::New);
        assert_eq!(app.project.title, "Neues Projekt");
        assert_eq!(app.project_path, None);

        drop(app);
        let _ = std::fs::remove_file(autosave);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Spielt Eingaben über mehrere Bilder ab; jede Liste ist ein Bild.
    fn play(
        ctx: &eframe::egui::Context,
        app: &mut super::KlausApp,
        frames: Vec<(f64, Vec<eframe::egui::Event>)>,
        draw: fn(&mut super::KlausApp, &mut eframe::egui::Ui),
    ) -> Vec<eframe::egui::epaint::ClippedShape> {
        let mut shapes = Vec::new();
        for (time, events) in frames {
            let input = eframe::egui::RawInput {
                screen_rect: Some(eframe::egui::Rect::from_min_size(
                    eframe::egui::Pos2::ZERO,
                    eframe::egui::vec2(1440.0, 900.0),
                )),
                time: Some(time),
                events,
                ..Default::default()
            };
            shapes = ctx.run_test(input, |ui| draw(app, ui)).shapes;
        }
        shapes
    }

    fn press(pos: eframe::egui::Pos2, pressed: bool) -> Vec<eframe::egui::Event> {
        vec![
            eframe::egui::Event::PointerMoved(pos),
            eframe::egui::Event::PointerButton {
                pos,
                button: eframe::egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            },
        ]
    }

    fn touch(pos: eframe::egui::Pos2, phase: eframe::egui::TouchPhase) -> eframe::egui::Event {
        eframe::egui::Event::Touch {
            device_id: eframe::egui::TouchDeviceId(1),
            id: eframe::egui::TouchId(1),
            phase,
            pos,
            force: None,
        }
    }

    /// Mittelpunkte aller gefüllten Rechtecke einer Farbe, von oben nach unten
    /// und links nach rechts.
    fn rects_filled(
        shapes: &[eframe::egui::epaint::ClippedShape],
        fill: eframe::egui::Color32,
    ) -> Vec<eframe::egui::Rect> {
        let mut rects: Vec<eframe::egui::Rect> = shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                eframe::egui::epaint::Shape::Rect(rect) if rect.fill == fill => Some(rect.rect),
                _ => None,
            })
            .collect();
        rects.sort_by(|a, b| {
            (a.top().round() as i32, a.left().round() as i32)
                .cmp(&(b.top().round() as i32, b.left().round() as i32))
        });
        rects
    }

    #[test]
    fn swiping_across_a_row_paints_steps_and_a_tap_toggles_one() {
        let (ctx, mut app, autosave) = test_app("paint");
        for lane in &mut app.project.lanes {
            lane.steps = vec![crate::model::Step::rest(); 16];
        }
        let draw = |app: &mut super::KlausApp, ui: &mut eframe::egui::Ui| {
            app.matrix(ui);
        };
        let rest = eframe::egui::Color32::from_rgb(18, 24, 27);
        let shapes = play(&ctx, &mut app, vec![(0.0, vec![])], draw);
        let steps = rects_filled(&shapes, rest);
        assert!(steps.len() >= 32, "Steps gefunden: {}", steps.len());
        let row: Vec<_> = steps[..16].iter().map(|rect| rect.center()).collect();

        // Drücken auf Step 1, über Steps 2 bis 4 wischen, loslassen.
        let mut frames = vec![(0.1, press(row[0], true))];
        for (index, pos) in row[1..4].iter().enumerate() {
            frames.push((
                0.15 + index as f64 * 0.05,
                vec![eframe::egui::Event::PointerMoved(*pos)],
            ));
        }
        frames.push((0.4, press(row[3], false)));
        frames.push((0.5, vec![]));
        play(&ctx, &mut app, frames, draw);
        let active: Vec<bool> = app.project.lanes[0]
            .steps
            .iter()
            .map(|step| step.state == crate::model::StepState::Active)
            .collect();
        assert_eq!(&active[..5], &[true, true, true, true, false], "{active:?}");
        assert!(
            app.project.lanes[1]
                .steps
                .iter()
                .all(|step| step.notes.is_empty())
        );

        // Ein einfacher Tipp schaltet nur einen Step um.
        play(
            &ctx,
            &mut app,
            vec![
                (1.0, press(row[8], true)),
                (1.05, press(row[8], false)),
                (1.1, vec![]),
            ],
            draw,
        );
        assert_eq!(
            app.project.lanes[0].steps[8].state,
            crate::model::StepState::Active
        );
        assert_eq!(
            app.project.lanes[0].steps[9].state,
            crate::model::StepState::Rest
        );

        // Zurückwischen über aktive Steps schaltet sie wieder aus.
        let mut frames = vec![(2.0, press(row[2], true))];
        frames.push((2.05, vec![eframe::egui::Event::PointerMoved(row[1])]));
        frames.push((2.1, vec![eframe::egui::Event::PointerMoved(row[0])]));
        frames.push((2.2, press(row[0], false)));
        frames.push((2.3, vec![]));
        play(&ctx, &mut app, frames, draw);
        let active: Vec<bool> = app.project.lanes[0].steps[..4]
            .iter()
            .map(|step| step.state == crate::model::StepState::Active)
            .collect();
        assert_eq!(active, vec![false, false, false, true]);
        drop(app);
        let _ = std::fs::remove_file(autosave);
    }

    #[test]
    fn long_press_on_a_step_works_like_a_right_click() {
        let (ctx, mut app, autosave) = test_app("long-press");
        app.project.lanes[0].steps = vec![crate::model::Step::rest(); 16];
        let draw = |app: &mut super::KlausApp, ui: &mut eframe::egui::Ui| {
            app.matrix(ui);
        };
        let rest = eframe::egui::Color32::from_rgb(18, 24, 27);
        let shapes = play(&ctx, &mut app, vec![(0.0, vec![])], draw);
        let target = rects_filled(&shapes, rest)[5].center();
        let mut down = press(target, true);
        down.insert(0, touch(target, eframe::egui::TouchPhase::Start));
        let mut up = press(target, false);
        up.insert(0, touch(target, eframe::egui::TouchPhase::End));
        play(
            &ctx,
            &mut app,
            vec![
                (1.0, down),
                (1.5, vec![]),
                (2.2, vec![]),
                (2.3, up),
                (2.4, vec![]),
            ],
            draw,
        );
        assert_eq!(
            app.project.lanes[0].steps[5].state,
            crate::model::StepState::Skip,
            "langes Drücken setzt Skip, ohne danach noch als Tipp zu zählen"
        );
        drop(app);
        let _ = std::fs::remove_file(autosave);
    }

    #[test]
    fn take_timeline_zooms_by_pinch_and_fits_on_double_tap() {
        let (ctx, mut app, autosave) = test_app("take-gestures");
        app.performance_window_open = true;
        app.performance_zoom = Some(60.0);
        let draw = |app: &mut super::KlausApp, ui: &mut eframe::egui::Ui| {
            app.performance_window(ui.ctx());
        };
        let lane = eframe::egui::Color32::from_rgb(13, 21, 25);
        // Fenster blenden kurz ein; danach stimmen die Farben.
        let shapes = play(
            &ctx,
            &mut app,
            vec![(0.0, vec![]), (0.3, vec![]), (0.6, vec![])],
            draw,
        );
        let timeline = rects_filled(&shapes, lane)[0];
        // Ein freier Punkt der Spur, abseits der Ereignismarker.
        let spot = eframe::egui::pos2(timeline.left() + 8.0, timeline.bottom() - 6.0);
        play(
            &ctx,
            &mut app,
            vec![(
                0.7,
                vec![
                    eframe::egui::Event::PointerMoved(spot),
                    eframe::egui::Event::Zoom(2.0),
                ],
            )],
            draw,
        );
        let zoomed = app.performance_zoom.expect("Zoom gesetzt");
        assert!(zoomed > 100.0, "gespreizt: {zoomed}");
        play(
            &ctx,
            &mut app,
            vec![
                (1.0, press(spot, true)),
                (1.05, press(spot, false)),
                (1.15, press(spot, true)),
                (1.2, press(spot, false)),
                (1.3, vec![]),
            ],
            draw,
        );
        assert_eq!(app.performance_zoom, None, "Doppeltipp passt ein");
        drop(app);
        let _ = std::fs::remove_file(autosave);
    }

    #[test]
    fn composer_fits_on_double_tap_and_piano_rows_grow_by_pinch() {
        let (ctx, mut app, autosave) = test_app("composer-gestures");
        let scene_id = app.project.scenes[0].id;
        let clip = app
            .project
            .add_song_clip(crate::model::SongClipSource::Scene { scene_id });
        // Lang genug, dass „einpassen“ kleiner als der Startzoom ist.
        app.project.song_clips[clip].bars = 64;
        app.composer_open = true;
        app.composer_zoom = 90.0;
        let draw = |app: &mut super::KlausApp, ui: &mut eframe::egui::Ui| {
            app.composer_window(ui.ctx());
        };
        let background = eframe::egui::Color32::from_rgb(11, 17, 21);
        // Fenster blenden kurz ein; danach stimmen die Farben.
        let shapes = play(
            &ctx,
            &mut app,
            vec![(0.0, vec![]), (0.3, vec![]), (0.6, vec![])],
            draw,
        );
        let timeline = rects_filled(&shapes, background)[0];
        let ruler = eframe::egui::pos2(timeline.left() + 30.0, timeline.top() + 6.0);
        play(
            &ctx,
            &mut app,
            vec![
                (1.0, press(ruler, true)),
                (1.05, press(ruler, false)),
                (1.15, press(ruler, true)),
                (1.2, press(ruler, false)),
                (1.3, vec![]),
            ],
            draw,
        );
        assert!(
            app.composer_zoom < 90.0,
            "eingepasst: {}",
            app.composer_zoom
        );
        let fitted = app.composer_zoom;
        play(
            &ctx,
            &mut app,
            vec![(
                2.0,
                vec![
                    eframe::egui::Event::PointerMoved(ruler),
                    eframe::egui::Event::Zoom(1.5),
                ],
            )],
            draw,
        );
        assert!(
            app.composer_zoom > fitted,
            "gespreizt: {}",
            app.composer_zoom
        );

        app.composer_open = false;
        let draw = |app: &mut super::KlausApp, ui: &mut eframe::egui::Ui| {
            app.piano_roll(ui);
        };
        play(
            &ctx,
            &mut app,
            vec![
                (3.0, vec![]),
                (
                    3.1,
                    vec![
                        eframe::egui::Event::PointerMoved(eframe::egui::pos2(700.0, 860.0)),
                        eframe::egui::Event::Zoom(1.5),
                    ],
                ),
            ],
            draw,
        );
        assert!(
            (app.piano_row_zoom - 1.5).abs() < 0.01,
            "Zeilenzoom {}",
            app.piano_row_zoom
        );
        drop(app);
        let _ = std::fs::remove_file(autosave);
    }

    #[test]
    fn ui_size_is_clamped_and_remembered() {
        let (ctx, mut app, autosave) = test_app("ui-zoom");
        let input = eframe::egui::RawInput {
            screen_rect: Some(eframe::egui::Rect::from_min_size(
                eframe::egui::Pos2::ZERO,
                eframe::egui::vec2(1440.0, 900.0),
            )),
            ..Default::default()
        };
        // Wie Strg + im laufenden Programm.
        ctx.set_zoom_factor(1.2);
        let _ = ctx.run_test(input.clone(), |ui| app.sync_ui_zoom(ui.ctx()));
        assert!((app.settings.ui_zoom - 1.2).abs() < 0.001);
        let stored = crate::library::load_settings(&app.settings_path);
        assert!(
            (stored.ui_zoom - 1.2).abs() < 0.001,
            "gespeichert: {stored:?}"
        );
        // Zu groß wird auf 150 % begrenzt.
        ctx.set_zoom_factor(3.0);
        let _ = ctx.run_test(input.clone(), |ui| app.sync_ui_zoom(ui.ctx()));
        let _ = ctx.run_test(input, |_| {});
        assert!((ctx.zoom_factor() - crate::library::UI_ZOOM_MAX).abs() < 0.001);
        assert!((app.settings.ui_zoom - crate::library::UI_ZOOM_MAX).abs() < 0.001);
        let settings_path = app.settings_path.clone();
        drop(app);
        let _ = std::fs::remove_file(autosave);
        let _ = std::fs::remove_file(settings_path);
    }

    #[test]
    fn project_file_names_are_safe() {
        assert_eq!(
            super::project_io::project_file_name("Night Drive"),
            "Night Drive.klaus58"
        );
        assert_eq!(
            super::project_io::project_file_name("A/B: Rock & Roll?"),
            "AB Rock Roll.klaus58"
        );
        assert_eq!(
            super::project_io::project_file_name("  "),
            "Projekt.klaus58"
        );
    }

    #[test]
    fn scene_generator_window_previews_and_creates_a_scene() {
        let (ctx, mut app, autosave) = test_app("scene-generator");
        app.scene_generator_open = true;
        let input = eframe::egui::RawInput {
            screen_rect: Some(eframe::egui::Rect::from_min_size(
                eframe::egui::Pos2::ZERO,
                eframe::egui::vec2(1024.0, 900.0),
            )),
            ..Default::default()
        };
        let mut texts = Vec::new();
        for _ in 0..2 {
            let output = ctx.run_test(input.clone(), |ui| app.scene_generator_window(ui.ctx()));
            texts = output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    eframe::egui::epaint::Shape::Text(text) => Some(text.galley.text().to_owned()),
                    _ => None,
                })
                .collect();
        }
        assert!(
            texts.iter().any(|text| text == "ALS NEUE SZENE ÜBERNEHMEN"),
            "{texts:?}"
        );
        assert!(texts.iter().any(|text| text == "BASS-PULS"), "{texts:?}");
        assert_eq!(app.scene_generator_keep.len(), app.project.lanes.len());

        let scenes = app.project.scenes.len();
        let lanes = crate::scene_generator::generate_scene(&app.project, &app.scene_generator_keep);
        crate::scene_generator::create_scene(&mut app.project, &lanes, "test").unwrap();
        assert_eq!(app.project.scenes.len(), scenes + 1);
        drop(app);
        let _ = std::fs::remove_file(autosave);
    }

    #[test]
    fn midi_import_dialog_shows_assignments_and_closes_on_cancel() {
        let (ctx, mut app, autosave) = test_app("midi-import");
        let song = crate::midi_import::ImportedSong {
            format: 1,
            ppq: 96,
            bpm: Some(128.0),
            parts: vec![crate::midi_import::ImportedPart {
                name: "BASSLINE".to_owned(),
                channel: 2,
                notes: vec![crate::midi_import::ImportedNote {
                    tick: 0,
                    length: 24,
                    pitch: 40,
                    velocity: 100,
                }],
            }],
        };
        app.midi_import = Some(super::import_window::MidiImportDialog::new(
            "groove.mid".to_owned(),
            song,
            &app.project,
        ));
        let input = eframe::egui::RawInput {
            screen_rect: Some(eframe::egui::Rect::from_min_size(
                eframe::egui::Pos2::ZERO,
                eframe::egui::vec2(1280.0, 900.0),
            )),
            ..Default::default()
        };
        let mut texts = Vec::new();
        for _ in 0..2 {
            let output = ctx.run_test(input.clone(), |ui| app.midi_import_window(ui.ctx()));
            texts = output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    eframe::egui::epaint::Shape::Text(text) => Some(text.galley.text().to_owned()),
                    _ => None,
                })
                .collect();
        }
        assert!(
            texts
                .iter()
                .any(|text| text == "ALS NEUE SZENE IMPORTIEREN"),
            "{texts:?}"
        );
        assert!(
            texts.iter().any(|text| text.starts_with("BASSLINE · K2")),
            "{texts:?}"
        );
        assert!(
            texts.iter().any(|text| text.contains("128 BPM")),
            "{texts:?}"
        );
        let dialog = app.midi_import.as_ref().expect("Dialog bleibt offen");
        assert_eq!(dialog.scene_name, "GROOVE");
        drop(app);
        let _ = std::fs::remove_file(autosave);
    }

    #[test]
    fn take_range_copy_and_insert_shift_the_rest_of_the_take() {
        use crate::model::{PerformanceAction, PerformanceEvent};
        let (_ctx, mut app, autosave) = test_app("take-clipboard");
        let skip = |pulse, step| PerformanceEvent {
            pulse,
            action: PerformanceAction::LiveSkip {
                lane: 0,
                step,
                enabled: true,
            },
        };
        app.project.performance_timeline = vec![
            PerformanceEvent {
                pulse: 0,
                action: PerformanceAction::TransportStart,
            },
            skip(24, 1),
            skip(120, 2),
            PerformanceEvent {
                pulse: 192,
                action: PerformanceAction::TransportStop,
            },
        ];
        app.project.sync_active_performance_take();

        // Takt 2 kopieren und vor Takt 1 einfügen.
        app.take_range_start = 1;
        app.take_range_end = 2;
        app.apply_take_edit(super::performance::TakeEdit::Copy);
        app.take_paste_bar = 0;
        app.apply_take_edit(super::performance::TakeEdit::Insert);
        let pulses: Vec<u64> = app
            .project
            .performance_timeline
            .iter()
            .map(|event| event.pulse)
            .collect();
        assert_eq!(pulses, vec![0, 24, 120, 216, 288]);
        let take = &app.project.performance_takes[app.project.active_performance_take];
        assert_eq!(take.events, app.project.performance_timeline);
        drop(app);
        let _ = std::fs::remove_file(autosave);
    }

    #[test]
    fn keyboard_copy_and_paste_duplicate_a_step_range() {
        let (ctx, mut app, autosave) = test_app("step-clipboard");
        app.selected_lane = 0;
        app.project.lanes[0].steps = (0..16)
            .map(|index| crate::model::Step::active_with_pitch(48 + index as u8))
            .collect();

        // Steps 2–4 per Tipp und Umschalt-Tipp auswählen, dann Strg+C.
        app.select_step(1, false);
        app.select_step(3, true);
        assert_eq!(
            app.step_selection(),
            crate::step_edit::StepRange::between(1, 3)
        );
        let press = |events: Vec<eframe::egui::Event>| eframe::egui::RawInput {
            events,
            ..Default::default()
        };
        let _ = ctx.run_test(press(vec![eframe::egui::Event::Copy]), |ui| {
            let ctx = &ui.ctx().clone();
            app.handle_step_shortcuts(ctx);
        });
        assert_eq!(app.step_clipboard.as_ref().map(|c| c.steps.len()), Some(3));

        // An Step 11 einfügen; egui meldet Strg+V als Paste-Event mit Text.
        app.select_step(10, false);
        let _ = ctx.run_test(
            press(vec![eframe::egui::Event::Paste("K.L.A.U.S.".to_owned())]),
            |ui| app.handle_step_shortcuts(ui.ctx()),
        );
        let pitches: Vec<u8> = app.project.lanes[0].steps[10..13]
            .iter()
            .map(|step| step.notes[0].pitch)
            .collect();
        assert_eq!(pitches, vec![49, 50, 51]);
        assert_eq!(
            app.step_selection(),
            crate::step_edit::StepRange::between(10, 12)
        );

        // Entf leert die eingefügte Auswahl wieder.
        let delete = eframe::egui::Event::Key {
            key: eframe::egui::Key::Delete,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: eframe::egui::Modifiers::NONE,
        };
        let _ = ctx.run_test(press(vec![delete]), |ui| {
            app.handle_step_shortcuts(ui.ctx())
        });
        assert!(
            app.project.lanes[0].steps[10..13]
                .iter()
                .all(|step| step.notes.is_empty())
        );

        drop(app);
        let _ = std::fs::remove_file(autosave);
    }

    #[test]
    fn piano_roll_toolbar_stays_visible_on_narrow_windows() {
        let (ctx, mut app, autosave) = test_app("piano-toolbar");
        app.selected_lane = 0;
        let width = 1024.0;
        let input = eframe::egui::RawInput {
            screen_rect: Some(eframe::egui::Rect::from_min_size(
                eframe::egui::Pos2::ZERO,
                eframe::egui::vec2(width, 900.0),
            )),
            ..Default::default()
        };
        for _ in 0..3 {
            let output = ctx.run_test(input.clone(), |ui| {
                app.inspector(ui);
                app.piano_roll(ui);
            });
            for label in ["BEREICH", "KOPIEREN", "EINFÜGEN", "LEEREN", "+12"] {
                let shape = output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        eframe::egui::epaint::Shape::Text(text) if text.galley.text() == label => {
                            Some((text.pos, text.galley.size(), shape.clip_rect))
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("{label} fehlt"));
                let (pos, size, clip) = shape;
                let rect = eframe::egui::Rect::from_min_size(pos, size);
                assert!(
                    rect.right() <= width,
                    "{label} ragt aus dem Fenster: {rect:?}"
                );
                assert!(
                    clip.expand(0.5).contains_rect(rect),
                    "{label} abgeschnitten"
                );
            }
        }
        drop(app);
        let _ = std::fs::remove_file(autosave);
    }

    #[test]
    fn inspector_offers_ab_conditions_without_clipping() {
        let ctx = eframe::egui::Context::default();
        let cc = eframe::CreationContext::_new_kittest(ctx.clone());
        let mut app = super::KlausApp::new(&cc);
        let autosave = std::env::temp_dir().join(format!(
            "klaus-inspector-ab-test-{}.json",
            std::process::id()
        ));
        app.autosave_path = autosave.clone();
        app.project = crate::model::Project::demo();
        app.project.lanes[0].steps[0].condition = Some(crate::model::TrigCondition::new(3, 4));
        app.selected_lane = 0;
        app.selected_step = 0;
        let input = eframe::egui::RawInput {
            screen_rect: Some(eframe::egui::Rect::from_min_size(
                eframe::egui::Pos2::ZERO,
                eframe::egui::vec2(1280.0, 900.0),
            )),
            ..Default::default()
        };
        for _ in 0..3 {
            let output = ctx.run_test(input.clone(), |ui| app.inspector(ui));
            let texts: Vec<String> = output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    eframe::egui::epaint::Shape::Text(text) => Some(text.galley.text().to_owned()),
                    _ => None,
                })
                .collect();
            assert!(texts.iter().any(|text| text.contains("3:4")), "{texts:?}");
            assert!(texts.iter().any(|text| text == "IMMER"));
        }
        assert_eq!(
            app.project.lanes[0].steps[0].condition,
            Some(crate::model::TrigCondition::new(3, 4))
        );
        drop(app);
        let _ = std::fs::remove_file(autosave);
    }

    fn rendered_texts(ctx: &eframe::egui::Context, app: &mut super::KlausApp) -> Vec<String> {
        let input = eframe::egui::RawInput {
            screen_rect: Some(eframe::egui::Rect::from_min_size(
                eframe::egui::Pos2::ZERO,
                eframe::egui::vec2(1280.0, 2400.0),
            )),
            ..Default::default()
        };
        let mut texts = Vec::new();
        for _ in 0..3 {
            let output = ctx.run_test(input.clone(), |ui| app.inspector(ui));
            texts = output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    eframe::egui::epaint::Shape::Text(text) => Some(text.galley.text().to_owned()),
                    _ => None,
                })
                .collect();
        }
        texts
    }

    #[test]
    fn arp_presets_are_saved_shown_and_removed() {
        let (ctx, mut app, autosave) = test_app("arp-presets");
        let presets = std::env::temp_dir().join(format!(
            "klaus-arp-presets-test-{}.json",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&presets);
        app.preset_path = presets.clone();
        app.preset_library = crate::presets::PresetLibrary::default();
        app.selected_lane = 0;
        app.project.chains[0].arpeggiator.enabled = true;

        // Werks-Preset laden: Der Inspector zeigt seinen Namen.
        crate::presets::factory_arp_presets()[0].apply_to(&mut app.project.chains[0].arpeggiator);
        assert!(
            rendered_texts(&ctx, &mut app)
                .iter()
                .any(|t| t == "KOSMISCHE ACHTEL")
        );

        // Eigene Variante sichern: Datei entsteht, Inspector zeigt das neue Preset.
        app.project.chains[0].arpeggiator.ratchets = 4;
        let preset = crate::presets::ArpPreset::from_settings(
            "nachtzug",
            &app.project.chains[0].arpeggiator,
        );
        app.store_arp_preset(preset);
        assert_eq!(app.preset_status, "NACHTZUG GESICHERT");
        let stored = crate::presets::load_presets(&presets).expect("Datei");
        assert_eq!(stored.arp.len(), 1);
        let texts = rendered_texts(&ctx, &mut app);
        assert!(texts.iter().any(|t| t == "NACHTZUG"), "{texts:?}");
        assert!(texts.iter().any(|t| t == "NACHTZUG LÖSCHEN"));

        app.remove_arp_preset("NACHTZUG");
        assert!(
            crate::presets::load_presets(&presets)
                .expect("Datei")
                .arp
                .is_empty()
        );
        assert!(
            rendered_texts(&ctx, &mut app)
                .iter()
                .any(|t| t == "EIGENE EINSTELLUNG")
        );

        drop(app);
        let _ = std::fs::remove_file(autosave);
        let _ = std::fs::remove_file(presets);
    }

    #[test]
    fn tr8_profile_shapes_the_drum_piano_roll() {
        let (ctx, mut app, autosave) = test_app("drum-profile");
        let drum_lane = app
            .project
            .lanes
            .iter()
            .position(|lane| lane.kind == crate::model::LaneKind::Drums)
            .expect("Drumreihe");
        app.selected_lane = drum_lane;
        let chain = app.selected_chain_index().expect("Kette");

        // Ohne Profil: die bisherige Standardbelegung 36–43.
        app.project.lanes[drum_lane].steps = vec![crate::model::Step::rest(); 16];
        let standard: Vec<u8> = app.drum_rows().iter().map(|(pitch, _)| *pitch).collect();
        assert_eq!(standard, (36..=43).collect::<Vec<u8>>());

        // TR-8: Open Hi-Hat und Becken werden erreichbar, fremde Noten bleiben sichtbar.
        app.project.chains[chain].device_profile = Some(DeviceProfile::roland_tr8());
        app.project.lanes[drum_lane].steps[0] = crate::model::Step::active_with_pitch(60);
        let rows = app.drum_rows();
        assert!(rows.contains(&(46, "OH · OPEN HH".to_owned())));
        assert!(rows.contains(&(51, "RC · RIDE".to_owned())));
        assert!(rows.contains(&(60, "MIDI 60".to_owned())));

        let input = eframe::egui::RawInput {
            screen_rect: Some(eframe::egui::Rect::from_min_size(
                eframe::egui::Pos2::ZERO,
                eframe::egui::vec2(1280.0, 1400.0),
            )),
            ..Default::default()
        };
        let mut texts = Vec::new();
        let mut row_tops = Vec::new();
        for _ in 0..3 {
            let output = ctx.run_test(input.clone(), |ui| {
                app.inspector(ui);
                app.piano_roll(ui);
            });
            texts.clear();
            row_tops.clear();
            for shape in &output.shapes {
                if let eframe::egui::epaint::Shape::Text(text) = &shape.shape {
                    let content = text.galley.text().to_owned();
                    if content == "RC · RIDE" || content == "HT · HIGH TOM" {
                        row_tops.push(text.pos.y);
                    }
                    texts.push(content);
                }
            }
        }
        // Benachbarte Notenzeilen: 44 px Touch-Ziel plus 6 px Abstand.
        assert_eq!(row_tops.len(), 2);
        assert!(
            (row_tops[1] - row_tops[0]).abs() <= 52.0,
            "Zeilenabstand {row_tops:?}"
        );
        // Die obersten Zeilen sind ohne Scrollen sichtbar.
        assert!(texts.iter().any(|t| t == "RC · RIDE"), "{texts:?}");
        assert!(texts.iter().any(|t| t == "CC · CRASH"), "{texts:?}");
        assert!(texts.iter().any(|t| t == "GERÄTEPROFIL"));
        assert!(texts.iter().any(|t| t == "ROLAND TR-8"));

        drop(app);
        let _ = std::fs::remove_file(autosave);
    }

    #[test]
    fn device_profiles_are_saved_to_the_library_and_the_chain() {
        let (_ctx, mut app, autosave) = test_app("device-library");
        let presets = std::env::temp_dir().join(format!(
            "klaus-device-presets-test-{}.json",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&presets);
        app.preset_path = presets.clone();
        app.preset_library = crate::presets::PresetLibrary::default();

        // Werks-Namen sind geschützt.
        app.store_device_profile(6, &DeviceProfile::roland_tr8());
        assert_eq!(app.device_status, "ROLAND TR-8 IST EIN WERKS-PROFIL");
        assert!(!presets.exists());

        let mut own = DeviceProfile::roland_tr8();
        own.name = "meine tr-8".to_owned();
        own.drum_notes.push(DrumNote::new(56, "cowbell"));
        app.store_device_profile(6, &own);
        assert_eq!(app.device_status, "MEINE TR-8 GESICHERT");
        let stored = crate::presets::load_presets(&presets).expect("Datei");
        assert_eq!(stored.devices.len(), 1);
        let chain_profile = app.project.chains[6]
            .device_profile
            .clone()
            .expect("Profil");
        assert_eq!(chain_profile.label_for(56), Some("COWBELL"));

        // Aus der Bibliothek löschen lässt die Kopie in der Kette stehen.
        app.remove_device_profile("MEINE TR-8");
        assert!(
            crate::presets::load_presets(&presets)
                .expect("Datei")
                .devices
                .is_empty()
        );
        assert!(app.project.chains[6].device_profile.is_some());

        drop(app);
        let _ = std::fs::remove_file(autosave);
        let _ = std::fs::remove_file(presets);
    }

    #[test]
    fn composer_timeline_zooms_shows_markers_and_reacts_to_clicks() {
        use eframe::egui::{Event, PointerButton, Pos2, RawInput, Rect, epaint::Shape, vec2};
        let (ctx, mut app, autosave) = test_app("composer-timeline");
        let scene_id = app.project.scenes[0].id;
        app.project.song_clips.clear();
        for (name, bars) in [("INTRO", 4), ("HAUPTTEIL", 8)] {
            let clip = app
                .project
                .add_song_clip(crate::model::SongClipSource::Scene { scene_id });
            app.project.song_clips[clip].name = name.to_owned();
            app.project.song_clips[clip].bars = bars;
            app.project.song_clips[clip].repeats = 1;
        }
        app.project.add_song_marker(4, "Drop");
        app.composer_open = true;
        app.selected_song_clip = None;

        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 900.0));
        let frame = |ctx: &eframe::egui::Context, app: &mut super::KlausApp, events| {
            let output = ctx.run_test(
                RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |ui| app.composer_window(ui.ctx()),
            );
            output
                .shapes
                .into_iter()
                .filter_map(|shape| match shape.shape {
                    Shape::Text(text) => Some((text.galley.text().to_owned(), text.pos)),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let find = |texts: &[(String, Pos2)], needle: &str| {
            texts
                .iter()
                .find(|(text, _)| text.contains(needle))
                .map(|(_, pos)| *pos)
                .unwrap_or_else(|| panic!("{needle} fehlt: {texts:?}"))
        };

        let mut texts = Vec::new();
        for _ in 0..3 {
            texts = frame(&ctx, &mut app, Vec::new());
        }
        // Der Marker auf Takt 5 sitzt genau am Beginn des zweiten Clips
        // (Marker-Text 6 px, Clip-Text 1 + 8 px hinter der Taktlinie).
        let drop_x = find(&texts, "DROP").x;
        let main_x = find(&texts, "HAUPTTEIL").x;
        assert!((drop_x - (main_x - 3.0)).abs() < 0.5, "{drop_x} / {main_x}");
        let gap_default = find(&texts, "HAUPTTEIL").x - find(&texts, "INTRO").x;
        assert!((gap_default - 4.0 * super::composer::DEFAULT_ZOOM).abs() < 0.5);

        // Doppelter Zoom: der zweite Clip rückt doppelt so weit nach rechts.
        app.composer_zoom = 2.0 * super::composer::DEFAULT_ZOOM;
        for _ in 0..2 {
            texts = frame(&ctx, &mut app, Vec::new());
        }
        let gap_zoomed = find(&texts, "HAUPTTEIL").x - find(&texts, "INTRO").x;
        assert!(
            (gap_zoomed - 2.0 * gap_default).abs() < 0.5,
            "{gap_default} → {gap_zoomed}"
        );

        // Klick mitten in den zweiten Clip: Clip gewählt, Cursor auf dessen Takt.
        let target = find(&texts, "HAUPTTEIL") + vec2(4.0 * app.composer_zoom, 20.0);
        let click = |pressed| Event::PointerButton {
            pos: target,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        frame(&ctx, &mut app, vec![Event::PointerMoved(target)]);
        frame(&ctx, &mut app, vec![click(true)]);
        frame(&ctx, &mut app, vec![click(false)]);
        assert_eq!(app.selected_song_clip, Some(1));
        assert_eq!(app.composer_cursor_bar, 8);

        drop(app);
        let _ = std::fs::remove_file(autosave);
    }

    #[test]
    fn automation_points_are_added_by_tapping_and_moved_by_dragging() {
        use eframe::egui::{Event, PointerButton, Pos2, RawInput, Rect, epaint::Shape, vec2};
        let (ctx, mut app, autosave) = test_app("automation-ui");
        let scene_id = app.project.scenes[0].id;
        app.project.song_clips.clear();
        let clip = app
            .project
            .add_song_clip(crate::model::SongClipSource::Scene { scene_id });
        app.project.song_clips[clip].bars = 8;
        app.selected_lane = 0;
        app.apply_automation_hit(super::composer::TimelineHit::default(), true, false, false);
        assert_eq!(app.project.automation_lanes.len(), 1);
        assert_eq!(app.project.automation_lanes[0].controller, 74);
        app.composer_open = true;

        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 1000.0));
        let frame = |app: &mut super::KlausApp, events: Vec<Event>| {
            let mut label = None;
            let output = ctx.run_test(
                RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |ui| app.composer_window(ui.ctx()),
            );
            for shape in output.shapes {
                if let Shape::Text(text) = shape.shape
                    && text.galley.text().starts_with("CC 74 · CUTOFF")
                {
                    label = Some(text.pos);
                }
            }
            label
        };
        let mut label = None;
        for _ in 0..3 {
            label = frame(&mut app, Vec::new());
        }
        // Spurrechteck aus der Lage seiner Beschriftung (8 px / 4 px Innenabstand).
        let label = label.expect("Spurbeschriftung");
        let zoom = app.composer_zoom;
        let left = label.x - 8.0;
        let bottom = label.y - 4.0 + 64.0;
        let at = |bar: f32, value: f32| {
            Pos2::new(left + 8.0 + bar * zoom, bottom - 4.0 - value / 127.0 * 56.0)
        };
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };

        // Tipp bei Takt 3 auf halber Höhe: neuer Punkt, auf Sechzehntel gerastet.
        let tap = at(2.0, 64.0);
        frame(&mut app, vec![Event::PointerMoved(tap)]);
        frame(&mut app, vec![button(tap, true)]);
        frame(&mut app, vec![button(tap, false)]);
        let point = app.project.automation_lanes[0].points[0];
        assert_eq!(point.pulse, 192);
        assert!((i16::from(point.value) - 64).abs() <= 1, "{point:?}");
        assert_eq!(app.selected_automation_point, Some(0));

        // Punkt auf Takt 5 ganz nach oben ziehen.
        let target = at(4.0, 127.0);
        frame(&mut app, vec![Event::PointerMoved(tap)]);
        frame(&mut app, vec![button(tap, true)]);
        for step in 1..=4 {
            let t = step as f32 / 4.0;
            frame(
                &mut app,
                vec![Event::PointerMoved(tap + (target - tap) * t)],
            );
        }
        frame(&mut app, vec![button(target, false)]);
        frame(&mut app, Vec::new());
        let points = &app.project.automation_lanes[0].points;
        assert_eq!(points.len(), 1, "{points:?}");
        assert_eq!(points[0].pulse, 4 * 96);
        assert_eq!(points[0].value, 127);
        assert_eq!(app.automation_drag, None);

        drop(app);
        let _ = std::fs::remove_file(autosave);
    }

    #[test]
    fn ruler_labels_never_crowd_each_other() {
        for zoom in [4.0, 6.0, 12.0, 24.0, 48.0, 96.0] {
            let step = super::composer::ruler_step(zoom);
            assert!(step as f32 * zoom >= 36.0, "Zoom {zoom}: Schritt {step}");
        }
        assert_eq!(super::composer::ruler_step(96.0), 1);
    }

    #[test]
    fn sequencer_handoff_keeps_project_and_transport_intact() {
        let ctx = eframe::egui::Context::default();
        let cc = eframe::CreationContext::_new_kittest(ctx);
        let mut app = super::KlausApp::new(&cc);
        let autosave = std::env::temp_dir().join(format!(
            "klaus-sequencer-handoff-test-{}.json",
            std::process::id()
        ));
        app.autosave_path = autosave.clone();
        app.project = crate::model::Project::demo();
        app.project.bpm = 97.0;
        app.transport.scene_status = "HANDOFF".to_owned();

        let core = app.ensure_sequencer();
        assert_eq!(super::lock(&core).project.bpm, 97.0);
        assert_eq!(super::lock(&core).transport.scene_status, "HANDOFF");
        assert!(app.sequencer_thread.is_some());

        app.shutdown_sequencer();
        assert_eq!(app.project.bpm, 97.0);
        assert_eq!(app.transport.scene_status, "HANDOFF");
        assert!(app.sequencer_thread.is_none());

        drop(app);
        let _ = std::fs::remove_file(autosave);
    }

    #[test]
    fn scene_quantization_only_fires_when_boundary_is_crossed() {
        assert!(!quantization_boundary_crossed(23, 23, 24));
        assert!(quantization_boundary_crossed(23, 24, 24));
        assert!(!quantization_boundary_crossed(24, 47, 24));
        assert!(quantization_boundary_crossed(95, 97, 96));
    }

    #[test]
    fn performance_positions_use_24_ppqn_and_four_four_bars() {
        assert_eq!(performance_position_label(0), "TAKT 01 · 1.00");
        assert_eq!(performance_position_label(24), "TAKT 01 · 2.00");
        assert_eq!(performance_position_label(95), "TAKT 01 · 4.23");
        assert_eq!(performance_position_label(96), "TAKT 02 · 1.00");
    }
}
