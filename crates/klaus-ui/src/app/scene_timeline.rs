//! Fenster der Szenen-Timeline.

use super::*;

impl KlausApp {
    pub(super) fn scene_timeline_window(&mut self, ctx: &egui::Context) {
        if !self.scene_timeline_open {
            return;
        }
        let mut open = self.scene_timeline_open;
        let entries = self.project.scene_timeline.clone();
        let active_scene_id = self
            .project
            .active_scene
            .and_then(|index| self.project.scenes.get(index))
            .map(|scene| scene.id);
        let mut selected = self.selected_scene_timeline_entry;
        let mut add_scene = false;
        let mut play = false;
        let mut stop = false;
        let mut move_left = false;
        let mut move_right = false;
        let mut duplicate = false;
        let mut remove = false;
        let mut timeline_changed = false;

        egui::Window::new("SZENEN-TIMELINE")
            .open(&mut open)
            .default_width(900.0)
            .default_height(360.0)
            .resizable(true)
            .frame(egui::Frame::window(&ctx.global_style()).fill(Color32::from_rgb(8, 13, 17)))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.heading(RichText::new("SZENENFAHRPLAN").color(theme::CYAN));
                    ui.label(
                        RichText::new(format!(
                            "{} EINTRÄGE · {} TAKTE",
                            entries.len(),
                            self.project.scene_timeline_length_pulses() / 96
                        ))
                        .color(theme::MUTED),
                    );
                    if ui
                        .add_enabled(active_scene_id.is_some(), egui::Button::new("+ AKTIVE SZENE"))
                        .clicked()
                    {
                        add_scene = true;
                    }
                    if ui
                        .add_enabled(!entries.is_empty(), egui::Button::new("TIMELINE PLAY"))
                        .clicked()
                    {
                        play = true;
                    }
                    if ui
                        .add_enabled(
                            self.transport.scene_timeline_playback_active,
                            egui::Button::new("STOPP"),
                        )
                        .clicked()
                    {
                        stop = true;
                    }
                });
                ui.label(
                    RichText::new(
                        "Szenen werden von links nach rechts abgespielt; jeder Abschnitt hält die Szene für seine Taktlänge.",
                    )
                    .color(theme::MUTED),
                );
                ui.separator();

                egui::ScrollArea::horizontal()
                    .id_salt("scene_timeline_entries")
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            for (index, entry) in entries.iter().enumerate() {
                                let scene_name = self
                                    .project
                                    .scenes
                                    .iter()
                                    .find(|scene| scene.id == entry.scene_id)
                                    .map_or("UNBEKANNTE SZENE", |scene| scene.name.as_str());
                                let playing = self.transport.scene_timeline_playback_active
                                    && self.transport.scene_timeline_entry_index == index;
                                let label = format!(
                                    "{:02} · {}\n{} TAKTE{}",
                                    index + 1,
                                    scene_name,
                                    entry.bars,
                                    if playing { " · LÄUFT" } else { "" }
                                );
                                let response = ui.add_sized(
                                    [165.0, 70.0],
                                    egui::Button::new(label).fill(if playing {
                                        Color32::from_rgb(35, 95, 89)
                                    } else if selected == Some(index) {
                                        Color32::from_rgb(79, 54, 104)
                                    } else {
                                        theme::PANEL_RAISED
                                    }),
                                );
                                if response.clicked() {
                                    selected = Some(index);
                                }
                            }
                        });
                    });
                ui.separator();

                if let Some(index) = selected
                    && let Some(entry) = self.project.scene_timeline.get_mut(index)
                {
                    let scene_name = self
                        .project
                        .scenes
                        .iter()
                        .find(|scene| scene.id == entry.scene_id)
                        .map_or("UNBEKANNTE SZENE", |scene| scene.name.as_str());
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(scene_name).color(theme::CYAN).strong());
                        ui.label("TAKTE");
                        timeline_changed = ui
                            .add(egui::DragValue::new(&mut entry.bars).range(1..=256))
                            .changed();
                        if ui.button("NACH LINKS").clicked() {
                            move_left = true;
                        }
                        if ui.button("NACH RECHTS").clicked() {
                            move_right = true;
                        }
                        if ui.button("DUPLIZIEREN").clicked() {
                            duplicate = true;
                        }
                        if ui.button("LÖSCHEN").clicked() {
                            remove = true;
                        }
                    });
                } else {
                    ui.label(
                        RichText::new("EINEN ABSCHNITT AUSWÄHLEN ODER DIE AKTIVE SZENE HINZUFÜGEN")
                            .color(theme::MUTED),
                    );
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(&self.transport.scene_timeline_status)
                            .color(theme::MUTED)
                            .size(9.0),
                    );
                });
            });

        self.scene_timeline_open = open;
        self.selected_scene_timeline_entry = selected;
        if add_scene && let Some(scene_id) = active_scene_id {
            match self.project.add_scene_timeline_entry(scene_id) {
                Ok(index) => {
                    self.selected_scene_timeline_entry = Some(index);
                    self.transport.scene_timeline_status =
                        "SZENE ZUR TIMELINE HINZUGEFÜGT".to_owned();
                }
                Err(error) => {
                    self.transport.scene_timeline_status = format!("TIMELINE-FEHLER · {error}")
                }
            }
        }
        if let Some(index) = self.selected_scene_timeline_entry {
            if move_left && index > 0 {
                self.project.scene_timeline.swap(index, index - 1);
                self.selected_scene_timeline_entry = Some(index - 1);
                timeline_changed = true;
            } else if move_right && index + 1 < self.project.scene_timeline.len() {
                self.project.scene_timeline.swap(index, index + 1);
                self.selected_scene_timeline_entry = Some(index + 1);
                timeline_changed = true;
            } else if duplicate {
                match self.project.duplicate_scene_timeline_entry(index) {
                    Ok(copy) => self.selected_scene_timeline_entry = Some(copy),
                    Err(error) => {
                        self.transport.scene_timeline_status = format!("TIMELINE-FEHLER · {error}")
                    }
                }
                timeline_changed = true;
            } else if remove && index < self.project.scene_timeline.len() {
                self.project.scene_timeline.remove(index);
                self.selected_scene_timeline_entry = (!self.project.scene_timeline.is_empty())
                    .then_some(index.min(self.project.scene_timeline.len() - 1));
                timeline_changed = true;
            }
        }
        if timeline_changed && self.transport.scene_timeline_playback_active {
            self.stop_transport();
            self.transport.scene_timeline_status =
                "TIMELINE GEÄNDERT · WIEDERGABE GESTOPPT".to_owned();
        }
        if play {
            self.start_scene_timeline_playback();
        }
        if stop {
            self.stop_transport();
            self.transport.scene_timeline_status = "SZENEN-TIMELINE GESTOPPT".to_owned();
        }
    }
}
