//! Projektbibliothek: zuletzt geöffnete Projekte, Projektordner und die
//! Kurzinfos, die der Projektbrowser auf seinen Karten zeigt.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

use crate::model::Project;
use crate::persistence::default_autosave_path;

pub const RECENT_LIMIT: usize = 12;
/// Endung neuer Projektdateien. Windows ordnet Dateien nach dem Teil hinter
/// dem letzten Punkt zu; „.klaus58.json“ wäre für den Explorer also nur JSON.
pub const PROJECT_EXTENSION: &str = ".klaus58";
/// Endung älterer Projekte; sie werden weiterhin erkannt und geöffnet.
pub const LEGACY_PROJECT_EXTENSION: &str = ".klaus58.json";
/// Dateien neben dem Autosave, die keine Projekte sind.
const NOT_PROJECTS: [&str; 3] = [
    "autosave.klaus58.json",
    "presets.klaus58.json",
    "settings.klaus58.json",
];

fn show_browser_default() -> bool {
    true
}

pub const UI_ZOOM_MIN: f32 = 0.8;
pub const UI_ZOOM_MAX: f32 = 1.5;

fn ui_zoom_default() -> f32 {
    1.0
}

/// Rechnerweite Einstellungen, getrennt vom Projekt.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default)]
    pub recent: Vec<PathBuf>,
    /// Eigener Projektordner; `None` = Dokumente\KLAUS Sequencer 58.
    #[serde(default)]
    pub projects_dir: Option<PathBuf>,
    #[serde(default = "show_browser_default")]
    pub show_browser_on_start: bool,
    /// UI-Größe zusätzlich zur Windows-Skalierung, 0,8 bis 1,5.
    #[serde(default = "ui_zoom_default")]
    pub ui_zoom: f32,
    /// Projekt, mit dem ein frisch eingefügtes Plug-in startet; `None` = Demo-Szene.
    #[serde(default)]
    pub plugin_project: Option<PathBuf>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            recent: Vec::new(),
            projects_dir: None,
            show_browser_on_start: true,
            ui_zoom: ui_zoom_default(),
            plugin_project: None,
        }
    }
}

/// Windows unterscheidet bei Pfaden keine Groß- und Kleinschreibung.
fn same_path(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

impl AppSettings {
    /// Setzt ein Projekt an den Anfang der Liste, ohne Dubletten.
    pub fn remember(&mut self, path: &Path) {
        self.recent.retain(|entry| !same_path(entry, path));
        self.recent.insert(0, path.to_path_buf());
        self.recent.truncate(RECENT_LIMIT);
    }

    pub fn forget(&mut self, path: &Path) {
        self.recent.retain(|entry| !same_path(entry, path));
    }

    pub fn projects_dir(&self) -> PathBuf {
        self.projects_dir
            .clone()
            .unwrap_or_else(default_projects_dir)
    }
}

/// Dokumente\KLAUS Sequencer 58; folgt auch einem umgeleiteten
/// Dokumente-Ordner, etwa in OneDrive.
pub fn default_projects_dir() -> PathBuf {
    dirs::document_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(std::env::temp_dir)
        .join("KLAUS Sequencer 58")
}

pub fn default_settings_path() -> PathBuf {
    default_autosave_path().with_file_name("settings.klaus58.json")
}

/// Fehlende oder kaputte Einstellungen ergeben die Standardwerte; die
/// Einstellungen sollen den Start nie verhindern.
pub fn load_settings(path: &Path) -> AppSettings {
    fs::read_to_string(path)
        .ok()
        .and_then(|json| serde_json::from_str(&json).ok())
        .unwrap_or_default()
}

pub fn save_settings(settings: &AppSettings, path: &Path) -> Result<(), String> {
    let json = serde_json::to_string_pretty(settings)
        .map_err(|error| format!("Einstellungen nicht serialisierbar: {error}"))?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("Einstellungsordner nicht anlegbar: {error}"))?;
    }
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, json)
        .map_err(|error| format!("Einstellungen nicht schreibbar: {error}"))?;
    fs::rename(&temporary, path).map_err(|error| format!("Einstellungen nicht ersetzbar: {error}"))
}

pub fn is_project_file(path: &Path) -> bool {
    let Some(name) = path
        .file_name()
        .map(|name| name.to_string_lossy().to_lowercase())
    else {
        return false;
    };
    (name.ends_with(PROJECT_EXTENSION) || name.ends_with(LEGACY_PROJECT_EXTENSION))
        && !NOT_PROJECTS.contains(&name.as_str())
}

/// Kurzinfo eines Projekts für den Browser.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectCard {
    pub path: PathBuf,
    pub title: String,
    pub bpm: f32,
    pub scenes: usize,
    pub clips: usize,
    pub takes: usize,
    pub modified: Option<SystemTime>,
    /// Grund, warum die Datei nicht lesbar ist; dann sind die Zahlen leer.
    pub error: Option<String>,
}

impl ProjectCard {
    pub fn file_name(&self) -> String {
        self.path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
    }
}

pub fn read_card(path: &Path) -> ProjectCard {
    let modified = fs::metadata(path).and_then(|meta| meta.modified()).ok();
    let mut card = ProjectCard {
        path: path.to_path_buf(),
        title: String::new(),
        bpm: 0.0,
        scenes: 0,
        clips: 0,
        takes: 0,
        modified,
        error: None,
    };
    let project = fs::read_to_string(path)
        .map_err(|_| "NICHT GEFUNDEN".to_owned())
        .and_then(|json| Project::from_json(&json).map_err(|_| "UNLESBAR".to_owned()));
    match project {
        Ok(project) => {
            card.title = project.title;
            card.bpm = project.bpm;
            card.scenes = project.scenes.len();
            card.clips = project.song_clips.len();
            card.takes = project.performance_takes.len();
        }
        Err(error) => card.error = Some(error),
    }
    if card.title.trim().is_empty() {
        let name = card.file_name();
        card.title = name
            .strip_suffix(LEGACY_PROJECT_EXTENSION)
            .or_else(|| name.strip_suffix(PROJECT_EXTENSION))
            .unwrap_or(&name)
            .to_owned();
    }
    card
}

/// Alle Projekte im Ordner und eine Ebene darunter (etwa „Beispiele“),
/// neueste zuerst.
pub fn scan_projects(dir: &Path) -> Vec<ProjectCard> {
    let mut files = Vec::new();
    let visit = |dir: &Path, files: &mut Vec<PathBuf>, folders: &mut Vec<PathBuf>| {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if is_project_file(&path) {
                files.push(path);
            }
        }
    };
    let mut folders = Vec::new();
    visit(dir, &mut files, &mut folders);
    for folder in folders {
        visit(&folder, &mut files, &mut Vec::new());
    }
    let mut cards: Vec<ProjectCard> = files.iter().map(|path| read_card(path)).collect();
    cards.sort_by(|a, b| b.modified.cmp(&a.modified).then(a.title.cmp(&b.title)));
    cards
}

/// „vor 5 Min.“, „vor 3 Std.“, „gestern“, „vor 4 Tagen“, „vor 2 Wochen“.
pub fn age_label(now: SystemTime, modified: Option<SystemTime>) -> String {
    let Some(modified) = modified else {
        return String::new();
    };
    let age = now.duration_since(modified).unwrap_or(Duration::ZERO);
    let minutes = age.as_secs() / 60;
    let hours = minutes / 60;
    let days = hours / 24;
    match () {
        _ if minutes < 1 => "GERADE EBEN".to_owned(),
        _ if minutes < 60 => format!("VOR {minutes} MIN."),
        _ if hours < 24 => format!("VOR {hours} STD."),
        _ if days == 1 => "GESTERN".to_owned(),
        _ if days < 14 => format!("VOR {days} TAGEN"),
        _ if days < 70 => format!("VOR {} WOCHEN", days / 7),
        _ => format!("VOR {} MONATEN", days / 30),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AppSettings, RECENT_LIMIT, age_label, is_project_file, load_settings, read_card,
        save_settings, scan_projects,
    };
    use crate::model::Project;
    use crate::persistence::save_project_atomic;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, SystemTime};

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("klaus-library-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn recent_list_moves_to_front_without_duplicates_and_is_capped() {
        let mut settings = AppSettings::default();
        settings.remember(Path::new("C:/a.klaus58.json"));
        settings.remember(Path::new("C:/b.klaus58.json"));
        settings.remember(Path::new("c:/A.klaus58.json"));
        assert_eq!(
            settings.recent,
            vec![
                PathBuf::from("c:/A.klaus58.json"),
                PathBuf::from("C:/b.klaus58.json")
            ]
        );
        for index in 0..20 {
            settings.remember(Path::new(&format!("C:/{index}.klaus58.json")));
        }
        assert_eq!(settings.recent.len(), RECENT_LIMIT);
        settings.forget(Path::new("C:/19.klaus58.json"));
        assert_eq!(settings.recent[0], PathBuf::from("C:/18.klaus58.json"));
    }

    #[test]
    fn settings_round_trip_and_survive_garbage() {
        let dir = temp_dir("settings");
        let path = dir.join("settings.klaus58.json");
        assert_eq!(load_settings(&path), AppSettings::default());
        let mut settings = AppSettings::default();
        settings.remember(Path::new("C:/song.klaus58.json"));
        settings.show_browser_on_start = false;
        save_settings(&settings, &path).unwrap();
        assert_eq!(load_settings(&path), settings);
        std::fs::write(&path, "{kaputt").unwrap();
        assert_eq!(load_settings(&path), AppSettings::default());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn only_project_files_count() {
        assert!(is_project_file(Path::new("D:/Musik/Night Drive.klaus58")));
        assert!(is_project_file(Path::new("D:/Musik/Alt.klaus58.json")));
        assert!(is_project_file(Path::new("song.KLAUS58.JSON")));
        assert!(!is_project_file(Path::new("autosave.klaus58.json")));
        assert!(!is_project_file(Path::new("presets.klaus58.json")));
        assert!(!is_project_file(Path::new("song.json")));
    }

    #[test]
    fn scanning_reads_cards_one_level_deep_and_flags_broken_files() {
        let dir = temp_dir("scan");
        let mut project = Project::demo();
        project.title = "Kosmos".to_owned();
        save_project_atomic(&project, &dir.join("kosmos.klaus58")).unwrap();
        std::fs::create_dir_all(dir.join("Beispiele")).unwrap();
        save_project_atomic(&Project::blank(), &dir.join("Beispiele/leer.klaus58.json")).unwrap();
        std::fs::write(dir.join("kaputt.klaus58.json"), "nope").unwrap();
        std::fs::write(dir.join("notiz.txt"), "nope").unwrap();

        let cards = scan_projects(&dir);
        assert_eq!(cards.len(), 3);
        let kosmos = cards.iter().find(|card| card.title == "Kosmos").unwrap();
        assert_eq!(kosmos.scenes, project.scenes.len());
        assert!((kosmos.bpm - project.bpm).abs() < f32::EPSILON);
        let broken = cards.iter().find(|card| card.title == "kaputt").unwrap();
        assert_eq!(broken.error.as_deref(), Some("UNLESBAR"));
        assert_eq!(
            read_card(&dir.join("fehlt.klaus58.json")).error.as_deref(),
            Some("NICHT GEFUNDEN")
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn ages_read_like_a_person_would_say_them() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(10_000_000);
        let ago = |seconds: u64| Some(now - Duration::from_secs(seconds));
        assert_eq!(age_label(now, ago(20)), "GERADE EBEN");
        assert_eq!(age_label(now, ago(5 * 60)), "VOR 5 MIN.");
        assert_eq!(age_label(now, ago(3 * 3600)), "VOR 3 STD.");
        assert_eq!(age_label(now, ago(30 * 3600)), "GESTERN");
        assert_eq!(age_label(now, ago(4 * 86_400)), "VOR 4 TAGEN");
        assert_eq!(age_label(now, ago(21 * 86_400)), "VOR 3 WOCHEN");
        assert_eq!(age_label(now, None), "");
    }

    #[test]
    fn blank_projects_have_no_notes_but_valid_scenes() {
        let project = Project::blank();
        assert!(project.validate_chains().is_ok());
        assert!(!project.scenes.is_empty());
        assert!(
            project
                .lanes
                .iter()
                .all(|lane| lane.steps.iter().all(|step| step.notes.is_empty()))
        );
        assert!(project.song_clips.is_empty());
    }
}
