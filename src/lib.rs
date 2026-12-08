//! Standalone-App von K.L.A.U.S. Sequencer 58: echte MIDI-Ports und ein
//! eigener Sequencer-Thread. Der musikalische Kern liegt in `klaus-core`, die
//! Oberfläche in `klaus-ui`; beide werden hier unter den gewohnten
//! Modulnamen weitergereicht.

pub use klaus_core::{
    arpeggiator, engine, generator, library, midi_export, midi_import, model, persistence, presets,
    render, scene_generator, step_edit, take_edit, transport,
};
pub use klaus_ui::{app, theme};

pub mod host;
pub mod midi;
pub mod sequencer;
