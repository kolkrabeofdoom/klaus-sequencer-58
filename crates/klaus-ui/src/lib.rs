//! Oberfläche von K.L.A.U.S. Sequencer 58.
//!
//! Läuft gegen die [`host::Host`]-Schnittstelle: Die Standalone-App stellt
//! echte MIDI-Ports, das Plug-in später die DAW.

pub use klaus_core::{
    arpeggiator, engine, generator, library, midi_export, midi_import, midi_message, model,
    persistence, presets, render, scene_generator, step_edit, take_edit, transport,
};

pub mod app;
pub mod host;
pub mod theme;
