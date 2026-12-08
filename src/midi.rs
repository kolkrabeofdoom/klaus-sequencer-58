use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TryRecvError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use midir::{Ignore, MidiInput, MidiInputConnection, MidiOutput, MidiOutputConnection};

pub use klaus_core::midi_message::{
    MidiInputMessage, MidiStatus, NoteInput, control_change, decode_note, is_clock_status,
    note_off, note_on, panic_messages, program_change, sound_selection_messages,
};

const COMMAND_QUEUE_SIZE: usize = 4096;
const IDLE_POLL: Duration = Duration::from_millis(100);
/// Längste Schlafphase, solange Nachrichten anstehen.
///
/// `std::thread::sleep` nutzt unter Windows hochauflösende Timer und hält
/// diese Dauer auf etwa eine Millisekunde genau ein. `recv_timeout` dagegen
/// hängt am System-Timer, der standardmäßig nur alle 15,6 ms tickt.
const PRECISE_SLEEP: Duration = Duration::from_millis(1);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiEvent {
    Ports(Vec<String>),
    Status(MidiStatus),
}

/// Eingehendes MIDI-Realtime-Byte für Clock, Start, Continue oder Stop.
///
/// Diese Bytes gehen nicht über die Oberfläche, sondern direkt an den
/// Sequencer-Thread, damit der Follower-Modus nicht vom Bildtakt abhängt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockMessage {
    pub status: u8,
    pub received: Instant,
}

/// Puffer für Clock-Bytes, bis der Sequencer sie abholt (gut 20 s bei 120 BPM).
const CLOCK_QUEUE_SIZE: usize = 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiInputEvent {
    Ports(Vec<String>),
    Status(MidiStatus),
    Message(MidiInputMessage),
}

enum MidiCommand {
    RefreshPorts,
    Connect(String),
    Disconnect,
    Schedule { at: Instant, data: [u8; 3], len: u8 },
    Panic,
    Shutdown,
}

enum MidiInputCommand {
    RefreshPorts,
    Connect(String),
    Disconnect,
    Shutdown,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
struct ScheduledMessage {
    at: Instant,
    order: u64,
    data: [u8; 3],
    len: u8,
}

impl Ord for ScheduledMessage {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .at
            .cmp(&self.at)
            .then_with(|| other.order.cmp(&self.order))
    }
}

impl PartialOrd for ScheduledMessage {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Klonbarer Zugang zum MIDI-Scheduler, etwa für den Sequencer-Thread.
#[derive(Clone)]
pub struct MidiSender {
    command_tx: SyncSender<MidiCommand>,
}

impl MidiSender {
    pub fn schedule(&self, at: Instant, data: [u8; 3]) {
        self.schedule_short(at, data, 3);
    }

    pub fn schedule_short(&self, at: Instant, data: [u8; 3], len: u8) {
        let _ = self
            .command_tx
            .try_send(MidiCommand::Schedule { at, data, len });
    }

    pub fn schedule_realtime(&self, at: Instant, status: u8) {
        self.schedule_short(at, [status, 0, 0], 1);
    }

    /// Plant All Notes Off und All Sound Off auf allen Kanälen für `at`.
    ///
    /// Anders als [`MidiService::panic`] verwirft das keine bereits geplanten
    /// Nachrichten, sondern setzt die Panic-Nachrichten an ihren Zeitpunkt.
    pub fn schedule_panic(&self, at: Instant) {
        for message in panic_messages() {
            self.schedule(at, message);
        }
    }

    /// Verwirft alle geplanten Nachrichten und sendet sofort Panic.
    pub fn panic(&self) {
        let _ = self.command_tx.try_send(MidiCommand::Panic);
    }
}

pub struct MidiService {
    command_tx: SyncSender<MidiCommand>,
    event_rx: Receiver<MidiEvent>,
    worker: Option<JoinHandle<()>>,
}

pub struct MidiInputService {
    command_tx: SyncSender<MidiInputCommand>,
    event_rx: Receiver<MidiInputEvent>,
    clock_rx: Option<Receiver<ClockMessage>>,
    worker: Option<JoinHandle<()>>,
}

impl MidiService {
    pub fn new() -> Self {
        let (command_tx, command_rx) = mpsc::sync_channel(COMMAND_QUEUE_SIZE);
        let (event_tx, event_rx) = mpsc::channel();
        let worker = thread::Builder::new()
            .name("klaus-midi-scheduler".to_owned())
            .spawn(move || worker_loop(command_rx, event_tx))
            .expect("MIDI-Arbeitsthread muss gestartet werden können");
        let service = Self {
            command_tx,
            event_rx,
            worker: Some(worker),
        };
        service.refresh_ports();
        service
    }

    pub fn sender(&self) -> MidiSender {
        MidiSender {
            command_tx: self.command_tx.clone(),
        }
    }

    pub fn refresh_ports(&self) {
        let _ = self.command_tx.try_send(MidiCommand::RefreshPorts);
    }

    pub fn connect(&self, port_name: String) {
        let _ = self.command_tx.try_send(MidiCommand::Connect(port_name));
    }

    pub fn disconnect(&self) {
        let _ = self.command_tx.try_send(MidiCommand::Disconnect);
    }

    pub fn schedule(&self, at: Instant, data: [u8; 3]) {
        self.schedule_short(at, data, 3);
    }

    pub fn schedule_short(&self, at: Instant, data: [u8; 3], len: u8) {
        let _ = self
            .command_tx
            .try_send(MidiCommand::Schedule { at, data, len });
    }

    pub fn schedule_realtime(&self, at: Instant, status: u8) {
        let _ = self.command_tx.try_send(MidiCommand::Schedule {
            at,
            data: [status, 0, 0],
            len: 1,
        });
    }

    pub fn panic(&self) {
        let _ = self.command_tx.try_send(MidiCommand::Panic);
    }

    pub fn poll_event(&self) -> Option<MidiEvent> {
        self.event_rx.try_recv().ok()
    }
}

impl Default for MidiService {
    fn default() -> Self {
        Self::new()
    }
}

impl MidiInputService {
    pub fn new() -> Self {
        let (command_tx, command_rx) = mpsc::sync_channel(64);
        let (event_tx, event_rx) = mpsc::channel();
        let (clock_tx, clock_rx) = mpsc::sync_channel(CLOCK_QUEUE_SIZE);
        let worker = thread::Builder::new()
            .name("klaus-midi-input".to_owned())
            .spawn(move || input_worker_loop(command_rx, event_tx, clock_tx))
            .expect("MIDI-Eingangsthread muss gestartet werden können");
        let service = Self {
            command_tx,
            event_rx,
            clock_rx: Some(clock_rx),
            worker: Some(worker),
        };
        service.refresh_ports();
        service
    }

    pub fn refresh_ports(&self) {
        let _ = self.command_tx.try_send(MidiInputCommand::RefreshPorts);
    }

    pub fn connect(&self, port_name: String) {
        let _ = self
            .command_tx
            .try_send(MidiInputCommand::Connect(port_name));
    }

    pub fn disconnect(&self) {
        let _ = self.command_tx.try_send(MidiInputCommand::Disconnect);
    }

    pub fn poll_event(&self) -> Option<MidiInputEvent> {
        self.event_rx.try_recv().ok()
    }

    /// Übergibt den Empfänger für Clock-Bytes, einmalig, an den Sequencer-Thread.
    pub fn take_clock_receiver(&mut self) -> Option<Receiver<ClockMessage>> {
        self.clock_rx.take()
    }
}

impl Default for MidiInputService {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for MidiInputService {
    fn drop(&mut self) {
        let _ = self.command_tx.send(MidiInputCommand::Shutdown);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl Drop for MidiService {
    fn drop(&mut self) {
        let _ = self.command_tx.send(MidiCommand::Shutdown);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn worker_loop(command_rx: Receiver<MidiCommand>, event_tx: mpsc::Sender<MidiEvent>) {
    let mut connection: Option<MidiOutputConnection> = None;
    let mut pending = BinaryHeap::<ScheduledMessage>::new();
    let mut order = 0_u64;
    let _ = event_tx.send(MidiEvent::Status(MidiStatus::Disconnected));

    loop {
        send_due(&mut connection, &mut pending, &event_tx);
        let command = match pending.peek().map(|message| message.at) {
            // Nichts geplant: blockierend warten, das kostet keine Rechenzeit.
            None => command_rx.recv_timeout(IDLE_POLL),
            // Nachrichten stehen an: Befehle nur abholen, sonst präzise schlafen.
            Some(due) => match command_rx.try_recv() {
                Ok(command) => Ok(command),
                Err(TryRecvError::Empty) => {
                    let wait = due
                        .saturating_duration_since(Instant::now())
                        .min(PRECISE_SLEEP);
                    if !wait.is_zero() {
                        thread::sleep(wait);
                    }
                    Err(RecvTimeoutError::Timeout)
                }
                Err(TryRecvError::Disconnected) => Err(RecvTimeoutError::Disconnected),
            },
        };

        match command {
            Ok(MidiCommand::RefreshPorts) => {
                let ports = output_port_names().unwrap_or_else(|error| {
                    let _ = event_tx.send(MidiEvent::Status(MidiStatus::Error(error.clone())));
                    Vec::new()
                });
                let _ = event_tx.send(MidiEvent::Ports(ports));
            }
            Ok(MidiCommand::Connect(name)) => {
                pending.clear();
                panic_connection(&mut connection);
                connection = None;
                let _ = event_tx.send(MidiEvent::Status(MidiStatus::Connecting(name.clone())));
                match connect_output(&name) {
                    Ok(open_connection) => {
                        connection = Some(open_connection);
                        let _ = event_tx.send(MidiEvent::Status(MidiStatus::Connected(name)));
                    }
                    Err(error) => {
                        let _ = event_tx.send(MidiEvent::Status(MidiStatus::Error(error)));
                    }
                }
            }
            Ok(MidiCommand::Disconnect) => {
                pending.clear();
                panic_connection(&mut connection);
                connection = None;
                let _ = event_tx.send(MidiEvent::Status(MidiStatus::Disconnected));
            }
            Ok(MidiCommand::Schedule { at, data, len }) => {
                if connection.is_some() {
                    pending.push(ScheduledMessage {
                        at,
                        order,
                        data,
                        len: len.clamp(1, 3),
                    });
                    order = order.wrapping_add(1);
                }
            }
            Ok(MidiCommand::Panic) => {
                pending.clear();
                panic_connection(&mut connection);
            }
            Ok(MidiCommand::Shutdown) | Err(RecvTimeoutError::Disconnected) => {
                pending.clear();
                panic_connection(&mut connection);
                break;
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}

fn input_worker_loop(
    command_rx: Receiver<MidiInputCommand>,
    event_tx: mpsc::Sender<MidiInputEvent>,
    clock_tx: SyncSender<ClockMessage>,
) {
    let mut connection: Option<MidiInputConnection<()>> = None;
    let _ = event_tx.send(MidiInputEvent::Status(MidiStatus::Disconnected));
    loop {
        match command_rx.recv() {
            Ok(MidiInputCommand::RefreshPorts) => {
                let ports = input_port_names().unwrap_or_else(|error| {
                    let _ = event_tx.send(MidiInputEvent::Status(MidiStatus::Error(error)));
                    Vec::new()
                });
                let _ = event_tx.send(MidiInputEvent::Ports(ports));
            }
            Ok(MidiInputCommand::Connect(name)) => {
                connection = None;
                let _ = event_tx.send(MidiInputEvent::Status(MidiStatus::Connecting(name.clone())));
                match connect_input(&name, event_tx.clone(), clock_tx.clone()) {
                    Ok(open_connection) => {
                        connection = Some(open_connection);
                        let _ = event_tx.send(MidiInputEvent::Status(MidiStatus::Connected(name)));
                    }
                    Err(error) => {
                        let _ = event_tx.send(MidiInputEvent::Status(MidiStatus::Error(error)));
                    }
                }
            }
            Ok(MidiInputCommand::Disconnect) => {
                connection = None;
                let _ = event_tx.send(MidiInputEvent::Status(MidiStatus::Disconnected));
            }
            Ok(MidiInputCommand::Shutdown) | Err(_) => {
                drop(connection);
                break;
            }
        }
    }
}

fn output_port_names() -> Result<Vec<String>, String> {
    let output = MidiOutput::new("K.L.A.U.S. Sequencer 58")
        .map_err(|error| format!("MIDI konnte nicht initialisiert werden: {error}"))?;
    let mut names: Vec<String> = output
        .ports()
        .iter()
        .filter_map(|port| output.port_name(port).ok())
        .collect();
    names.sort_unstable();
    names.dedup();
    Ok(names)
}

fn input_port_names() -> Result<Vec<String>, String> {
    let input = MidiInput::new("K.L.A.U.S. Sequencer 58")
        .map_err(|error| format!("MIDI-Eingang konnte nicht initialisiert werden: {error}"))?;
    let mut names: Vec<String> = input
        .ports()
        .iter()
        .filter_map(|port| input.port_name(port).ok())
        .collect();
    names.sort_unstable();
    names.dedup();
    Ok(names)
}

fn connect_output(name: &str) -> Result<MidiOutputConnection, String> {
    let output = MidiOutput::new("K.L.A.U.S. Sequencer 58")
        .map_err(|error| format!("MIDI konnte nicht initialisiert werden: {error}"))?;
    let ports = output.ports();
    let port = ports
        .iter()
        .find(|port| {
            output
                .port_name(port)
                .is_ok_and(|candidate| candidate == name)
        })
        .ok_or_else(|| format!("MIDI-Ausgang '{name}' wurde nicht gefunden"))?;
    output
        .connect(port, "K.L.A.U.S. MIDI Out")
        .map_err(|error| format!("Verbindung zu '{name}' fehlgeschlagen: {error}"))
}

fn connect_input(
    name: &str,
    event_tx: mpsc::Sender<MidiInputEvent>,
    clock_tx: SyncSender<ClockMessage>,
) -> Result<MidiInputConnection<()>, String> {
    let mut input = MidiInput::new("K.L.A.U.S. Sequencer 58")
        .map_err(|error| format!("MIDI-Eingang konnte nicht initialisiert werden: {error}"))?;
    input.ignore(Ignore::None);
    let ports = input.ports();
    let port = ports
        .iter()
        .find(|port| {
            input
                .port_name(port)
                .is_ok_and(|candidate| candidate == name)
        })
        .ok_or_else(|| format!("MIDI-Eingang '{name}' wurde nicht gefunden"))?;
    input
        .connect(
            port,
            "K.L.A.U.S. MIDI In",
            move |timestamp, bytes, ()| {
                if bytes.is_empty() {
                    return;
                }
                if is_clock_status(bytes[0]) {
                    let _ = clock_tx.try_send(ClockMessage {
                        status: bytes[0],
                        received: Instant::now(),
                    });
                    return;
                }
                let mut data = [0_u8; 3];
                let len = bytes.len().min(3);
                data[..len].copy_from_slice(&bytes[..len]);
                let _ = event_tx.send(MidiInputEvent::Message(MidiInputMessage {
                    timestamp_micros: timestamp,
                    data,
                    len: len as u8,
                }));
            },
            (),
        )
        .map_err(|error| format!("Verbindung zu MIDI-Eingang '{name}' fehlgeschlagen: {error}"))
}

fn send_due(
    connection: &mut Option<MidiOutputConnection>,
    pending: &mut BinaryHeap<ScheduledMessage>,
    event_tx: &mpsc::Sender<MidiEvent>,
) {
    let now = Instant::now();
    while pending.peek().is_some_and(|message| message.at <= now) {
        let Some(message) = pending.pop() else {
            break;
        };
        if let Some(open_connection) = connection.as_mut()
            && let Err(error) = open_connection.send(&message.data[..usize::from(message.len)])
        {
            let _ = event_tx.send(MidiEvent::Status(MidiStatus::Error(format!(
                "MIDI-Senden fehlgeschlagen: {error}"
            ))));
        }
    }
}

fn panic_connection(connection: &mut Option<MidiOutputConnection>) {
    if let Some(open_connection) = connection.as_mut() {
        for message in panic_messages() {
            let _ = open_connection.send(&message);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        MidiInputMessage, NoteInput, control_change, decode_note, note_off, note_on,
        panic_messages, program_change, sound_selection_messages,
    };

    #[test]
    fn note_messages_use_one_based_channels_and_clamp_data() {
        assert_eq!(note_on(1, 60, 100), [0x90, 60, 100]);
        assert_eq!(note_on(16, 200, 200), [0x9F, 127, 127]);
        assert_eq!(note_off(3, 64), [0x82, 64, 0]);
    }

    #[test]
    fn panic_covers_all_channels_with_both_safety_controllers() {
        let messages = panic_messages();
        assert_eq!(messages.len(), 32);
        assert_eq!(messages[0], [0xB0, 123, 0]);
        assert_eq!(messages[1], [0xB0, 120, 0]);
        assert_eq!(messages[30], [0xBF, 123, 0]);
        assert_eq!(messages[31], [0xBF, 120, 0]);
    }

    #[test]
    fn sound_selection_messages_use_the_requested_channel() {
        assert_eq!(control_change(3, 0, 12), [0xB2, 0, 12]);
        assert_eq!(control_change(3, 32, 7), [0xB2, 32, 7]);
        assert_eq!(program_change(3, 41), [0xC2, 41, 0]);
        assert_eq!(program_change(16, 200), [0xCF, 127, 0]);
        assert_eq!(
            sound_selection_messages(3, Some(12), Some(7), 41),
            vec![([0xB2, 0, 12], 3), ([0xB2, 32, 7], 3), ([0xC2, 41, 0], 2)]
        );
        assert_eq!(
            sound_selection_messages(3, None, None, 41),
            vec![([0xC2, 41, 0], 2)]
        );
    }

    #[test]
    fn note_decoder_treats_zero_velocity_note_on_as_note_off() {
        let note_on_message = MidiInputMessage {
            timestamp_micros: 0,
            data: [0x92, 64, 99],
            len: 3,
        };
        assert_eq!(
            decode_note(note_on_message),
            Some(NoteInput::On {
                channel: 3,
                pitch: 64,
                velocity: 99,
            })
        );
        assert_eq!(
            decode_note(MidiInputMessage {
                data: [0x92, 64, 0],
                ..note_on_message
            }),
            Some(NoteInput::Off {
                channel: 3,
                pitch: 64,
            })
        );
    }
}
