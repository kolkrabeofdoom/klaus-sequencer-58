//! Das Projekt im DAW-Projekt.
//!
//! Die DAW speichert den Zustand des Plug-ins als Text in ihrem Projekt.
//! [`ProjectStore`] hält dafür das Projekt-JSON. Lädt die DAW einen Zustand,
//! baut der Store auf dem Hauptthread einen fertigen [`Player`] und legt ihn
//! bereit; der Audio-Thread holt ihn beim nächsten Block ab, ohne zu warten
//! und ohne Speicher anzufordern. Den alten Player gibt er zum Aufräumen
//! zurück, damit auch das Freigeben nicht im Audio-Thread passiert.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, RwLock};

use klaus_core::library::{default_settings_path, load_settings};
use klaus_core::model::Project;
use klaus_core::persistence::{load_project, project_from_json};
use nice_plug::params::persist::PersistentField;

use crate::player::Player;

#[derive(Default)]
struct Inner {
    json: RwLock<String>,
    /// Zählt, wie oft die DAW einen Zustand geladen hat; ein offenes Fenster
    /// erkennt daran, dass es das Projekt neu einlesen muss.
    generation: AtomicU64,
    pending: Mutex<Option<Box<Player>>>,
    retired: Mutex<Option<Box<Player>>>,
}

/// Teilbarer Griff auf das gespeicherte Projekt; Klone zeigen auf denselben Inhalt.
#[derive(Clone, Default)]
pub struct ProjectStore {
    inner: Arc<Inner>,
}

impl ProjectStore {
    /// Merkt sich das Startprojekt, ohne einen Player bereitzulegen: Den
    /// baut das Plug-in beim Start selbst.
    pub fn with_project(project: &Project) -> Self {
        let store = Self::default();
        *store
            .inner
            .json
            .write()
            .unwrap_or_else(PoisonError::into_inner) = project.to_json().unwrap_or_default();
        store
    }

    /// Für den Audio-Thread: ein neu geladener Player, falls einer wartet.
    /// Kommt der Hauptthread gerade dazwischen, klappt es beim nächsten Block.
    pub fn take_pending(&self) -> Option<Box<Player>> {
        self.inner.pending.try_lock().ok()?.take()
    }

    /// Für den Audio-Thread: Gibt den abgelösten Player zum Aufräumen ab.
    /// Ist der Platz gerade belegt, wird er notfalls doch hier freigegeben.
    pub fn retire(&self, player: Box<Player>) {
        if let Ok(mut retired) = self.inner.retired.try_lock() {
            *retired = Some(player);
        }
    }

    pub fn generation(&self) -> u64 {
        self.inner.generation.load(Ordering::Acquire)
    }

    /// Neuer Stand aus der Oberfläche, damit die DAW ihn beim Speichern
    /// bekommt. Der Audio-Thread hat ihn schon auf anderem Weg.
    pub fn update_json(&self, json: String) {
        *self
            .inner
            .json
            .write()
            .unwrap_or_else(PoisonError::into_inner) = json;
    }

    /// Das gespeicherte Projekt-JSON.
    pub fn json(&self) -> String {
        self.inner
            .json
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl PersistentField<'_, String> for ProjectStore {
    /// Läuft auf dem Hauptthread, wenn die DAW einen gespeicherten Zustand lädt.
    fn set(&self, json: String) {
        // Den beim letzten Wechsel abgelösten Player hier freigeben.
        drop(
            self.inner
                .retired
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take(),
        );
        // Ein kaputter Zustand ersetzt das laufende Projekt nicht.
        if let Ok(project) = project_from_json(&json) {
            *self
                .inner
                .pending
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(Box::new(Player::new(project)));
            *self
                .inner
                .json
                .write()
                .unwrap_or_else(PoisonError::into_inner) = json;
            self.inner.generation.fetch_add(1, Ordering::AcqRel);
        }
    }

    fn map<F, R>(&self, f: F) -> R
    where
        F: Fn(&String) -> R,
    {
        f(&self
            .inner
            .json
            .read()
            .unwrap_or_else(PoisonError::into_inner))
    }
}

/// Das Projekt, mit dem ein frisch eingefügtes Plug-in startet: das in der
/// Standalone-App als Plug-in-Projekt gewählte, sonst die Demo-Szene.
pub fn start_project() -> Project {
    let settings = load_settings(&default_settings_path());
    settings
        .plugin_project
        .and_then(|path| load_project(&path).ok())
        .unwrap_or_else(crate::demo_project)
}
