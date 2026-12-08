//! Preset-Bibliothek, die über Projekte hinweg gilt.
//!
//! Werks-Presets sind fest eingebaut. Eigene Presets liegen in einer JSON-Datei
//! neben dem Autosave und stehen damit in jedem Projekt zur Verfügung. Die
//! Bibliothek enthält Arp-Presets und Geräteprofile mit Drum-Notenbelegung.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::model::{ArpMode, ArpeggiatorSettings, DeviceProfile, StepDivision};
use crate::persistence::default_autosave_path;

pub const PRESET_FORMAT_VERSION: u32 = 1;

/// Klangliche Einstellungen des Arpeggiators. Ein/Aus und Latch gehören zum
/// Spielzustand und bleiben beim Laden eines Presets unverändert.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArpPreset {
    pub name: String,
    pub mode: ArpMode,
    pub octaves: u8,
    pub division: StepDivision,
    pub gate: f32,
    pub ratchets: u8,
}

impl ArpPreset {
    pub fn from_settings(name: &str, settings: &ArpeggiatorSettings) -> Self {
        Self {
            name: normalize_name(name),
            mode: settings.mode,
            octaves: settings.octaves.clamp(1, 4),
            division: settings.division,
            gate: settings.gate.clamp(0.05, 1.0),
            ratchets: settings.ratchets.clamp(1, 8),
        }
    }

    pub fn apply_to(&self, settings: &mut ArpeggiatorSettings) {
        settings.mode = self.mode;
        settings.octaves = self.octaves.clamp(1, 4);
        settings.division = self.division;
        settings.gate = self.gate.clamp(0.05, 1.0);
        settings.ratchets = self.ratchets.clamp(1, 8);
    }

    /// Entsprechen die Einstellungen genau diesem Preset?
    pub fn matches(&self, settings: &ArpeggiatorSettings) -> bool {
        self.mode == settings.mode
            && self.octaves == settings.octaves
            && self.division == settings.division
            && (self.gate - settings.gate).abs() < 0.005
            && self.ratchets == settings.ratchets
    }
}

fn preset(
    name: &str,
    mode: ArpMode,
    octaves: u8,
    division: StepDivision,
    gate: f32,
    ratchets: u8,
) -> ArpPreset {
    ArpPreset {
        name: name.to_owned(),
        mode,
        octaves,
        division,
        gate,
        ratchets,
    }
}

/// Eingebaute Presets mit Berlin-School-Einschlag.
pub fn factory_arp_presets() -> Vec<ArpPreset> {
    vec![
        preset(
            "KOSMISCHE ACHTEL",
            ArpMode::Up,
            2,
            StepDivision::Eighth,
            0.5,
            1,
        ),
        preset(
            "SECHZEHNTEL-STROM",
            ArpMode::UpDown,
            2,
            StepDivision::Sixteenth,
            0.45,
            1,
        ),
        preset(
            "TRIOLEN-TREPPE",
            ArpMode::Up,
            3,
            StepDivision::SixteenthTriplet,
            0.4,
            1,
        ),
        preset("ABSTIEG", ArpMode::Down, 2, StepDivision::Sixteenth, 0.6, 1),
        preset(
            "RATCHET-PULS",
            ArpMode::AsPlayed,
            1,
            StepDivision::Eighth,
            0.3,
            3,
        ),
        preset(
            "STERNENSTAUB",
            ArpMode::Random,
            3,
            StepDivision::Sixteenth,
            0.25,
            2,
        ),
    ]
}

/// Namen werden getrimmt und in Großbuchstaben geführt, wie überall in Klaus.
pub fn normalize_name(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_uppercase()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PresetLibrary {
    #[serde(default)]
    pub format_version: u32,
    #[serde(default)]
    pub arp: Vec<ArpPreset>,
    #[serde(default)]
    pub devices: Vec<DeviceProfile>,
}

impl Default for PresetLibrary {
    fn default() -> Self {
        Self {
            format_version: PRESET_FORMAT_VERSION,
            arp: Vec::new(),
            devices: Vec::new(),
        }
    }
}

impl PresetLibrary {
    /// Werks-Presets, gefolgt von den eigenen; `true` markiert Werks-Presets.
    pub fn all_arp_presets(&self) -> Vec<(bool, ArpPreset)> {
        factory_arp_presets()
            .into_iter()
            .map(|preset| (true, preset))
            .chain(self.arp.iter().cloned().map(|preset| (false, preset)))
            .collect()
    }

    /// Legt ein eigenes Preset an oder überschreibt eines mit gleichem Namen.
    pub fn store_arp(&mut self, preset: ArpPreset) -> Result<(), String> {
        let name = normalize_name(&preset.name);
        if name.is_empty() {
            return Err("BITTE EINEN NAMEN EINGEBEN".to_owned());
        }
        if factory_arp_presets()
            .iter()
            .any(|factory| factory.name == name)
        {
            return Err(format!("{name} IST EIN WERKS-PRESET"));
        }
        let preset = ArpPreset { name, ..preset };
        match self.arp.iter_mut().find(|item| item.name == preset.name) {
            Some(existing) => *existing = preset,
            None => self.arp.push(preset),
        }
        self.arp.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(())
    }

    pub fn remove_arp(&mut self, name: &str) -> bool {
        let before = self.arp.len();
        self.arp.retain(|preset| preset.name != name);
        self.arp.len() != before
    }

    /// Werks-Geräteprofile, gefolgt von den eigenen; `true` markiert Werks-Profile.
    pub fn all_device_profiles(&self) -> Vec<(bool, DeviceProfile)> {
        factory_device_profiles()
            .into_iter()
            .map(|profile| (true, profile))
            .chain(self.devices.iter().cloned().map(|profile| (false, profile)))
            .collect()
    }

    /// Legt ein eigenes Geräteprofil an oder überschreibt eines mit gleichem Namen.
    pub fn store_device(&mut self, profile: &DeviceProfile) -> Result<DeviceProfile, String> {
        let profile = profile.normalized();
        if profile.name.is_empty() {
            return Err("BITTE EINEN NAMEN EINGEBEN".to_owned());
        }
        if profile.drum_notes.is_empty() {
            return Err("DAS PROFIL BRAUCHT MINDESTENS EINE NOTE".to_owned());
        }
        if profile.name == DeviceProfile::standard().name
            || factory_device_profiles()
                .iter()
                .any(|factory| factory.name == profile.name)
        {
            return Err(format!("{} IST EIN WERKS-PROFIL", profile.name));
        }
        match self
            .devices
            .iter_mut()
            .find(|item| item.name == profile.name)
        {
            Some(existing) => *existing = profile.clone(),
            None => self.devices.push(profile.clone()),
        }
        self.devices.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(profile)
    }

    pub fn remove_device(&mut self, name: &str) -> bool {
        let before = self.devices.len();
        self.devices.retain(|profile| profile.name != name);
        self.devices.len() != before
    }
}

/// Eingebaute, anhand der Hersteller- bzw. Spezifikationsunterlagen geprüfte
/// Geräteprofile.
pub fn factory_device_profiles() -> Vec<DeviceProfile> {
    vec![
        DeviceProfile::general_midi(),
        DeviceProfile::general_midi_drumkit(),
        DeviceProfile::roland_tr8(),
        DeviceProfile::roland_tr8s(),
        DeviceProfile::roland_tr06(),
        DeviceProfile::korg_volca_beats(),
        DeviceProfile::behringer_rd8(),
    ]
}

pub fn default_preset_path() -> PathBuf {
    default_autosave_path().with_file_name("presets.klaus58.json")
}

/// Lädt die Bibliothek; eine fehlende Datei ergibt eine leere Bibliothek.
pub fn load_presets(path: &Path) -> Result<PresetLibrary, String> {
    if !path.exists() {
        return Ok(PresetLibrary::default());
    }
    let json =
        fs::read_to_string(path).map_err(|error| format!("PRESETS NICHT LESBAR: {error}"))?;
    let mut library: PresetLibrary =
        serde_json::from_str(&json).map_err(|error| format!("PRESET-DATEI UNGÜLTIG: {error}"))?;
    library.format_version = PRESET_FORMAT_VERSION;
    Ok(library)
}

/// Schreibt erst eine temporäre Datei und ersetzt dann die alte.
pub fn save_presets(library: &PresetLibrary, path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("PRESET-ORDNER: {error}"))?;
    }
    let json = serde_json::to_string_pretty(library)
        .map_err(|error| format!("PRESETS NICHT SERIALISIERBAR: {error}"))?;
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, json).map_err(|error| format!("PRESETS NICHT GESPEICHERT: {error}"))?;
    fs::rename(&temporary, path).map_err(|error| format!("PRESETS NICHT GESPEICHERT: {error}"))
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::{
        ArpPreset, PresetLibrary, factory_arp_presets, factory_device_profiles, load_presets,
        normalize_name, save_presets,
    };
    use crate::model::{ArpMode, ArpeggiatorSettings, StepDivision};

    fn temp_path(name: &str) -> std::path::PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("Systemuhr")
            .as_nanos();
        std::env::temp_dir().join(format!("klaus58-{name}-{unique}.json"))
    }

    #[test]
    fn applying_a_preset_keeps_on_off_and_latch() {
        let mut settings = ArpeggiatorSettings {
            enabled: true,
            latch: true,
            ..ArpeggiatorSettings::default()
        };
        let preset = &factory_arp_presets()[2];
        preset.apply_to(&mut settings);
        assert!(settings.enabled && settings.latch);
        assert_eq!(settings.division, StepDivision::SixteenthTriplet);
        assert!(preset.matches(&settings));
        settings.ratchets = 4;
        assert!(!preset.matches(&settings));
    }

    #[test]
    fn factory_names_are_unique_and_normalized() {
        let names: Vec<String> = factory_arp_presets().into_iter().map(|p| p.name).collect();
        for name in &names {
            assert_eq!(&normalize_name(name), name);
        }
        let mut unique = names.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), names.len());
    }

    #[test]
    fn user_presets_are_stored_by_name_and_protect_factory_names() {
        let mut library = PresetLibrary::default();
        let mut settings = ArpeggiatorSettings {
            mode: ArpMode::Down,
            ..ArpeggiatorSettings::default()
        };
        let preset = ArpPreset::from_settings("  nacht  zug ", &settings);
        library.store_arp(preset).expect("speichern");
        assert_eq!(library.arp[0].name, "NACHT ZUG");

        settings.octaves = 3;
        library
            .store_arp(ArpPreset::from_settings("Nacht Zug", &settings))
            .expect("überschreiben");
        assert_eq!(library.arp.len(), 1);
        assert_eq!(library.arp[0].octaves, 3);

        assert!(
            library
                .store_arp(ArpPreset::from_settings("abstieg", &settings))
                .is_err()
        );
        assert!(
            library
                .store_arp(ArpPreset::from_settings("   ", &settings))
                .is_err()
        );
        assert_eq!(
            library.all_arp_presets().len(),
            factory_arp_presets().len() + 1
        );
        assert!(library.remove_arp("NACHT ZUG"));
        assert!(library.arp.is_empty());
    }

    #[test]
    fn device_profiles_are_normalized_stored_and_protected() {
        use crate::model::{DeviceProfile, DrumNote};
        let mut library = PresetLibrary::default();
        let profile = DeviceProfile {
            name: " meine  mpc ".to_owned(),
            drum_notes: vec![
                DrumNote::new(40, "snare"),
                DrumNote::new(36, "kick"),
                DrumNote::new(40, "doppelt"),
                DrumNote::new(44, " "),
            ],
        };
        let stored = library.store_device(&profile).expect("speichern");
        assert_eq!(stored.name, "MEINE MPC");
        let notes: Vec<(u8, &str)> = stored
            .drum_notes
            .iter()
            .map(|note| (note.pitch, note.label.as_str()))
            .collect();
        assert_eq!(notes, vec![(36, "KICK"), (40, "SNARE"), (44, "MIDI 44")]);

        let tr8 = DeviceProfile::roland_tr8();
        assert!(library.store_device(&tr8).is_err());
        assert!(library.store_device(&DeviceProfile::standard()).is_err());
        let empty = DeviceProfile {
            name: "LEER".to_owned(),
            drum_notes: Vec::new(),
        };
        assert!(library.store_device(&empty).is_err());
        assert_eq!(
            library.all_device_profiles().len(),
            factory_device_profiles().len() + 1
        );
        assert!(library.remove_device("MEINE MPC"));
    }

    #[test]
    fn library_round_trips_and_a_missing_file_is_empty() {
        let path = temp_path("presets");
        assert_eq!(
            load_presets(&path).expect("fehlt"),
            PresetLibrary::default()
        );

        let mut library = PresetLibrary::default();
        library
            .store_arp(ArpPreset::from_settings(
                "Puls",
                &ArpeggiatorSettings::default(),
            ))
            .expect("speichern");
        library
            .store_device(&crate::model::DeviceProfile {
                name: "Kiste".to_owned(),
                drum_notes: vec![crate::model::DrumNote::new(36, "BD")],
            })
            .expect("Profil");
        save_presets(&library, &path).expect("schreiben");
        assert_eq!(load_presets(&path).expect("lesen"), library);
        let _ = std::fs::remove_file(path);
    }
}
