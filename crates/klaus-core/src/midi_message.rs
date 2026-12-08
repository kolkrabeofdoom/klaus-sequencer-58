//! MIDI-Nachrichten als reine Bytes: Bauen, Zerlegen und Verbindungsstatus.
//! Ohne Ports und ohne Uhrzeit, damit Standalone-App und Plug-in dieselben
//! Helfer nutzen.

/// Zustand einer MIDI-Verbindung, wie ihn die Oberfläche anzeigt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiStatus {
    Disconnected,
    Connecting(String),
    Connected(String),
    Error(String),
}

/// Eine eingehende MIDI-Nachricht mit Zeitstempel des Treibers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiInputMessage {
    pub timestamp_micros: u64,
    pub data: [u8; 3],
    pub len: u8,
}

/// Eine erkannte Note aus einer eingehenden Nachricht.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteInput {
    On {
        channel: u8,
        pitch: u8,
        velocity: u8,
    },
    Off {
        channel: u8,
        pitch: u8,
    },
}

pub fn note_on(channel: u8, pitch: u8, velocity: u8) -> [u8; 3] {
    [
        0x90 | channel.saturating_sub(1).min(15),
        pitch.min(127),
        velocity.min(127),
    ]
}

pub fn note_off(channel: u8, pitch: u8) -> [u8; 3] {
    [0x80 | channel.saturating_sub(1).min(15), pitch.min(127), 0]
}

pub fn control_change(channel: u8, controller: u8, value: u8) -> [u8; 3] {
    [
        0xB0 | channel.saturating_sub(1).min(15),
        controller.min(127),
        value.min(127),
    ]
}

pub fn program_change(channel: u8, program: u8) -> [u8; 3] {
    [
        0xC0 | channel.saturating_sub(1).min(15),
        program.min(127),
        0,
    ]
}

pub fn sound_selection_messages(
    channel: u8,
    bank_msb: Option<u8>,
    bank_lsb: Option<u8>,
    program: u8,
) -> Vec<([u8; 3], u8)> {
    let mut messages = Vec::with_capacity(3);
    if let Some(value) = bank_msb {
        messages.push((control_change(channel, 0, value), 3));
    }
    if let Some(value) = bank_lsb {
        messages.push((control_change(channel, 32, value), 3));
    }
    messages.push((program_change(channel, program), 2));
    messages
}

pub fn panic_messages() -> Vec<[u8; 3]> {
    let mut messages = Vec::with_capacity(32);
    for channel in 0_u8..16 {
        messages.push([0xB0 | channel, 123, 0]);
        messages.push([0xB0 | channel, 120, 0]);
    }
    messages
}

pub fn decode_note(message: MidiInputMessage) -> Option<NoteInput> {
    if message.len < 3 {
        return None;
    }
    let channel = (message.data[0] & 0x0F) + 1;
    let pitch = message.data[1].min(127);
    match message.data[0] & 0xF0 {
        0x90 if message.data[2] > 0 => Some(NoteInput::On {
            channel,
            pitch,
            velocity: message.data[2].min(127),
        }),
        0x80 | 0x90 => Some(NoteInput::Off { channel, pitch }),
        _ => None,
    }
}

/// Clock (F8), Start (FA), Continue (FB) oder Stop (FC).
pub fn is_clock_status(status: u8) -> bool {
    matches!(status, 0xF8 | 0xFA | 0xFB | 0xFC)
}
