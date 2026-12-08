//! Projektbrowser: zuletzt geöffnete Projekte, Projektordner, neues Projekt.
//! Erscheint auf Wunsch beim Start und jederzeit über PROJEKTE.

use std::time::SystemTime;

use super::*;
use crate::library::{age_label, read_card, scan_projects};

/// Was nach der Frage nach ungesicherten Änderungen geöffnet wird.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ProjectRequest {
    File(PathBuf),
    New,
}

const CARD_SIZE: egui::Vec2 = egui::vec2(230.0, 92.0);

enum BrowserAction {
    Request(ProjectRequest),
    OpenDialog,
    Forget(PathBuf),
    ChangeFolder,
    DefaultFolder,
    Refresh,
    SaveThenContinue,
    DiscardThenContinue,
    CancelPending,
}

impl KlausApp {
    /// Startverhalten aus `main`: eine übergebene Projektdatei öffnen (etwa
    /// per Doppelklick im Explorer), sonst auf Wunsch den Browser zeigen.
    pub fn open_at_start(&mut self, path: Option<PathBuf>) {
        match path {
            Some(path) => {
                if self.open_project_path(path) {
                    self.about_open = false;
                }
            }
            None if self.settings.show_browser_on_start => {
                self.about_open = false;
                self.open_project_browser();
            }
            None => {}
        }
    }

    pub(super) fn open_project_browser(&mut self) {
        self.refresh_project_cards();
        self.project_browser_open = true;
    }

    pub(super) fn refresh_project_cards(&mut self) {
        self.recent_cards = self
            .settings
            .recent
            .iter()
            .map(|path| read_card(path))
            .collect();
        self.folder_cards = scan_projects(&self.settings.projects_dir());
    }

    /// Öffnet ein Projekt oder ein neues, fragt aber vorher, wenn das
    /// aktuelle ungesicherte Änderungen hat.
    pub(super) fn request_open(&mut self, request: ProjectRequest) {
        if let ProjectRequest::File(path) = &request
            && self.project_path.as_ref() == Some(path)
            && !self.has_unsaved_changes()
        {
            self.project_browser_open = false;
            return;
        }
        if self.has_unsaved_changes() {
            self.pending_request = Some(request);
            self.project_browser_open = true;
            return;
        }
        self.fulfil(request);
    }

    fn fulfil(&mut self, request: ProjectRequest) {
        self.pending_request = None;
        let done = match request {
            ProjectRequest::File(path) => self.open_project_path(path),
            ProjectRequest::New => {
                self.new_project();
                true
            }
        };
        if done {
            self.project_browser_open = false;
        }
        self.refresh_project_cards();
    }

    pub(super) fn project_browser_window(&mut self, ctx: &egui::Context) {
        if !self.project_browser_open {
            return;
        }
        let mut open = true;
        let mut action = None;
        let mut show_on_start = self.settings.show_browser_on_start;
        let folder = self.settings.projects_dir();
        let custom_folder = self.settings.projects_dir.is_some();
        let current = self.project_path.clone();
        let pending = self.pending_request.clone();
        let now = SystemTime::now();

        egui::Window::new("PROJEKTE")
            .open(&mut open)
            .default_width(780.0)
            .default_height(560.0)
            .resizable(true)
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .frame(egui::Frame::window(&ctx.global_style()).fill(Color32::from_rgb(10, 15, 18)))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let big = |label: &str, color: Color32| {
                        egui::Button::new(RichText::new(label).color(color).strong())
                            .min_size(egui::vec2(0.0, 40.0))
                    };
                    if ui.add(big("NEUES PROJEKT", theme::ACID)).clicked() {
                        action = Some(BrowserAction::Request(ProjectRequest::New));
                    }
                    if ui.add(big("DATEI ÖFFNEN …", theme::CYAN)).clicked() {
                        action = Some(BrowserAction::OpenDialog);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.checkbox(&mut show_on_start, "BEIM START ZEIGEN");
                    });
                });

                if let Some(request) = &pending {
                    let target = match request {
                        ProjectRequest::File(path) => path
                            .file_name()
                            .map_or_else(String::new, |name| name.to_string_lossy().into_owned()),
                        ProjectRequest::New => "ein neues Projekt".to_owned(),
                    };
                    egui::Frame::new()
                        .fill(Color32::from_rgb(40, 26, 18))
                        .stroke(Stroke::new(1.0_f32, theme::ORANGE))
                        .corner_radius(6.0)
                        .inner_margin(egui::Margin::same(10))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(format!(
                                    "„{}“ hat ungesicherte Änderungen. Was passiert damit, bevor {target} öffnet?",
                                    self.project.title
                                ))
                                .color(theme::ORANGE),
                            );
                            ui.horizontal_wrapped(|ui| {
                                let tall = |label: &str| {
                                    egui::Button::new(label).min_size(egui::vec2(0.0, 36.0))
                                };
                                if ui.add(tall("SPEICHERN, DANN ÖFFNEN")).clicked() {
                                    action = Some(BrowserAction::SaveThenContinue);
                                }
                                if ui.add(tall("VERWERFEN UND ÖFFNEN")).clicked() {
                                    action = Some(BrowserAction::DiscardThenContinue);
                                }
                                if ui.add(tall("ABBRECHEN")).clicked() {
                                    action = Some(BrowserAction::CancelPending);
                                }
                            });
                        });
                }

                egui::ScrollArea::vertical()
                    .id_salt("project_browser_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.add_space(6.0);
                        ui.label(RichText::new("ZULETZT GEÖFFNET").color(theme::CYAN).strong());
                        if self.recent_cards.is_empty() {
                            ui.label(
                                RichText::new("Noch nichts. Geöffnete und gespeicherte Projekte erscheinen hier.")
                                    .color(theme::MUTED),
                            );
                        }
                        ui.horizontal_wrapped(|ui| {
                            for card in &self.recent_cards {
                                if let Some(hit) = project_card(ui, card, current.as_deref(), now, true) {
                                    action = Some(hit);
                                }
                            }
                        });
                        ui.add_space(10.0);
                        ui.separator();
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new("PROJEKTORDNER").color(theme::CYAN).strong());
                            ui.label(
                                RichText::new(folder.display().to_string())
                                    .color(theme::MUTED)
                                    .size(10.0),
                            );
                        });
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("ÄNDERN …").clicked() {
                                action = Some(BrowserAction::ChangeFolder);
                            }
                            if ui
                                .add_enabled(custom_folder, egui::Button::new("STANDARD"))
                                .on_hover_text("Dokumente\\KLAUS Sequencer 58")
                                .clicked()
                            {
                                action = Some(BrowserAction::DefaultFolder);
                            }
                            if ui.button("AKTUALISIEREN").clicked() {
                                action = Some(BrowserAction::Refresh);
                            }
                        });
                        if self.folder_cards.is_empty() {
                            ui.label(
                                RichText::new(
                                    "Hier liegt noch nichts. SPEICHERN UNTER legt neue Projekte in diesem Ordner ab.",
                                )
                                .color(theme::MUTED),
                            );
                        }
                        ui.horizontal_wrapped(|ui| {
                            for card in &self.folder_cards {
                                if let Some(hit) = project_card(ui, card, current.as_deref(), now, false) {
                                    action = Some(hit);
                                }
                            }
                        });
                    });
            });

        if show_on_start != self.settings.show_browser_on_start {
            self.settings.show_browser_on_start = show_on_start;
            self.store_settings();
        }
        if !open {
            self.project_browser_open = false;
            self.pending_request = None;
        }
        match action {
            Some(BrowserAction::Request(request)) => self.request_open(request),
            Some(BrowserAction::OpenDialog) => self.open_project(),
            Some(BrowserAction::Forget(path)) => {
                self.settings.forget(&path);
                self.store_settings();
                self.refresh_project_cards();
            }
            Some(BrowserAction::ChangeFolder) => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_title("Projektordner wählen")
                    .set_directory(&folder)
                    .pick_folder()
                {
                    self.settings.projects_dir = Some(path);
                    self.store_settings();
                    self.refresh_project_cards();
                }
            }
            Some(BrowserAction::DefaultFolder) => {
                self.settings.projects_dir = None;
                self.store_settings();
                self.refresh_project_cards();
            }
            Some(BrowserAction::Refresh) => self.refresh_project_cards(),
            Some(BrowserAction::SaveThenContinue) => {
                self.save_project();
                if !self.has_unsaved_changes()
                    && let Some(request) = self.pending_request.take()
                {
                    self.fulfil(request);
                }
            }
            Some(BrowserAction::DiscardThenContinue) => {
                if let Some(request) = self.pending_request.take() {
                    self.fulfil(request);
                }
            }
            Some(BrowserAction::CancelPending) => self.pending_request = None,
            None => {}
        }
    }
}

/// Zeichnet eine Projektkarte; liefert die Aktion, wenn sie angetippt wurde.
fn project_card(
    ui: &mut egui::Ui,
    card: &ProjectCard,
    current: Option<&std::path::Path>,
    now: SystemTime,
    forgettable: bool,
) -> Option<BrowserAction> {
    let (rect, response) = ui.allocate_exact_size(CARD_SIZE, Sense::click());
    let is_current = current.is_some_and(|path| path == card.path);
    let broken = card.error.is_some();
    let fill = if response.hovered() && !broken {
        theme::PANEL_RAISED
    } else {
        theme::PANEL
    };
    let stroke = if is_current {
        Stroke::new(2.0_f32, theme::CYAN)
    } else {
        Stroke::new(1.0_f32, Color32::from_rgb(56, 70, 75))
    };
    let painter = ui.painter_at(rect);
    painter.rect(rect, 6.0, fill, stroke, egui::StrokeKind::Inside);
    let left = rect.left() + 10.0;
    let title_color = if broken { theme::MUTED } else { Color32::WHITE };
    painter.text(
        egui::pos2(left, rect.top() + 10.0),
        egui::Align2::LEFT_TOP,
        &card.title,
        egui::FontId::proportional(15.0),
        title_color,
    );
    let details = match &card.error {
        Some(error) => error.clone(),
        None => format!(
            "{:.0} BPM · {} SZENEN · {} CLIPS",
            card.bpm, card.scenes, card.clips
        ),
    };
    painter.text(
        egui::pos2(left, rect.top() + 38.0),
        egui::Align2::LEFT_TOP,
        details,
        egui::FontId::proportional(11.0),
        if broken { theme::DANGER } else { theme::ACID },
    );
    let mut footer = card.file_name();
    let age = age_label(now, card.modified);
    if !age.is_empty() {
        footer = format!("{footer} · {age}");
    }
    if is_current {
        footer = format!("GEÖFFNET · {footer}");
    }
    painter.text(
        egui::pos2(left, rect.bottom() - 10.0),
        egui::Align2::LEFT_BOTTOM,
        footer,
        egui::FontId::proportional(10.0),
        theme::MUTED,
    );

    if forgettable {
        let close = egui::Rect::from_min_size(
            egui::pos2(rect.right() - 30.0, rect.top() + 4.0),
            egui::vec2(26.0, 26.0),
        );
        let close_response = ui
            .interact(
                close,
                ui.scope_id().with(("forget_recent", &card.path)),
                Sense::click(),
            )
            .on_hover_text("Aus der Liste entfernen; die Datei bleibt");
        painter.text(
            close.center(),
            egui::Align2::CENTER_CENTER,
            "x",
            egui::FontId::proportional(13.0),
            if close_response.hovered() {
                theme::DANGER
            } else {
                theme::MUTED
            },
        );
        if close_response.clicked() {
            return Some(BrowserAction::Forget(card.path.clone()));
        }
    }
    let response = response.on_hover_text(card.path.display().to_string());
    (response.clicked() && !broken)
        .then(|| BrowserAction::Request(ProjectRequest::File(card.path.clone())))
}
