//! Macht aus einem Step-Trigger MIDI-Nachrichten mit Zeitversatz.
//!
//! Ohne Uhr und ohne Ports: Der Sequencer-Thread der Standalone-App rechnet
//! die Versätze in Zeitpunkte um, das Plug-in in Sample-Positionen.

use crate::engine::{StepTrigger, step_fires};
use crate::midi_message::{note_off, note_on};
use crate::model::{LaneKind, Project, StepState};
use crate::transport::Transport;

/// Eine MIDI-Nachricht, `offset_seconds` nach Beginn ihres Steps fällig.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimedMessage {
    pub offset_seconds: f64,
    pub data: [u8; 3],
    pub len: u8,
}

/// Erzeugt Note-On/Off für einen Step: Mute, Solo, Live-Skips, Probability,
/// A:B-Bedingung, Ratchets, Gate und Songtransposition.
pub fn step_messages(
    project: &Project,
    transport: &Transport,
    trigger: &StepTrigger,
    out: &mut Vec<TimedMessage>,
) {
    let any_solo = project.lanes.iter().any(|lane| lane.solo);
    let Some(lane) = project.lanes.get(trigger.lane) else {
        return;
    };
    if lane.muted || (any_solo && !lane.solo) {
        return;
    }
    if transport.live_skips.contains(&(trigger.lane, trigger.step)) {
        return;
    }
    let Some(step) = lane.steps.get(trigger.step) else {
        return;
    };
    if step.state != StepState::Active || step.notes.is_empty() {
        return;
    }
    if !step_fires(step, trigger.lane, trigger.step, trigger.cycle) {
        return;
    }
    let Some(chain) = project.chains.get(trigger.chain) else {
        return;
    };
    let channel = chain.route.channel.clamp(1, 16);
    // Ratchets teilen den Step so, wie er mit Swing tatsächlich dauert;
    // genauso rechnet der MIDI-Export.
    let step_seconds = trigger.duration_seconds;
    let ratchets = step.ratchets.clamp(1, 8);
    let slice_seconds = step_seconds / f64::from(ratchets);
    for ratchet in 0..ratchets {
        let note_time = slice_seconds * f64::from(ratchet);
        for note in &step.notes {
            let pitch = if transport.song_playback_active && lane.kind == LaneKind::Melody {
                (i16::from(note.pitch) + i16::from(transport.song_transpose)).clamp(0, 127) as u8
            } else {
                note.pitch
            };
            let gate_seconds = (slice_seconds * f64::from(note.gate.clamp(0.05, 1.0)))
                .clamp(0.001, slice_seconds * 0.98);
            out.push(TimedMessage {
                offset_seconds: note_time,
                data: note_on(channel, pitch, note.velocity),
                len: 3,
            });
            out.push(TimedMessage {
                offset_seconds: note_time + gate_seconds,
                data: note_off(channel, pitch),
                len: 3,
            });
        }
    }
}
