//! Geteiltes und großes Piano-Roll.

use super::labels::*;
use super::*;

/// Höhe einer Notenzeile. Entspricht der Touch-Zielgröße des Themes; kleinere
/// Werte würden vom Theme ohnehin auf 44 px vergrößert und die Zeile verschieben.
const NOTE_ROW_HEIGHT: f32 = 44.0;
/// Größter Zoom der Notenzeilen per Spreizgeste.
const PIANO_ROW_ZOOM_MAX: f32 = 2.0;

impl KlausApp {
    pub(super) fn piano_roll(&mut self, root: &mut egui::Ui) -> (f32, f32) {
        let ctx = &root.ctx().clone();
        let collapsed = *self
            .piano_roll_collapsed
            .get_or_insert_with(|| ctx.content_rect().height() < PIANO_ROLL_COLLAPSE_HEIGHT);
        let available = root.available_rect_before_wrap().height();
        let max_height = (available - MATRIX_MIN_HEIGHT).max(PIANO_ROLL_MIN_HEIGHT);
        let default_height = (available - MATRIX_COMFORT_HEIGHT)
            .min(PIANO_ROLL_DEFAULT_HEIGHT)
            .clamp(PIANO_ROLL_MIN_HEIGHT, max_height);
        let frame = egui::Frame::new()
            .fill(Color32::from_rgb(11, 15, 17))
            .inner_margin(if collapsed {
                egui::Margin::symmetric(10, 6)
            } else {
                egui::Margin::same(10)
            });
        // Eingeklappt ist es ein eigenes, festes Panel, damit die gemerkte
        // Höhe des ausgeklappten Panels erhalten bleibt.
        let panel = if collapsed {
            egui::Panel::bottom("piano_roll_collapsed")
                .exact_size(PIANO_ROLL_COLLAPSED_HEIGHT)
                .resizable(false)
                .frame(frame)
        } else {
            egui::Panel::bottom("piano_roll")
                .default_size(default_height)
                .min_size(PIANO_ROLL_MIN_HEIGHT)
                .max_size(max_height)
                .resizable(true)
                .frame(frame)
        };
        let shown = panel.show(root, |ui| {
            let lane_kind = self.project.lanes[self.selected_lane].kind;
            let scale_text = format!(
                "{} {} · SCALE FOLD",
                root_name(self.project.generation_plan.root),
                scale_label(self.project.generation_plan.scale)
            );
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(if lane_kind == LaneKind::Drums {
                        "DRUM PIANO ROLL"
                    } else {
                        "PIANO ROLL"
                    })
                    .strong(),
                );
                ui.label(RichText::new(scale_text).color(theme::MUTED));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("GROSS ÖFFNEN").clicked() {
                        self.piano_roll_window_open = true;
                    }
                    let toggle = if collapsed {
                        "AUSKLAPPEN"
                    } else {
                        "EINKLAPPEN"
                    };
                    if ui
                        .button(toggle)
                        .on_hover_text("Mehr Platz für die Matrix")
                        .clicked()
                    {
                        self.piano_roll_collapsed = Some(!collapsed);
                    }
                });
            });
            if collapsed {
                return 0.0;
            }
            ui.separator();
            self.piano_roll_grid(ui, "piano_roll_panel_rows")
        });
        (shown.response.rect.height(), shown.inner)
    }

    pub(super) fn piano_roll_grid(&mut self, ui: &mut egui::Ui, scroll_id: &'static str) -> f32 {
        let lane_kind = self.project.lanes[self.selected_lane].kind;
        let generator_config = &self.project.generation_plan.lane_configs[self.selected_lane];
        let rows: Vec<(u8, String)> = if lane_kind == LaneKind::Drums {
            self.drum_rows()
        } else {
            let note_minimum = self.project.lanes[self.selected_lane]
                .steps
                .iter()
                .flat_map(|step| step.notes.iter().map(|note| note.pitch))
                .min();
            let note_maximum = self.project.lanes[self.selected_lane]
                .steps
                .iter()
                .flat_map(|step| step.notes.iter().map(|note| note.pitch))
                .max();
            let (minimum, desired_maximum) = match (note_minimum, note_maximum) {
                (Some(minimum), Some(maximum)) => {
                    (minimum.saturating_sub(2), maximum.saturating_add(2))
                }
                _ => (generator_config.min_pitch, generator_config.max_pitch),
            };
            let minimum = minimum.min(116);
            let maximum = desired_maximum
                .max(minimum.saturating_add(11))
                .min(minimum.saturating_add(23))
                .min(127);
            let row_count = usize::from(maximum.saturating_sub(minimum) + 1).max(12);
            (0..row_count)
                .map(|row| {
                    let pitch = minimum.saturating_add(row as u8).min(127);
                    (pitch, note_name(pitch, lane_kind))
                })
                .collect()
        };
        // Drum-Namen wie „OH · OPEN HH“ brauchen eine breitere Namensspalte.
        let label_width = if lane_kind == LaneKind::Drums {
            118.0
        } else {
            62.0
        };
        let cell_width = ((ui.available_width() - label_width - 10.0) / STEPS_PER_LANE as f32
            - 3.0)
            .clamp(22.0, 44.0);
        let selection = self.step_selection();
        self.piano_roll_toolbar(ui, lane_kind, selection);
        ui.horizontal(|ui| {
            ui.add_sized(
                [label_width, 28.0],
                egui::Label::new(RichText::new("AUSWAHL").color(theme::MUTED).size(9.0)),
            );
            let extend_by_modifier = ui.input(|input| input.modifiers.shift);
            for step_index in 0..STEPS_PER_LANE {
                let in_selection = selection.contains(step_index);
                let response = ui.add_sized(
                    [cell_width, 28.0],
                    egui::Button::new(
                        RichText::new(format!("{}", step_index + 1))
                            .size(10.0)
                            .color(if in_selection {
                                Color32::BLACK
                            } else {
                                theme::MUTED
                            }),
                    )
                    .fill(if in_selection {
                        theme::ACID
                    } else {
                        Color32::from_rgb(20, 27, 30)
                    }),
                );
                if response.clicked() {
                    self.select_step(step_index, self.range_select || extend_by_modifier);
                }
                // Rechtsklick oder langes Drücken erweitert die Auswahl bis
                // hierher, auch ohne Umschalttaste oder BEREICH.
                if response.secondary_clicked() {
                    self.select_step(step_index, true);
                }
            }
        });
        let row_height = NOTE_ROW_HEIGHT * self.piano_row_zoom;
        let rows = egui::ScrollArea::vertical()
            .id_salt(scroll_id)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (pitch, row_label) in rows.iter().rev() {
                    let pitch = *pitch;
                    ui.horizontal(|ui| {
                        ui.add_sized(
                            [label_width, row_height],
                            egui::Label::new(
                                RichText::new(row_label).color(theme::MUTED).size(11.0),
                            ),
                        );
                        for step_index in 0..STEPS_PER_LANE {
                            let has_note = self.project.lanes[self.selected_lane].steps[step_index]
                                .notes
                                .iter()
                                .any(|note| note.pitch == pitch);
                            let selected = selection.contains(step_index);
                            let fill = if has_note {
                                theme::lane_color(self.selected_lane)
                            } else if selected {
                                Color32::from_rgb(38, 49, 53)
                            } else {
                                Color32::from_rgb(20, 27, 30)
                            };
                            let response = ui.add_sized(
                                [cell_width, row_height],
                                egui::Button::new("").fill(fill).stroke(if selected {
                                    Stroke::new(1.0_f32, Color32::WHITE)
                                } else {
                                    Stroke::new(1.0_f32, Color32::from_rgb(46, 57, 62))
                                }),
                            );
                            if response.clicked() {
                                let extend = ui.input(|input| input.modifiers.shift);
                                self.select_step(step_index, extend);
                                self.project.lanes[self.selected_lane].steps[step_index]
                                    .toggle_note(pitch);
                            }
                        }
                    });
                }
            });
        // Spreizen vergrößert die Notenzeilen für dicke Finger; kleiner als
        // die Touch-Mindestgröße werden sie nicht.
        let pinch = ui.input(|input| input.zoom_delta());
        if ui.rect_contains_pointer(rows.inner_rect) && (pinch - 1.0).abs() > 0.001 {
            self.piano_row_zoom = (self.piano_row_zoom * pinch).clamp(1.0, PIANO_ROW_ZOOM_MAX);
        }
        rows.inner_rect.height()
    }

    /// Zeilen des Drum-Piano-Rolls: die Belegung des Geräteprofils der Kette,
    /// ergänzt um alle Noten, die in der Reihe vorkommen, aber nicht im Profil
    /// stehen. So bleibt keine gespielte Note unsichtbar.
    pub(super) fn drum_rows(&self) -> Vec<(u8, String)> {
        let profile = self
            .selected_chain_index()
            .and_then(|index| self.project.chains[index].device_profile.clone())
            .unwrap_or_else(DeviceProfile::standard);
        let mut rows: BTreeMap<u8, String> = profile
            .drum_notes
            .iter()
            .map(|note| (note.pitch, note.label.clone()))
            .collect();
        for pitch in self.project.lanes[self.selected_lane]
            .steps
            .iter()
            .flat_map(|step| step.notes.iter().map(|note| note.pitch))
        {
            rows.entry(pitch).or_insert_with(|| format!("MIDI {pitch}"));
        }
        rows.into_iter().collect()
    }

    /// Aktuelle Auswahl der gewählten Reihe: vom Anker bis zum gewählten Step.
    pub(super) fn step_selection(&self) -> StepRange {
        match self.selection_anchor {
            Some(anchor) => StepRange::between(anchor, self.selected_step),
            None => StepRange::single(self.selected_step),
        }
    }

    /// Wählt einen Step; mit `extend` wächst die Auswahl vom bisherigen Anker aus.
    pub(super) fn select_step(&mut self, step_index: usize, extend: bool) {
        if extend {
            if self.selection_anchor.is_none() {
                self.selection_anchor = Some(self.selected_step);
            }
        } else {
            self.selection_anchor = None;
        }
        self.selected_step = step_index.min(STEPS_PER_LANE - 1);
    }

    fn piano_roll_toolbar(&mut self, ui: &mut egui::Ui, lane_kind: LaneKind, selection: StepRange) {
        let has_clipboard = self.step_clipboard.is_some();
        ui.horizontal_wrapped(|ui| {
            if touch_choice(ui, self.range_select, "BEREICH").clicked() {
                self.range_select = !self.range_select;
            }
            ui.label(RichText::new(selection.label()).color(theme::ACID).strong());
            let button = |ui: &mut egui::Ui, label: &str, enabled: bool| {
                ui.add_enabled(
                    enabled,
                    egui::Button::new(RichText::new(label).size(11.0))
                        .min_size(egui::vec2(0.0, 32.0)),
                )
                .clicked()
            };
            if button(ui, "KOPIEREN", true) {
                self.copy_step_selection();
            }
            if button(ui, "AUSSCHNEIDEN", true) {
                self.cut_step_selection();
            }
            if button(ui, "EINFÜGEN", has_clipboard) {
                self.paste_steps();
            }
            if button(ui, "LEEREN", true) {
                self.clear_step_selection();
            }
            if lane_kind == LaneKind::Melody {
                for (label, semitones) in [("-12", -12), ("-1", -1), ("+1", 1), ("+12", 12)] {
                    if button(ui, label, true) {
                        self.transpose_step_selection(semitones);
                    }
                }
            }
            if !self.piano_roll_status.is_empty() {
                ui.label(
                    RichText::new(&self.piano_roll_status)
                        .color(theme::MUTED)
                        .size(10.0),
                );
            }
        });
    }

    pub(super) fn copy_step_selection(&mut self) -> Option<StepClipboard> {
        let selection = self.step_selection();
        let lane = &self.project.lanes[self.selected_lane];
        let clipboard = step_edit::copy(&lane.steps, selection, lane.kind);
        self.piano_roll_status = format!("{} KOPIERT", selection.label());
        self.step_clipboard = Some(clipboard.clone());
        Some(clipboard)
    }

    pub(super) fn cut_step_selection(&mut self) {
        let selection = self.step_selection();
        self.copy_step_selection();
        step_edit::clear(&mut self.project.lanes[self.selected_lane].steps, selection);
        self.piano_roll_status = format!("{} AUSGESCHNITTEN", selection.label());
    }

    pub(super) fn paste_steps(&mut self) {
        let Some(clipboard) = self.step_clipboard.clone() else {
            self.piano_roll_status = "ZWISCHENABLAGE LEER".to_owned();
            return;
        };
        let at = self.step_selection().start;
        let lane = &mut self.project.lanes[self.selected_lane];
        match step_edit::paste(&mut lane.steps, at, &clipboard, lane.kind) {
            Ok(range) => {
                self.selection_anchor = Some(range.start);
                self.selected_step = range.end;
                self.piano_roll_status = format!("{} EINGEFÜGT", range.label());
            }
            Err(error) => self.piano_roll_status = error,
        }
    }

    pub(super) fn clear_step_selection(&mut self) {
        let selection = self.step_selection();
        step_edit::clear(&mut self.project.lanes[self.selected_lane].steps, selection);
        self.piano_roll_status = format!("{} GELEERT", selection.label());
    }

    pub(super) fn transpose_step_selection(&mut self, semitones: i16) {
        let selection = self.step_selection();
        match step_edit::transpose(
            &mut self.project.lanes[self.selected_lane].steps,
            selection,
            semitones,
        ) {
            Ok(()) => {
                self.piano_roll_status = format!("{} {semitones:+} HALBTÖNE", selection.label())
            }
            Err(error) => self.piano_roll_status = error,
        }
    }

    /// Strg+C, Strg+X, Strg+V und Entf für die Step-Auswahl, solange kein
    /// Textfeld die Tastatur braucht.
    pub(super) fn handle_step_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let (copy, cut, paste, delete) = ctx.input(|input| {
            let mut flags = (false, false, false, input.key_pressed(egui::Key::Delete));
            for event in &input.events {
                match event {
                    egui::Event::Copy => flags.0 = true,
                    egui::Event::Cut => flags.1 = true,
                    egui::Event::Paste(_) => flags.2 = true,
                    _ => {}
                }
            }
            flags
        });
        if copy || cut {
            // egui meldet Strg+V nur, wenn die Systemzwischenablage Text enthält.
            ctx.copy_text(format!("K.L.A.U.S. {}", self.step_selection().label()));
        }
        if copy {
            self.copy_step_selection();
        }
        if cut {
            self.cut_step_selection();
        }
        if paste && self.step_clipboard.is_some() {
            self.paste_steps();
        }
        if delete {
            self.clear_step_selection();
        }
    }

    pub(super) fn piano_roll_window(&mut self, ctx: &egui::Context) -> Option<f32> {
        if !self.piano_roll_window_open {
            return None;
        }
        let mut open = self.piano_roll_window_open;
        let lane_options: Vec<(usize, String)> = self
            .project
            .lanes
            .iter()
            .enumerate()
            .map(|(index, lane)| (index, format!("{} · {}", index + 1, lane.name)))
            .collect();
        let lane_kind = self.project.lanes[self.selected_lane].kind;
        let scale_text = format!(
            "{} {} · SCALE FOLD",
            root_name(self.project.generation_plan.root),
            scale_label(self.project.generation_plan.scale)
        );
        let restore_rect = if self.piano_roll_fullscreen {
            None
        } else {
            self.piano_roll_restore_rect.take()
        };
        let mut window = egui::Window::new("PIANO-ROLL-ARBEITSBEREICH")
            .open(&mut open)
            .default_width(1180.0)
            // egui 0.37 braucht für Titelzeile und Abstände etwas mehr Höhe.
            .default_height(740.0)
            .min_width(760.0)
            .min_height(420.0)
            .resizable(true)
            .frame(egui::Frame::window(&ctx.global_style()).fill(Color32::from_rgb(8, 13, 16)));
        if self.piano_roll_fullscreen {
            window = window.fixed_rect(ctx.content_rect().shrink(8.0));
        } else if let Some(rect) = restore_rect {
            window = window.fixed_rect(rect);
        }
        let response = window.show(ctx, |ui| {
            let mut toggle_fullscreen = false;
            ui.horizontal(|ui| {
                ui.heading(
                    RichText::new(if lane_kind == LaneKind::Drums {
                        "DRUM PIANO ROLL"
                    } else {
                        "PIANO ROLL"
                    })
                    .color(theme::CYAN),
                );
                egui::ComboBox::from_id_salt("piano_roll_workspace_lane")
                    .selected_text(
                        lane_options
                            .get(self.selected_lane)
                            .map_or("REIHE", |(_, name)| name.as_str()),
                    )
                    .show_ui(ui, |ui| {
                        for (index, name) in &lane_options {
                            ui.selectable_value(&mut self.selected_lane, *index, name);
                        }
                    });
                ui.label(RichText::new(scale_text).color(theme::MUTED));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .button(if self.piano_roll_fullscreen {
                            "FENSTER"
                        } else {
                            "VOLLBILD"
                        })
                        .clicked()
                    {
                        toggle_fullscreen = true;
                    }
                });
            });
            ui.separator();
            (
                self.piano_roll_grid(ui, "piano_roll_workspace_rows"),
                toggle_fullscreen,
            )
        });
        let mut viewport_height = None;
        let mut toggle_fullscreen = false;
        let mut current_rect = None;
        if let Some(response) = response {
            current_rect = Some(response.response.rect);
            if let Some((height, should_toggle_fullscreen)) = response.inner {
                viewport_height = Some(height);
                toggle_fullscreen = should_toggle_fullscreen;
            }
        }
        if toggle_fullscreen {
            if !self.piano_roll_fullscreen {
                self.piano_roll_restore_rect = current_rect;
            }
            self.piano_roll_fullscreen = !self.piano_roll_fullscreen;
        }
        if !open {
            self.piano_roll_fullscreen = false;
            self.piano_roll_restore_rect = None;
        }
        self.piano_roll_window_open = open;
        viewport_height
    }
}
