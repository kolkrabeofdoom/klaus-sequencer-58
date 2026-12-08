//! Der musikalische Kern von K.L.A.U.S. Sequencer 58: Projektmodell, Engine,
//! Transport, Arpeggiator, Generatoren, MIDI-Dateien, Presets und Projektdateien.
//!
//! Dieses Crate kennt weder eine Oberfläche noch MIDI-Ports noch die Uhrzeit.
//! Es rechnet in Pulsen (24 pro Viertel) und Sekunden-Offsets. Die
//! Standalone-App und das spätere Plug-in bauen beide darauf auf.

pub mod arpeggiator;
pub mod engine;
pub mod generator;
pub mod library;
pub mod midi_export;
pub mod midi_import;
pub mod midi_message;
pub mod model;
pub mod persistence;
pub mod presets;
pub mod render;
pub mod scene_generator;
pub mod step_edit;
pub mod take_edit;
pub mod transport;
