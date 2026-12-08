//! Autosave, Undo/Redo, Öffnen und Speichern.

use super::*;

impl KlausApp {
    pub(super) fn autosave_if_needed(&mut self) {
        if !self.autosave_enabled {
            return;
        }
        if self.last_autosave.elapsed() < Duration::from_secs(5) {
            return;
        }
        self.last_autosave = Instant::now();
        self.project.sync_all_active_patterns();
        self.project.sync_active_performance_take();
        let Ok(json) = self.project.to_json() else {
            self.save_status = "AUTOSAVE-FEHLER · SERIALISIERUNG".to_owned();
            return;
        };
        if json == self.last_saved_json {
            return;
        }
        match save_project_atomic(&self.project, &self.autosave_path) {
            Ok(()) => {
                self.last_saved_json = json;
                self.save_status = "AUTOSAVE OK".to_owned();
            }
            Err(error) => self.save_status = format!("AUTOSAVE-FEHLER · {error}"),
        }
    }

    pub(super) fn capture_history_change(&mut self) {
        self.project.sync_all_active_patterns();
        self.project.sync_active_performance_take();
        if self.project.midi_clock_mode == MidiClockMode::Follower {
            self.history_project.bpm = self.project.bpm;
        }
        if self.project == self.history_project {
            return;
        }
        self.undo_stack.push(self.history_project.clone());
        if self.undo_stack.len() > 64 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
        self.history_project = self.project.clone();
    }

    pub(super) fn undo(&mut self) {
        self.capture_history_change();
        let Some(previous) = self.undo_stack.pop() else {
            self.save_status = "NICHTS RÜCKGÄNGIG ZU MACHEN".to_owned();
            return;
        };
        self.redo_stack.push(self.project.clone());
        self.project = previous;
        self.history_project = self.project.clone();
        self.transport.queued_scene = None;
        self.save_status = "RÜCKGÄNGIG".to_owned();
    }

    pub(super) fn redo(&mut self) {
        let Some(next) = self.redo_stack.pop() else {
            self.save_status = "NICHTS ZU WIEDERHOLEN".to_owned();
            return;
        };
        self.undo_stack.push(self.project.clone());
        self.project = next;
        self.history_project = self.project.clone();
        self.transport.queued_scene = None;
        self.save_status = "WIEDERHOLEN".to_owned();
    }

    pub(super) fn save_project_to(&mut self, path: PathBuf) {
        self.project.sync_all_active_patterns();
        self.project.sync_active_performance_take();
        match save_project_atomic(&self.project, &path) {
            Ok(()) => {
                let json = self.project.to_json().unwrap_or_default();
                self.last_saved_json = json.clone();
                self.file_saved_json = json;
                self.remember_project(&path);
                self.project_path = Some(path);
                self.save_status = "PROJEKT GESPEICHERT".to_owned();
            }
            Err(error) => self.save_status = format!("SPEICHERFEHLER · {error}"),
        }
    }

    pub(super) fn save_project(&mut self) {
        if let Some(path) = self.project_path.clone() {
            self.save_project_to(path);
        } else {
            self.save_project_as();
        }
    }

    pub(super) fn save_project_as(&mut self) {
        let folder = self.settings.projects_dir();
        let _ = std::fs::create_dir_all(&folder);
        if let Some(path) = rfd::FileDialog::new()
            .set_title("K.L.A.U.S.-Projekt speichern")
            .add_filter("K.L.A.U.S.-Projekt", &["klaus58", "json"])
            .set_directory(&folder)
            .set_file_name(project_file_name(&self.project.title))
            .save_file()
        {
            self.save_project_to(path);
        }
    }

    pub(super) fn open_project(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_title("K.L.A.U.S.-Projekt öffnen")
            .add_filter("K.L.A.U.S.-Projekt", &["klaus58", "json"])
            .set_directory(self.settings.projects_dir())
            .pick_file()
        else {
            return;
        };
        self.request_open(ProjectRequest::File(path));
    }

    /// Lädt ein Projekt von der Platte, ohne nach ungesicherten Änderungen zu
    /// fragen; das erledigt `request_open`.
    pub(super) fn open_project_path(&mut self, path: PathBuf) -> bool {
        match load_project(&path) {
            Ok(project) => {
                self.replace_project(project, Some(path.clone()));
                self.remember_project(&path);
                self.save_status = "PROJEKT GEÖFFNET".to_owned();
                true
            }
            Err(error) => {
                self.save_status = format!("ÖFFNUNGSFEHLER · {error}");
                false
            }
        }
    }

    pub(super) fn new_project(&mut self) {
        self.replace_project(Project::blank(), None);
        self.save_status = "NEUES PROJEKT".to_owned();
    }

    /// Tauscht das Projekt aus und setzt Transport, Auswahl und Verlauf zurück.
    fn replace_project(&mut self, project: Project, path: Option<PathBuf>) {
        self.transport.engine.stop();
        self.host.panic();
        self.project = project;
        self.project_path = path;
        self.selected_lane = self.selected_lane.min(self.project.lanes.len() - 1);
        self.selected_step = self.selected_step.min(STEPS_PER_LANE - 1);
        self.transport.queued_scene = None;
        self.transport.scene_timeline_playback_active = false;
        self.selected_scene_timeline_entry = None;
        self.transport.performance_capture_active = false;
        self.transport.performance_playback_active = false;
        self.transport.performance_playback_cursor = 0;
        self.transport.pulses = 0;
        self.transport.clock_accumulator = 0.0;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.history_project = self.project.clone();
        let json = self.project.to_json().unwrap_or_default();
        self.last_saved_json = json.clone();
        self.file_saved_json = json;
    }

    /// Wurde das Projekt seit dem letzten Speichern oder Öffnen verändert?
    pub(super) fn has_unsaved_changes(&mut self) -> bool {
        self.project.sync_all_active_patterns();
        self.project.sync_active_performance_take();
        self.project.to_json().unwrap_or_default() != self.file_saved_json
    }

    pub(super) fn remember_project(&mut self, path: &std::path::Path) {
        self.settings.remember(path);
        self.store_settings();
    }

    pub(super) fn store_settings(&mut self) {
        if let Err(error) = save_settings(&self.settings, &self.settings_path) {
            self.save_status = format!("EINSTELLUNGEN · {error}");
        }
    }
}

/// Dateiname aus dem Projekttitel: nur Buchstaben, Ziffern, Leerzeichen,
/// Binde- und Unterstriche, damit Windows und die Desktop-App ihn mögen.
pub(super) fn project_file_name(title: &str) -> String {
    let clean: String = title
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let stem = if clean.is_empty() {
        "Projekt".to_owned()
    } else {
        clean
    };
    format!("{stem}{PROJECT_EXTENSION}")
}
