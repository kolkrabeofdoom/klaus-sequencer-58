//! Chain Matrix mit den acht Reihen.

use super::*;

impl KlausApp {
    pub(super) fn matrix(&mut self, root: &mut egui::Ui) -> (f32, f32) {
        let ctx = &root.ctx().clone();
        let shown = egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::GRAPHITE).inner_margin(12.0))
            .show(root, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("CHAIN MATRIX").color(theme::MUTED).size(9.0));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if self.mode == WorkMode::Perform {
                            ui.checkbox(&mut self.global_live_skip, "GLOBAL LIVE-SKIP");
                            if ui.button("LIVE-SKIPS LÖSCHEN").clicked() {
                                self.clear_live_skips_recorded();
                            }
                        } else {
                            ui.label(RichText::new("EDIT MODE").color(theme::CYAN).size(9.0));
                        }
                    });
                });
                ui.add_space(4.0);

                // In schmalen Fenstern (etwa 200 % Skalierung) wird die
                // Reihentaste schmaler, damit alle 16 Steps und M/S passen.
                let lane_button_width = if ctx.content_rect().width() < NARROW_WIDTH {
                    84.0
                } else {
                    112.0
                };
                let primary_down = ctx.input(|input| input.pointer.primary_down());
                let painting = self.paint_stroke.is_some_and(|stroke| stroke.painting);
                let matrix_rows = egui::ScrollArea::vertical()
                    .id_salt("chain_matrix_rows")
                    // Während eines Malstrichs scrollt Wischen nicht mit.
                    .scroll_source(egui::containers::scroll_area::ScrollSource {
                        drag: if painting {
                            egui::containers::scroll_area::DragScroll::Never
                        } else {
                            egui::containers::scroll_area::DragScroll::default()
                        },
                        ..Default::default()
                    })
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for lane_index in 0..self.project.lanes.len() {
                            let color = theme::lane_color(lane_index);
                            let lane_name = self.project.lanes[lane_index].name.clone();
                            let lane_kind = self.project.lanes[lane_index].kind;
                            ui.horizontal(|ui| {
                                let lane_selected = lane_index == self.selected_lane;
                                if ui
                                    .add_sized(
                                        [lane_button_width, 42.0],
                                        egui::Button::new(
                                            RichText::new(format!(
                                                "{}  {}",
                                                lane_index + 1,
                                                lane_name
                                            ))
                                            .color(if lane_selected {
                                                Color32::BLACK
                                            } else {
                                                color
                                            })
                                            .size(10.0),
                                        )
                                        .fill(if lane_selected { color } else { theme::PANEL }),
                                    )
                                    .clicked()
                                {
                                    self.selected_lane = lane_index;
                                }

                                // M und S am Zeilenende samt Abständen; das Theme
                                // vergrößert Tasten auf seine Touch-Mindestgröße.
                                let spacing = ui.spacing().item_spacing.x;
                                let reserved =
                                    2.0 * (ui.spacing().interact_size.x.max(28.0) + spacing);
                                let step_size = ((ui.available_width() - reserved) / 16.0
                                    - spacing)
                                    .clamp(24.0, 46.0);
                                for step_index in 0..STEPS_PER_LANE {
                                    let step = &self.project.lanes[lane_index].steps[step_index];
                                    let live_skipped = self
                                        .transport
                                        .live_skips
                                        .contains(&(lane_index, step_index));
                                    let is_current = self.transport.engine.playing
                                        && self.transport.engine.lane_active[lane_index]
                                        && self.transport.engine.lane_positions[lane_index]
                                            == step_index;
                                    let selected = lane_index == self.selected_lane
                                        && step_index == self.selected_step;
                                    let label = if live_skipped {
                                        "L".to_owned()
                                    } else if step.state == StepState::Skip {
                                        "X".to_owned()
                                    } else if let Some(condition) = step.condition {
                                        condition.label()
                                    } else if step.ratchets > 1 {
                                        format!("{}", step.ratchets)
                                    } else if step.notes.len() > 1 {
                                        format!("{}n", step.notes.len())
                                    } else {
                                        String::new()
                                    };
                                    let fill = if live_skipped {
                                        theme::DANGER.gamma_multiply(0.42)
                                    } else {
                                        match step.state {
                                            StepState::Active => color.gamma_multiply(
                                                0.38 + f32::from(step.probability) / 180.0,
                                            ),
                                            StepState::Rest => Color32::from_rgb(18, 24, 27),
                                            StepState::Skip => Color32::from_rgb(31, 25, 27),
                                        }
                                    };
                                    let stroke = if is_current {
                                        Stroke::new(2.5_f32, Color32::WHITE)
                                    } else if selected {
                                        Stroke::new(2.0_f32, theme::ACID)
                                    } else {
                                        Stroke::new(1.0_f32, Color32::from_rgb(49, 61, 66))
                                    };
                                    let response = ui.add_sized(
                                        [step_size, 42.0],
                                        egui::Button::new(RichText::new(label).size(10.0))
                                            .fill(fill)
                                            .stroke(stroke),
                                    );
                                    self.paint_over(
                                        ui,
                                        &response,
                                        lane_index,
                                        step_index,
                                        primary_down,
                                    );
                                    let stroke_painted =
                                        self.paint_stroke.is_some_and(|stroke| stroke.painting);
                                    if response.clicked() && !stroke_painted {
                                        self.selected_lane = lane_index;
                                        self.selected_step = step_index;
                                        self.selection_anchor = None;
                                        match self.mode {
                                            WorkMode::Edit => {
                                                let default_pitch = if lane_kind == LaneKind::Melody
                                                {
                                                    48 + lane_index as u8
                                                } else {
                                                    36 + (lane_index.saturating_sub(6) as u8) * 2
                                                };
                                                self.project.lanes[lane_index].steps[step_index]
                                                    .toggle_active(default_pitch);
                                            }
                                            WorkMode::Perform => {
                                                if self.global_live_skip {
                                                    let should_add = !self
                                                        .transport
                                                        .live_skips
                                                        .contains(&(lane_index, step_index));
                                                    for target_lane in 0..self.project.lanes.len() {
                                                        self.set_live_skip(
                                                            target_lane,
                                                            step_index,
                                                            should_add,
                                                        );
                                                    }
                                                } else {
                                                    let enabled = !self
                                                        .transport
                                                        .live_skips
                                                        .contains(&(lane_index, step_index));
                                                    self.set_live_skip(
                                                        lane_index, step_index, enabled,
                                                    );
                                                }
                                            }
                                        }
                                    }
                                    if response.secondary_clicked() && self.mode == WorkMode::Edit {
                                        self.project.lanes[lane_index].steps[step_index].state =
                                            StepState::Skip;
                                    }
                                }

                                let lane = &mut self.project.lanes[lane_index];
                                let mute_fill = if lane.muted {
                                    color
                                } else {
                                    theme::PANEL_RAISED
                                };
                                if ui
                                    .add_sized(
                                        [28.0, 32.0],
                                        egui::Button::new("M").fill(mute_fill).stroke(Stroke::new(
                                            1.0_f32,
                                            Color32::from_rgb(63, 76, 82),
                                        )),
                                    )
                                    .clicked()
                                {
                                    lane.muted = !lane.muted;
                                }
                                let solo_fill = if lane.solo {
                                    theme::ACID
                                } else {
                                    theme::PANEL_RAISED
                                };
                                if ui
                                    .add_sized(
                                        [28.0, 32.0],
                                        egui::Button::new("S").fill(solo_fill).stroke(Stroke::new(
                                            1.0_f32,
                                            Color32::from_rgb(63, 76, 82),
                                        )),
                                    )
                                    .clicked()
                                {
                                    lane.solo = !lane.solo;
                                }
                            });
                            ui.add_space(3.0);
                        }

                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(match self.mode {
                                    WorkMode::Edit => {
                                        "Tippen: Step an/aus · Wischen: mehrere Steps · Lang drücken oder Rechtsklick: Skip"
                                    }
                                    WorkMode::Perform => {
                                        "Tippen oder Wischen: temporärer Live-Skip"
                                    }
                                })
                                .color(theme::MUTED)
                                .size(9.0),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let scene = self
                                    .project
                                    .active_scene
                                    .and_then(|index| self.project.scenes.get(index))
                                    .map_or_else(
                                        || "KEINE SZENE".to_owned(),
                                        |scene| scene.name.to_uppercase(),
                                    );
                                ui.label(
                                    RichText::new(format!(
                                        "{scene} · {}",
                                        self.project.title.to_uppercase()
                                    ))
                                    .color(theme::ACID)
                                    .size(9.0),
                                );
                            });
                        });
                    });
                if !primary_down {
                    self.paint_stroke = None;
                }
                (matrix_rows.content_size.y, matrix_rows.inner_rect.height())
            })
            ;
        self.matrix_rect = shown.response.rect;
        shown.inner
    }

    /// Malen per Wischen: Der Druck auf einen Step merkt sich den Zielzustand
    /// (Gegenteil des Steps), jeder weitere Step derselben Zeile unter dem
    /// Finger bekommt ihn. Bleibt es bei einem Step, ist es ein normaler Tipp.
    fn paint_over(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        lane: usize,
        step: usize,
        primary_down: bool,
    ) {
        if self.paint_stroke.is_none() && response.is_pointer_button_down_on() {
            let value = match self.mode {
                WorkMode::Edit => self.project.lanes[lane].steps[step].state != StepState::Active,
                WorkMode::Perform => !self.transport.live_skips.contains(&(lane, step)),
            };
            self.paint_stroke = Some(PaintStroke {
                lane,
                origin: step,
                value,
                painting: false,
                visited: [false; STEPS_PER_LANE],
            });
        }
        let Some(mut stroke) = self.paint_stroke else {
            return;
        };
        if !primary_down
            || stroke.lane != lane
            || step == stroke.origin
            || stroke.visited[step]
            || !ui.rect_contains_pointer(response.rect)
        {
            return;
        }
        if !stroke.painting {
            stroke.painting = true;
            stroke.visited[stroke.origin] = true;
            self.paint_step(lane, stroke.origin, stroke.value);
        }
        stroke.visited[step] = true;
        self.paint_step(lane, step, stroke.value);
        self.paint_stroke = Some(stroke);
        self.selected_lane = lane;
        self.selected_step = step;
        self.selection_anchor = None;
    }

    fn paint_step(&mut self, lane: usize, step: usize, value: bool) {
        match self.mode {
            WorkMode::Edit => {
                let default_pitch = self.project.lanes[lane].default_pitch();
                let target = &mut self.project.lanes[lane].steps[step];
                if value && target.state != StepState::Active {
                    target.toggle_active(default_pitch);
                } else if !value && target.state == StepState::Active {
                    target.state = StepState::Rest;
                }
            }
            WorkMode::Perform => {
                if self.global_live_skip {
                    for target_lane in 0..self.project.lanes.len() {
                        self.set_live_skip(target_lane, step, value);
                    }
                } else {
                    self.set_live_skip(lane, step, value);
                }
            }
        }
    }
}
