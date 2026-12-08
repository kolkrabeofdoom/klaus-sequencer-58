//! Die Brücke zwischen Plug-in-Fenster und Audio-Thread.
//!
//! In der Standalone-App leiht die Oberfläche dem Sequencer-Thread pro Bild
//! das Projekt; der Thread wartet so lange, dank Vorausplanung ohne
//! hörbare Folgen. Im Plug-in darf der Audio-Thread nie warten. Deshalb hat
//! die Oberfläche hier ihre eigene Kopie: Ändert sie etwas, schickt sie eine
//! fertige Kopie hinüber; der Audio-Thread holt sie mit `try_lock` ab und
//! gibt das alte Projekt über eine Warteschlange zum Aufräumen zurück. Zurück
//! kommen nur Lauflichter und der Wiedergabestatus.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use crossbeam_queue::ArrayQueue;
use klaus_core::engine::PreviewEngine;
use klaus_core::midi_message::MidiInputMessage;
use klaus_core::model::{LANE_COUNT, Project};
use klaus_core::persistence::project_from_json;
use klaus_ui::host::{ClockReport, Engine, Host, HostEvent, Port};

use nice_plug::context::gui::GuiContext;

use crate::KlausParams;
use crate::store::ProjectStore;

/// Was der Audio-Thread nach jedem Block für die Anzeige meldet.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Feedback {
    pub playing: bool,
    pub lane_positions: [usize; LANE_COUNT],
    pub lane_active: [bool; LANE_COUNT],
    /// Gerade aktive und vorgemerkte Szene im Audio-Thread.
    pub active_scene: Option<usize>,
    pub queued_scene: Option<usize>,
    /// Die DAW steht, Klaus spielt mit eigenem Takt.
    pub free_running: bool,
    /// Tempo, in dem Klaus gerade spielt.
    pub tempo: f32,
}

impl Feedback {
    pub fn from_engine(engine: &PreviewEngine) -> Self {
        Self {
            playing: engine.playing,
            lane_positions: engine.lane_positions,
            lane_active: engine.lane_active,
            active_scene: None,
            queued_scene: None,
            free_running: false,
            tempo: 0.0,
        }
    }
}

/// Kein Szenenwunsch offen.
const NO_SCENE: usize = usize::MAX;

/// Platz für kurze Nachrichten aus der Oberfläche (Vorhören, Programmwechsel).
const LIVE_CAPACITY: usize = 256;
/// Platz für Noten vom Eingang, bis das Fenster sie abholt.
const INPUT_CAPACITY: usize = 256;

pub struct Bridge {
    pub store: ProjectStore,
    edited: Mutex<Option<Project>>,
    retired: ArrayQueue<Project>,
    live: ArrayQueue<([u8; 3], u8)>,
    /// Noten vom Noten-Eingang der DAW für Aufnahme und Akkordeingabe im Fenster.
    input: ArrayQueue<[u8; 3]>,
    scene_request: AtomicUsize,
    /// Kette, die im Fenster gewählt ist; auf ihr spielt der Arpeggiator.
    arp_chain: AtomicUsize,
    panic: AtomicBool,
    release: AtomicBool,
    feedback: Mutex<Feedback>,
}

impl Bridge {
    pub fn new(store: ProjectStore) -> Arc<Self> {
        Arc::new(Self {
            store,
            edited: Mutex::new(None),
            retired: ArrayQueue::new(4),
            live: ArrayQueue::new(LIVE_CAPACITY),
            input: ArrayQueue::new(INPUT_CAPACITY),
            scene_request: AtomicUsize::new(NO_SCENE),
            arp_chain: AtomicUsize::new(NO_SCENE),
            panic: AtomicBool::new(false),
            release: AtomicBool::new(false),
            feedback: Mutex::new(Feedback::default()),
        })
    }

    // --- Audio-Thread: nie warten, nie Speicher anfordern ---

    /// Ein in der Oberfläche bearbeitetes Projekt, falls eins wartet.
    pub fn take_edited(&self) -> Option<Project> {
        self.edited.try_lock().ok()?.take()
    }

    /// Altes Projekt zum Aufräumen abgeben. Ist die Warteschlange voll (das
    /// Fenster ist zu), wird es notfalls hier freigegeben.
    pub fn retire(&self, project: Project) {
        let _ = self.retired.push(project);
    }

    pub fn take_live(&self) -> Option<([u8; 3], u8)> {
        self.live.pop()
    }

    /// Kette für den Arpeggiator: die im Fenster gewählte, bei geschlossenem
    /// oder nie geöffnetem Fenster die erste mit eingeschaltetem Arpeggiator.
    pub fn arp_chain(&self, project: &Project) -> Option<usize> {
        match self.arp_chain.load(Ordering::Acquire) {
            NO_SCENE => project
                .chains
                .iter()
                .position(|chain| chain.arpeggiator.enabled),
            index => Some(index),
        }
    }

    pub fn take_scene_request(&self) -> Option<usize> {
        match self.scene_request.swap(NO_SCENE, Ordering::AcqRel) {
            NO_SCENE => None,
            index => Some(index),
        }
    }

    /// Eine Note vom Eingang fürs Fenster; ist die Warteschlange voll (das
    /// Fenster ist zu), fällt sie weg.
    pub fn push_input(&self, data: [u8; 3]) {
        let _ = self.input.push(data);
    }

    pub fn take_panic(&self) -> bool {
        self.panic.swap(false, Ordering::AcqRel)
    }

    pub fn take_release(&self) -> bool {
        self.release.swap(false, Ordering::AcqRel)
    }

    pub fn publish(&self, feedback: Feedback) {
        if let Ok(mut slot) = self.feedback.try_lock() {
            *slot = feedback;
        }
    }

    // --- Fensterthread ---

    fn feedback(&self) -> Feedback {
        *self.feedback.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn send_edited(&self, project: Project) {
        *self.edited.lock().unwrap_or_else(PoisonError::into_inner) = Some(project);
    }
}

/// Zugriff des Fensters auf den DAW-Regler „Frei laufen“: Er gehört der
/// DAW, also stellt das Fenster ihn über deren Parameter-Weg.
pub struct FreeRunControl {
    pub gui: GuiContext,
    pub params: Arc<KlausParams>,
}

/// Der Host der Oberfläche im Plug-in: keine eigenen Ports, kein eigener
/// Takt, das Projekt kommt aus dem DAW-Projekt.
pub struct PluginHost {
    bridge: Arc<Bridge>,
    free_run: Option<FreeRunControl>,
    /// Zuletzt gemeldete Statuszeile; nur Änderungen gehen an die Oberfläche.
    status: String,
    /// Was zuletzt an den Audio-Thread ging; daran erkennt der Host Änderungen.
    last_sent: Project,
    /// Stand des DAW-Zustands, den die Oberfläche zuletzt übernommen hat.
    seen_generation: u64,
}

impl PluginHost {
    pub fn new(bridge: Arc<Bridge>) -> Self {
        Self::with_free_run(bridge, None)
    }

    pub fn with_free_run(bridge: Arc<Bridge>, free_run: Option<FreeRunControl>) -> Self {
        // Was bei geschlossenem Fenster gespielt wurde, gehört nicht in die Aufnahme.
        while bridge.input.pop().is_some() {}
        let seen_generation = bridge.store.generation();
        let last_sent = project_from_json(&bridge.store.json()).unwrap_or_else(|_| Project::demo());
        Self {
            bridge,
            free_run,
            status: String::new(),
            last_sent,
            seen_generation,
        }
    }
}

impl Host for PluginHost {
    fn hosted_project(&mut self) -> Option<Project> {
        Some(self.last_sent.clone())
    }

    fn standalone(&self) -> bool {
        false
    }

    fn refresh_ports(&mut self, _port: Port) {}
    fn connect(&mut self, _port: Port, _name: String) {}
    fn disconnect(&mut self, _port: Port) {}

    fn poll_event(&mut self) -> Option<HostEvent> {
        self.bridge.input.pop().map(|data| {
            HostEvent::Input(MidiInputMessage {
                timestamp_micros: 0,
                data,
                len: 3,
            })
        })
    }

    fn free_run(&self) -> Option<bool> {
        self.free_run
            .as_ref()
            .map(|control| control.params.free_run.value())
    }

    fn set_free_run(&mut self, on: bool) {
        if let Some(control) = &self.free_run {
            let setter = control.gui.param_setter();
            setter.begin_set_parameter(&control.params.free_run);
            setter.set_parameter(&control.params.free_run, on);
            setter.end_set_parameter(&control.params.free_run);
        }
    }

    fn request_scene(&mut self, scene_index: usize) -> bool {
        self.bridge
            .scene_request
            .store(scene_index, Ordering::Release);
        true
    }

    fn send(&mut self, data: [u8; 3], len: u8) {
        let _ = self.bridge.live.push((data, len));
    }

    fn panic(&mut self) {
        self.bridge.panic.store(true, Ordering::Release);
    }

    fn release_notes(&mut self) {
        self.bridge.release.store(true, Ordering::Release);
    }

    fn begin_frame(&mut self, engine: Engine<'_>) -> ClockReport {
        // Hat die DAW inzwischen einen gespeicherten Zustand geladen, zeigt
        // die Oberfläche dieses Projekt.
        let generation = self.bridge.store.generation();
        if generation != self.seen_generation {
            self.seen_generation = generation;
            if let Ok(project) = project_from_json(&self.bridge.store.json()) {
                self.last_sent = project.clone();
                *engine.project = project;
            }
        }
        let feedback = self.bridge.feedback();
        // Szenenwechsel im Audio-Thread (gestartet, vorgemerkt oder vom Song)
        // auch in der Fensterkopie nachziehen, ohne ihn als Bearbeitung
        // zurückzuschicken.
        if let Some(scene) = feedback.active_scene
            && engine.project.active_scene != Some(scene)
            && engine.project.apply_scene(scene).is_ok()
        {
            self.last_sent = engine.project.clone();
        }
        engine.transport.queued_scene = feedback.queued_scene;
        engine.transport.engine.playing = feedback.playing;
        engine.transport.engine.lane_positions = feedback.lane_positions;
        engine.transport.engine.lane_active = feedback.lane_active;
        let status = if feedback.free_running {
            format!("LÄUFT FREI · {:.1} BPM", feedback.tempo)
        } else if feedback.playing {
            format!("IM TAKT DER DAW · {:.1} BPM", feedback.tempo)
        } else {
            "IM TAKT DER DAW · WARTET".to_owned()
        };
        let changed = status != self.status;
        self.status = status;
        ClockReport {
            status: changed.then(|| self.status.clone()),
            last_external_clock: None,
        }
    }

    fn end_frame(&mut self, engine: Engine<'_>) {
        self.bridge
            .arp_chain
            .store(engine.arp.chain.unwrap_or(NO_SCENE), Ordering::Release);
        // Aufräumen, was der Audio-Thread abgegeben hat.
        while self.bridge.retired.pop().is_some() {}
        if *engine.project != self.last_sent {
            self.last_sent = engine.project.clone();
            self.bridge.send_edited(engine.project.clone());
            // Damit die DAW beim Speichern den neuen Stand bekommt.
            self.bridge
                .store
                .update_json(engine.project.to_json().unwrap_or_default());
        }
    }

    fn shutdown(&mut self, _engine: Engine<'_>) {}
}

#[cfg(test)]
mod tests {
    use klaus_core::arpeggiator::Arpeggiator;
    use klaus_core::model::Project;
    use klaus_core::transport::Transport;
    use klaus_ui::host::{Engine, Host};

    use super::{Bridge, Feedback, PluginHost};
    use crate::store::ProjectStore;

    #[test]
    fn edits_travel_to_audio_and_into_the_saved_state() {
        let bridge = Bridge::new(ProjectStore::with_project(&Project::demo()));
        let mut host = PluginHost::new(bridge.clone());
        let mut project = host.hosted_project().expect("Projekt aus der DAW");
        let mut transport = Transport::default();
        let mut arp = Arpeggiator::default();

        host.begin_frame(Engine {
            project: &mut project,
            transport: &mut transport,
            arp: &mut arp,
        });
        host.end_frame(Engine {
            project: &mut project,
            transport: &mut transport,
            arp: &mut arp,
        });
        assert!(
            bridge.take_edited().is_none(),
            "ohne Änderung nichts senden"
        );

        project.bpm = 77.0;
        host.end_frame(Engine {
            project: &mut project,
            transport: &mut transport,
            arp: &mut arp,
        });
        assert_eq!(bridge.take_edited().map(|p| p.bpm), Some(77.0));
        assert!(
            bridge.store.json().contains("77"),
            "Zustand für die DAW aktualisiert"
        );
    }

    /// Die echte Oberfläche läuft mit dem Plug-in-Host: Sie zeichnet ohne
    /// Ports und Transportknöpfe, schickt ohne Bearbeitung nichts und
    /// schreibt beim Schließen keinen Autosave.
    #[test]
    fn klaus_ui_runs_inside_the_plugin_host() {
        let bridge = Bridge::new(ProjectStore::with_project(&Project::demo()));
        let ctx = egui::Context::default();
        let mut app = klaus_ui::app::KlausApp::new(&ctx, Box::new(PluginHost::new(bridge.clone())));
        for _ in 0..3 {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 800.0),
                    )),
                    ..Default::default()
                },
                |ui| app.show(ui),
            );
            output.textures_delta.clear();
        }
        assert!(
            bridge.take_edited().is_none(),
            "Zeichnen allein ändert nichts"
        );
        drop(app);
    }

    #[test]
    fn scenes_and_input_notes_travel_between_window_and_audio() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../installer/beispiele/Kosmische Kadenz.klaus58");
        let project = klaus_core::persistence::load_project(&path).unwrap();
        let bridge = Bridge::new(ProjectStore::with_project(&project));
        let mut host = PluginHost::new(bridge.clone());
        let mut project = host.hosted_project().unwrap();
        let mut transport = Transport::default();
        let mut arp = Arpeggiator::default();

        // Klick in der Szenenleiste: Der Audio-Thread übernimmt.
        assert!(host.request_scene(2));
        assert_eq!(bridge.take_scene_request(), Some(2));
        assert_eq!(bridge.take_scene_request(), None);

        // Der Audio-Thread meldet die gestartete Szene; das Fenster zieht nach,
        // ohne das als eigene Bearbeitung zurückzuschicken.
        bridge.publish(Feedback {
            active_scene: Some(2),
            ..Feedback::default()
        });
        host.begin_frame(Engine {
            project: &mut project,
            transport: &mut transport,
            arp: &mut arp,
        });
        assert_eq!(project.active_scene, Some(2));
        host.end_frame(Engine {
            project: &mut project,
            transport: &mut transport,
            arp: &mut arp,
        });
        assert!(bridge.take_edited().is_none());

        // Noten vom Eingang kommen als Eingangsereignis im Fenster an.
        bridge.push_input([0x90, 60, 100]);
        match host.poll_event() {
            Some(klaus_ui::host::HostEvent::Input(message)) => {
                assert_eq!(message.data, [0x90, 60, 100]);
            }
            other => panic!("erwartet Eingang, bekam {other:?}"),
        }
        assert!(host.poll_event().is_none());
    }

    #[test]
    fn daw_state_load_reaches_the_open_window_and_feedback_shows() {
        let bridge = Bridge::new(ProjectStore::with_project(&Project::demo()));
        let mut host = PluginHost::new(bridge.clone());
        let mut project = host.hosted_project().unwrap();
        let mut transport = Transport::default();
        let mut arp = Arpeggiator::default();

        let mut loaded = Project::demo();
        loaded.bpm = 133.0;
        nice_plug::params::persist::PersistentField::set(&bridge.store, loaded.to_json().unwrap());
        let mut feedback = Feedback {
            playing: true,
            ..Feedback::default()
        };
        feedback.lane_positions[2] = 7;
        feedback.lane_active[2] = true;
        bridge.publish(feedback);

        host.begin_frame(Engine {
            project: &mut project,
            transport: &mut transport,
            arp: &mut arp,
        });
        assert_eq!(project.bpm, 133.0);
        assert!(transport.engine.playing);
        assert_eq!(transport.engine.lane_positions[2], 7);
        // Das geladene Projekt gilt nicht als Bearbeitung der Oberfläche.
        host.end_frame(Engine {
            project: &mut project,
            transport: &mut transport,
            arp: &mut arp,
        });
        assert!(bridge.take_edited().is_none());
    }
}
