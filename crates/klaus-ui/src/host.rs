//! Die Schnittstelle zwischen Oberfläche und dem, der sie beherbergt.
//!
//! Die Oberfläche weiß nicht, ob echte MIDI-Ports dahinterstecken (Standalone)
//! oder eine DAW (Plug-in). Sie fragt nach Ports, schickt Noten und Panik und
//! leiht dem Klangerzeuger pro Bild Projekt und Transport aus.

use std::time::Instant;

use crate::arpeggiator::Arpeggiator;
use crate::midi_message::{MidiInputMessage, MidiStatus};
use crate::model::Project;
use crate::transport::Transport;

/// Welche Seite einer MIDI-Verbindung gemeint ist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Port {
    Output,
    Input,
}

/// Was der Host der Oberfläche zwischen zwei Bildern mitteilt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostEvent {
    /// Neue Liste verfügbarer Ports.
    Ports(Port, Vec<String>),
    /// Verbindungsstatus hat sich geändert.
    Status(Port, MidiStatus),
    /// Eingehende Nachricht vom MIDI-Eingang (Noten, Controller).
    Input(MidiInputMessage),
}

/// Der Zustand, den Oberfläche und Klangerzeuger sich teilen.
///
/// Zwischen [`Host::begin_frame`] und [`Host::end_frame`] gehört er der
/// Oberfläche, sonst dem Klangerzeuger.
pub struct Engine<'a> {
    pub project: &'a mut Project,
    pub transport: &'a mut Transport,
    pub arp: &'a mut Arpeggiator,
}

/// Was der Klangerzeuger seit dem letzten Bild über die Clock gelernt hat.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClockReport {
    /// Neue Statuszeile für die Clock-Anzeige, falls sich etwas geändert hat.
    pub status: Option<String>,
    /// Zeitpunkt des letzten externen Clock-Pulses.
    pub last_external_clock: Option<Instant>,
}

/// `Send`, weil das Plug-in die Oberfläche auf dem Fensterthread der DAW
/// erzeugt und wieder abbaut.
pub trait Host: Send {
    /// Bringt der Host ein Projekt mit, startet die Oberfläche damit und
    /// speichert nichts selbst (Plug-in: das Projekt aus dem DAW-Projekt).
    fn hosted_project(&mut self) -> Option<Project> {
        None
    }

    /// Eigene MIDI-Ports, MIDI-Clock und Transport anzeigen? Im Plug-in macht
    /// das die DAW.
    fn standalone(&self) -> bool {
        true
    }

    /// Szene starten. Liefert `true`, wenn der Host das übernimmt (Plug-in:
    /// der Audio-Thread startet sie im Takt der DAW); sonst startet die
    /// Oberfläche sie selbst über ihren Transport.
    fn request_scene(&mut self, _scene_index: usize) -> bool {
        false
    }

    /// „Frei laufen“: Spielt Klaus weiter, wenn der Takt von außen steht?
    /// `None`, wenn es die Einstellung bei diesem Host nicht gibt.
    fn free_run(&self) -> Option<bool> {
        None
    }

    fn set_free_run(&mut self, _on: bool) {}

    /// Fragt die verfügbaren Ports neu ab; die Antwort kommt als [`HostEvent::Ports`].
    fn refresh_ports(&mut self, port: Port);
    fn connect(&mut self, port: Port, name: String);
    fn disconnect(&mut self, port: Port);
    /// Holt das nächste Ereignis ab, solange welche anstehen.
    fn poll_event(&mut self) -> Option<HostEvent>;

    /// Schickt eine kurze Nachricht (1 bis 3 Bytes) sofort raus.
    fn send(&mut self, data: [u8; 3], len: u8);
    /// Harte Panik: verwirft alles Geplante und schaltet alle Noten ab.
    fn panic(&mut self);
    /// Weiche Panik: Noten beenden, vorausgeplante Steps laufen weiter.
    fn release_notes(&mut self);

    /// Leiht der Oberfläche den gemeinsamen Zustand für ein Bild.
    fn begin_frame(&mut self, engine: Engine<'_>) -> ClockReport;
    /// Gibt den Zustand nach dem Bild an den Klangerzeuger zurück.
    fn end_frame(&mut self, engine: Engine<'_>);
    /// Holt den Zustand endgültig zurück, etwa vor dem Beenden.
    fn shutdown(&mut self, engine: Engine<'_>);
}

/// Ein Host ohne Ports und ohne Klangerzeuger, für Tests und Bildschirmfotos.
/// Merkt sich, was die Oberfläche gesendet hat.
#[derive(Debug, Default)]
pub struct SilentHost {
    pub sent: Vec<([u8; 3], u8)>,
    pub panics: usize,
    pub releases: usize,
    pub events: std::collections::VecDeque<HostEvent>,
}

impl Host for SilentHost {
    fn refresh_ports(&mut self, _port: Port) {}
    fn connect(&mut self, _port: Port, _name: String) {}
    fn disconnect(&mut self, _port: Port) {}
    fn poll_event(&mut self) -> Option<HostEvent> {
        self.events.pop_front()
    }
    fn send(&mut self, data: [u8; 3], len: u8) {
        self.sent.push((data, len));
    }
    fn panic(&mut self) {
        self.panics += 1;
    }
    fn release_notes(&mut self) {
        self.releases += 1;
    }
    fn begin_frame(&mut self, _engine: Engine<'_>) -> ClockReport {
        ClockReport::default()
    }
    fn end_frame(&mut self, _engine: Engine<'_>) {}
    fn shutdown(&mut self, _engine: Engine<'_>) {}
}
