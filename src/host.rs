//! Der Host der Standalone-App: echte MIDI-Ports über midir und ein eigener
//! Sequencer-Thread, der vorausplant.

use std::sync::{Arc, Mutex};
use std::time::Instant;

use klaus_ui::host::{ClockReport, Engine, Host, HostEvent, Port};

use crate::midi::{MidiEvent, MidiInputEvent, MidiInputService, MidiService};
use crate::sequencer::{SequencerCore, SequencerThread, SharedCore, lock};

pub struct StandaloneHost {
    midi: MidiService,
    midi_input: MidiInputService,
    /// Gemeinsamer Zustand mit dem Sequencer-Thread; entsteht beim ersten Bild.
    core: Option<SharedCore>,
    thread: Option<SequencerThread>,
}

impl StandaloneHost {
    pub fn new() -> Self {
        Self {
            midi: MidiService::new(),
            midi_input: MidiInputService::new(),
            core: None,
            thread: None,
        }
    }

    pub fn is_running(&self) -> bool {
        self.thread.is_some()
    }

    /// Startet den Sequencer-Thread und übergibt ihm Projekt und Transport.
    fn ensure_sequencer(&mut self, engine: Engine<'_>) -> SharedCore {
        if let Some(core) = &self.core {
            return Arc::clone(core);
        }
        let core = Arc::new(Mutex::new(SequencerCore::new(
            std::mem::take(engine.project),
            std::mem::take(engine.transport),
            std::mem::take(engine.arp),
        )));
        self.thread = Some(SequencerThread::spawn(
            Arc::clone(&core),
            self.midi.sender(),
            self.midi_input.take_clock_receiver(),
        ));
        self.core = Some(Arc::clone(&core));
        core
    }
}

impl Default for StandaloneHost {
    fn default() -> Self {
        Self::new()
    }
}

fn swap(core: &mut SequencerCore, engine: Engine<'_>) {
    std::mem::swap(engine.project, &mut core.project);
    std::mem::swap(engine.transport, &mut core.transport);
    std::mem::swap(engine.arp, &mut core.arp);
}

impl Host for StandaloneHost {
    fn refresh_ports(&mut self, port: Port) {
        match port {
            Port::Output => self.midi.refresh_ports(),
            Port::Input => self.midi_input.refresh_ports(),
        }
    }

    fn connect(&mut self, port: Port, name: String) {
        match port {
            Port::Output => self.midi.connect(name),
            Port::Input => self.midi_input.connect(name),
        }
    }

    fn disconnect(&mut self, port: Port) {
        match port {
            Port::Output => self.midi.disconnect(),
            Port::Input => self.midi_input.disconnect(),
        }
    }

    fn poll_event(&mut self) -> Option<HostEvent> {
        if let Some(event) = self.midi.poll_event() {
            return Some(match event {
                MidiEvent::Ports(ports) => HostEvent::Ports(Port::Output, ports),
                MidiEvent::Status(status) => HostEvent::Status(Port::Output, status),
            });
        }
        self.midi_input.poll_event().map(|event| match event {
            MidiInputEvent::Ports(ports) => HostEvent::Ports(Port::Input, ports),
            MidiInputEvent::Status(status) => HostEvent::Status(Port::Input, status),
            MidiInputEvent::Message(message) => HostEvent::Input(message),
        })
    }

    fn send(&mut self, data: [u8; 3], len: u8) {
        self.midi.schedule_short(Instant::now(), data, len);
    }

    fn panic(&mut self) {
        self.midi.panic();
    }

    fn release_notes(&mut self) {
        self.midi.sender().schedule_panic(Instant::now());
    }

    fn begin_frame(&mut self, engine: Engine<'_>) -> ClockReport {
        // Der Thread schläft, solange die Oberfläche den Zustand hat. Dank
        // Vorausplanung ist das nicht hörbar, solange ein Bild kürzer ist als
        // die Vorausplanung.
        let core = self.ensure_sequencer(Engine {
            project: engine.project,
            transport: engine.transport,
            arp: engine.arp,
        });
        let mut shared = lock(&core);
        swap(&mut shared, engine);
        shared.lent_to_ui = true;
        ClockReport {
            status: shared.clock_status.take(),
            last_external_clock: shared.last_external_clock,
        }
    }

    fn end_frame(&mut self, engine: Engine<'_>) {
        if let Some(core) = &self.core {
            let mut shared = lock(core);
            swap(&mut shared, engine);
            shared.lent_to_ui = false;
        }
    }

    fn shutdown(&mut self, engine: Engine<'_>) {
        if let Some(mut thread) = self.thread.take() {
            thread.stop();
        }
        if let Some(core) = self.core.take() {
            let mut shared = lock(&core);
            if !shared.lent_to_ui {
                swap(&mut shared, engine);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use klaus_ui::arpeggiator::Arpeggiator;
    use klaus_ui::host::{Engine, Host};
    use klaus_ui::model::Project;
    use klaus_ui::transport::Transport;

    use super::StandaloneHost;
    use crate::sequencer::lock;

    #[test]
    fn handoff_keeps_project_and_transport_intact() {
        let mut project = Project::demo();
        project.bpm = 97.0;
        let mut transport = Transport::default();
        transport.scene_status = "HANDOFF".to_owned();
        let mut arp = Arpeggiator::default();
        let mut host = StandaloneHost::new();

        macro_rules! engine {
            () => {
                Engine {
                    project: &mut project,
                    transport: &mut transport,
                    arp: &mut arp,
                }
            };
        }

        host.begin_frame(engine!());
        assert!(host.is_running());
        assert_eq!(
            project.bpm, 97.0,
            "während des Bildes gehört das Projekt der Oberfläche"
        );
        host.end_frame(engine!());
        {
            let core = host.core.as_ref().expect("Sequencer läuft");
            let shared = lock(core);
            assert_eq!(shared.project.bpm, 97.0);
            assert_eq!(shared.transport.scene_status, "HANDOFF");
            assert!(!shared.lent_to_ui);
        }
        assert_ne!(
            project.bpm, 97.0,
            "zwischen den Bildern hat der Thread das Projekt"
        );

        host.shutdown(engine!());
        assert!(!host.is_running());
        assert_eq!(project.bpm, 97.0);
        assert_eq!(transport.scene_status, "HANDOFF");
    }
}
