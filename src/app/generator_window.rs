//! Fenster des kosmischen Generators und seine Vorschau.

use super::labels::*;
use super::*;

impl KlausApp {
    pub(super) fn prepare_generator_preview(&mut self, mode: GenerationMode, advance_seed: bool) {
        self.project.ensure_generation_plan();
        if advance_seed {
            self.project.generation_plan.seed =
                self.project.generation_plan.seed.wrapping_add(1).max(1);
        }
        let lane = self.selected_lane;
        let kind = self.project.lanes[lane].kind;
        let current = self.project.lanes[lane].steps.clone();
        let steps = generate_lane(&self.project.generation_plan, lane, kind, &current, mode);
        self.generator_preview = Some(GeneratorPreview {
            lane,
            steps,
            seed: self.project.generation_plan.seed,
            mode,
        });
        self.generator_status = match mode {
            GenerationMode::Generate => format!(
                "VORSCHAU FÜR REIHE {} · SEED {}",
                lane + 1,
                self.project.generation_plan.seed
            ),
            GenerationMode::Mutate => format!(
                "MUTATION FÜR REIHE {} · SEED {}",
                lane + 1,
                self.project.generation_plan.seed
            ),
        };
    }

    pub(super) fn apply_generator_preview(&mut self) {
        let Some(preview) = self.generator_preview.take() else {
            return;
        };
        if preview.lane != self.selected_lane {
            self.generator_status = "VORSCHAU GEHÖRT ZU EINER ANDEREN REIHE".to_owned();
            self.generator_preview = Some(preview);
            return;
        }
        self.project.lanes[preview.lane].steps = preview.steps;
        self.project.active_scene = None;
        if let Some(chain_index) = self.selected_chain_index() {
            let _ = self.project.sync_active_pattern_from_lanes(chain_index);
        }
        self.generator_status = format!("REIHE {} ÜBERNOMMEN", preview.lane + 1);
    }

    pub(super) fn generator_window(&mut self, ctx: &egui::Context) {
        if !self.generator_open {
            return;
        }
        self.project.ensure_generation_plan();
        let mut open = self.generator_open;
        let lane_index = self.selected_lane;
        let lane_kind = self.project.lanes[lane_index].kind;
        let lane_name = self.project.lanes[lane_index].name.clone();
        let mut config = self.project.generation_plan.lane_configs[lane_index].clone();
        let mut root = self.project.generation_plan.root;
        let mut scale = self.project.generation_plan.scale;
        let mut seed = self.project.generation_plan.seed;
        let preview = self.generator_preview.clone();
        let status = self.generator_status.clone();
        let mut action = None;

        egui::Window::new("KOSMISCHER GENERATOR")
            .open(&mut open)
            .default_width(650.0)
            .resizable(true)
            .frame(egui::Frame::window(&ctx.global_style()).fill(Color32::from_rgb(10, 15, 18)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(
                        RichText::new(format!("REIHE {} · {}", lane_index + 1, lane_name))
                            .color(theme::CYAN),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(if lane_kind == LaneKind::Drums {
                                "DRUM-LABOR"
                            } else {
                                "BERLIN-SCHOOL-MOTIVLABOR"
                            })
                            .color(theme::MUTED)
                            .size(9.0),
                        );
                    });
                });
                ui.label(
                    RichText::new(
                        "Regelbasiert, reproduzierbar und ohne fremde Kompositionen zu klonen. Klaus besitzt schließlich Manieren.",
                    )
                    .color(theme::MUTED)
                    .italics(),
                );
                ui.separator();

                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("TONZENTRUM").color(theme::MUTED).size(9.0));
                    egui::ComboBox::from_id_salt("generator_root")
                        .selected_text(root_name(root))
                        .show_ui(ui, |ui| {
                            for candidate in 0..12 {
                                ui.selectable_value(&mut root, candidate, root_name(candidate));
                            }
                        });
                    if lane_kind == LaneKind::Melody {
                        egui::ComboBox::from_id_salt("generator_scale")
                            .selected_text(scale_label(scale))
                            .show_ui(ui, |ui| {
                                for candidate in all_scales() {
                                    ui.selectable_value(
                                        &mut scale,
                                        candidate,
                                        scale_label(candidate),
                                    );
                                }
                            });
                    }
                    ui.separator();
                    ui.label(RichText::new("SEED").color(theme::MUTED).size(9.0));
                    ui.add(egui::DragValue::new(&mut seed).speed(1.0));
                    ui.label(
                        RichText::new("gleicher Seed = gleiches Motiv")
                            .color(theme::MUTED)
                            .size(9.0),
                    );
                });

                ui.horizontal(|ui| {
                    ui.label(RichText::new("ROLLE").color(theme::MUTED).size(9.0));
                    egui::ComboBox::from_id_salt("generator_role")
                        .selected_text(role_label(config.role))
                        .show_ui(ui, |ui| {
                            for role in roles_for_kind(lane_kind).iter().copied() {
                                ui.selectable_value(&mut config.role, role, role_label(role));
                            }
                        });
                    if lane_kind == LaneKind::Melody {
                        ui.separator();
                        ui.label(RichText::new("MIDI-BEREICH").color(theme::MUTED).size(9.0));
                        ui.add(
                            egui::DragValue::new(&mut config.min_pitch)
                                .range(0..=127)
                                .prefix("von "),
                        );
                        ui.add(
                            egui::DragValue::new(&mut config.max_pitch)
                                .range(0..=127)
                                .prefix("bis "),
                        );
                    }
                });

                ui.columns(2, |columns| {
                    columns[0].label(
                        RichText::new("STRUKTUR")
                            .color(theme::ORANGE)
                            .strong(),
                    );
                    columns[0].add(
                        egui::Slider::new(&mut config.motif_length, 1..=11)
                            .text("Motivlänge"),
                    );
                    columns[0].add(
                        egui::Slider::new(&mut config.effective_length, 1..=16)
                            .text("effektive Länge"),
                    );
                    columns[0].add(
                        egui::Slider::new(&mut config.density, 1..=100).text("Dichte %"),
                    );
                    columns[0]
                        .add(egui::Slider::new(&mut config.order, 0..=100).text("Ordnung %"));
                    columns[0].add(
                        egui::Slider::new(&mut config.movement, 0..=100).text("Bewegung %"),
                    );

                    columns[1].label(
                        RichText::new("LEBENDIGKEIT")
                            .color(theme::ORANGE)
                            .strong(),
                    );
                    columns[1].add(
                        egui::Slider::new(&mut config.heat, 0..=100)
                            .text("Hitze / Ratchets %"),
                    );
                    columns[1]
                        .add(egui::Slider::new(&mut config.drift, 0..=100).text("Drift %"));
                    columns[1].add(
                        egui::Slider::new(&mut config.mutation, 0..=100).text("Mutation %"),
                    );
                    columns[1].checkbox(&mut config.lock_notes, "Noten sperren");
                    columns[1].checkbox(&mut config.lock_rhythm, "Rhythmus sperren");
                    columns[1].checkbox(&mut config.lock_expression, "Ausdruck sperren");
                });

                if config.min_pitch > config.max_pitch {
                    std::mem::swap(&mut config.min_pitch, &mut config.max_pitch);
                }
                config.motif_length = config.motif_length.clamp(1, 11);
                config.effective_length = config.effective_length.clamp(1, 16);

                ui.separator();
                ui.label(RichText::new("VORSCHAU").color(theme::MUTED).size(9.0));
                ui.horizontal(|ui| {
                    let preview_matches = preview.as_ref().is_some_and(|value| value.lane == lane_index);
                    for step_index in 0..STEPS_PER_LANE {
                        let step = preview
                            .as_ref()
                            .filter(|value| value.lane == lane_index)
                            .map(|value| &value.steps[step_index]);
                        let (label, fill) = match step {
                            Some(step) if step.state == StepState::Skip => {
                                ("X".to_owned(), Color32::from_rgb(45, 27, 31))
                            }
                            Some(step) if step.state == StepState::Active => (
                                if step.ratchets > 1 {
                                    step.ratchets.to_string()
                                } else if step.notes.len() > 1 {
                                    format!("{}n", step.notes.len())
                                } else {
                                    "ON".to_owned()
                                },
                                theme::lane_color(lane_index).gamma_multiply(0.72),
                            ),
                            _ => (String::new(), Color32::from_rgb(20, 27, 30)),
                        };
                        ui.add_sized(
                            [28.0, 32.0],
                            egui::Button::new(label)
                                .fill(fill)
                                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(56, 70, 75))),
                        );
                    }
                    if !preview_matches {
                        ui.label(RichText::new("noch kosmisch leer").color(theme::MUTED));
                    }
                });
                if let Some(value) = preview.as_ref().filter(|value| value.lane == lane_index) {
                    ui.label(
                        RichText::new(format!(
                            "{} · SEED {}",
                            generation_mode_label(value.mode),
                            value.seed
                        ))
                        .color(theme::CYAN)
                        .size(9.0),
                    );
                }

                ui.horizontal_wrapped(|ui| {
                    if ui.button("ERZEUGEN").clicked() {
                        action = Some(GeneratorAction::Generate);
                    }
                    if ui.button("VARIANTE").clicked() {
                        action = Some(GeneratorAction::Variant);
                    }
                    if ui.button("MUTIEREN").clicked() {
                        action = Some(GeneratorAction::Mutate);
                    }
                    if ui
                        .add_enabled(
                            preview.as_ref().is_some_and(|value| value.lane == lane_index),
                            egui::Button::new("ÜBERNEHMEN"),
                        )
                        .clicked()
                    {
                        action = Some(GeneratorAction::Apply);
                    }
                    if ui
                        .add_enabled(preview.is_some(), egui::Button::new("VERWERFEN"))
                        .clicked()
                    {
                        action = Some(GeneratorAction::Discard);
                    }
                    if ui.button("ROLLENPROFIL ZURÜCKSETZEN").clicked() {
                        action = Some(GeneratorAction::ResetProfile);
                    }
                    ui.separator();
                    if ui
                        .button(RichText::new("GANZE SZENE …").color(theme::ACID))
                        .on_hover_text("Alle Reihen mit abgestimmten Rollen erzeugen")
                        .clicked()
                    {
                        action = Some(GeneratorAction::OpenSceneGenerator);
                    }
                });
                ui.label(RichText::new(status).color(theme::ACID).size(9.0));
            });

        self.generator_open = open;
        self.project.generation_plan.root = root % 12;
        self.project.generation_plan.scale = scale;
        self.project.generation_plan.seed = seed.max(1);
        self.project.generation_plan.lane_configs[lane_index] = config;
        match action {
            Some(GeneratorAction::Generate) => {
                self.prepare_generator_preview(GenerationMode::Generate, false)
            }
            Some(GeneratorAction::Variant) => {
                self.prepare_generator_preview(GenerationMode::Generate, true)
            }
            Some(GeneratorAction::Mutate) => {
                self.prepare_generator_preview(GenerationMode::Mutate, true)
            }
            Some(GeneratorAction::Apply) => self.apply_generator_preview(),
            Some(GeneratorAction::Discard) => {
                self.generator_preview = None;
                self.generator_status = "VORSCHAU VERWORFEN".to_owned();
            }
            Some(GeneratorAction::ResetProfile) => {
                self.project.generation_plan.lane_configs[lane_index] =
                    LaneGeneratorConfig::for_lane(lane_index, lane_kind);
                self.generator_preview = None;
                self.generator_status = "ROLLENPROFIL ZURÜCKGESETZT".to_owned();
            }
            Some(GeneratorAction::OpenSceneGenerator) => self.scene_generator_open = true,
            None => {}
        }
    }
}
