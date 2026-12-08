//! Standalone-App von K.L.A.U.S. Sequencer 58: Oberfläche, MIDI-Ports und
//! eigener Sequencer-Thread. Der musikalische Kern liegt in `klaus-core` und
//! wird hier unter den gewohnten Modulnamen weitergereicht.

pub use klaus_core::{
    arpeggiator, engine, generator, library, midi_export, midi_import, model, persistence, presets,
    scene_generator, step_edit, take_edit, transport,
};

pub mod app;
pub mod midi;
pub mod sequencer;
pub mod theme;
