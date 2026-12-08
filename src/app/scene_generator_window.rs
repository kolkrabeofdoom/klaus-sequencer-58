//! Fenster des Szenengenerators: alle Reihen auf einmal, mit gemeinsamer
//! Harmonie, abgestimmtem Rhythmus und einem Energieregler.

use super::labels::*;
use super::*;
use crate::model::ChordProgression;
use crate::scene_generator;

pub(super) fn progression_label(progression: ChordProgression) -> &'static str {
    match progression {
        ChordProgression::Drone => "BORDUN · I",
        ChordProgression::Pendulum => "PENDEL · I-IV",
        ChordProgression::Cadence => "KADENZ · I-VI-IV-V",
        ChordProgression::Ascent => "AUFSTIEG · I-II-III-V",
    }
}

impl KlausApp {
    pub(super) fn scene_generator_window(&mut self, ctx: &egui::Context) {
        if !self.scene_generator_open {
            return;
        }
        self.project.ensure_generation_plan();
        let lane_count = self.project.lanes.len();
        self.scene_generator_keep.resize(lane_count, false);
        let mut plan = self.project.generation_plan.clone();
        let mut keep = self.scene_generator_keep.clone();
        let mut name = self.scene_generator_name.clone();
        let mut open = true;
        let mut create = false;
        // Die Vorschau ist billig (8 × 16 Steps) und entsteht jedes Bild neu,
        // sie kann also nie veralten.
        let preview = scene_generator::generate_scene(&self.project, &keep);
        let lanes: Vec<(String, LaneKind)> = self
            .project
            .lanes
            .iter()
            .map(|lane| (lane.name.clone(), lane.kind))
            .collect();
        let auto_name = format!(
            "GEN {} · {} {}",
            plan.seed,
            root_name(plan.root),
            scale_label(plan.scale)
        );

        egui::Window::new("SZENEN-GENERATOR")
            .open(&mut open)
            .default_width(720.0)
            .resizable(true)
            .frame(egui::Frame::window(&ctx.global_style()).fill(Color32::from_rgb(10, 15, 18)))
            .show(ctx, |ui| {
                ui.heading(RichText::new("GANZE SZENE · ABGESTIMMTE ROLLEN").color(theme::CYAN));
                ui.label(
                    RichText::new(
                        "Gemeinsame Akkordfolge, der Bass weicht der Kick aus, die Gegenmelodie \
                         antwortet dem Ostinato. Klaus dirigiert, ohne mit dem Taktstock zu fuchteln.",
                    )
                    .color(theme::MUTED)
                    .italics(),
                );
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("TONZENTRUM").color(theme::MUTED).size(9.0));
                    egui::ComboBox::from_id_salt("scene_generator_root")
                        .selected_text(root_name(plan.root))
                        .show_ui(ui, |ui| {
                            for candidate in 0..12 {
                                ui.selectable_value(&mut plan.root, candidate, root_name(candidate));
                            }
                        });
                    egui::ComboBox::from_id_salt("scene_generator_scale")
                        .selected_text(scale_label(plan.scale))
                        .show_ui(ui, |ui| {
                            for candidate in all_scales() {
                                ui.selectable_value(
                                    &mut plan.scale,
                                    candidate,
                                    scale_label(candidate),
                                );
                            }
                        });
                    ui.separator();
                    ui.label(RichText::new("AKKORDE").color(theme::MUTED).size(9.0));
                    egui::ComboBox::from_id_salt("scene_generator_progression")
                        .selected_text(progression_label(plan.progression))
                        .show_ui(ui, |ui| {
                            for candidate in ChordProgression::ALL {
                                ui.selectable_value(
                                    &mut plan.progression,
                                    candidate,
                                    progression_label(candidate),
                                );
                            }
                        });
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("ENERGIE").color(theme::ORANGE));
                    ui.add(egui::Slider::new(&mut plan.scene_energy, 0..=100).suffix(" %"));
                    ui.separator();
                    ui.label(RichText::new("SEED").color(theme::MUTED).size(9.0));
                    ui.add(egui::DragValue::new(&mut plan.seed).speed(1.0));
                    if ui
                        .add(egui::Button::new("VARIANTE").min_size(egui::vec2(0.0, 32.0)))
                        .on_hover_text("Nächster Seed")
                        .clicked()
                    {
                        plan.seed = plan.seed.wrapping_add(1).max(1);
                    }
                });
                ui.add_space(6.0);
                egui::Grid::new("scene_generator_lanes")
                    .num_columns(4)
                    .spacing([10.0, 6.0])
                    .show(ui, |ui| {
                        for (index, (lane_name, kind)) in lanes.iter().enumerate() {
                            ui.label(
                                RichText::new(format!("{} {lane_name}", index + 1))
                                    .color(theme::lane_color(index))
                                    .strong(),
                            );
                            let config = &mut plan.lane_configs[index];
                            ui.add_enabled_ui(!keep[index], |ui| {
                                egui::ComboBox::from_id_salt(("scene_generator_role", index))
                                    .width(170.0)
                                    .selected_text(role_label(config.role))
                                    .show_ui(ui, |ui| {
                                        for role in roles_for_kind(*kind).iter().copied() {
                                            ui.selectable_value(
                                                &mut config.role,
                                                role,
                                                role_label(role),
                                            );
                                        }
                                    });
                            });
                            ui.checkbox(&mut keep[index], "BEHALTEN");
                            let (rect, _) = ui.allocate_exact_size(
                                egui::vec2(16.0 * 14.0, 18.0),
                                Sense::hover(),
                            );
                            for (step_index, step) in preview[index].iter().enumerate() {
                                let cell = egui::Rect::from_min_size(
                                    rect.min + egui::vec2(step_index as f32 * 14.0, 0.0),
                                    egui::vec2(12.0, 18.0),
                                );
                                let fill = match step.state {
                                    StepState::Active => {
                                        let color = theme::lane_color(index);
                                        if step.notes.len() > 1 {
                                            color
                                        } else {
                                            color.gamma_multiply(0.7)
                                        }
                                    }
                                    StepState::Skip => Color32::from_rgb(45, 27, 31),
                                    StepState::Rest if step_index % 4 == 0 => {
                                        Color32::from_rgb(28, 36, 40)
                                    }
                                    StepState::Rest => Color32::from_rgb(20, 27, 30),
                                };
                                ui.painter().rect_filled(cell, 2.0, fill);
                            }
                            ui.end_row();
                        }
                    });
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("NAME").color(theme::MUTED).size(9.0));
                    ui.add_sized(
                        [220.0, 30.0],
                        egui::TextEdit::singleline(&mut name)
                            .char_limit(24)
                            .hint_text(&auto_name),
                    );
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("ALS NEUE SZENE ÜBERNEHMEN").color(theme::ACID),
                            )
                            .min_size(egui::vec2(0.0, 36.0)),
                        )
                        .clicked()
                    {
                        create = true;
                    }
                });
                ui.label(
                    RichText::new(
                        "Jede Kette bekommt ein neues Pattern; bestehende Szenen bleiben, \
                         UNDO nimmt die neue zurück. Rollen, Tonart und Energie gelten auch \
                         für den Reihen-Generator.",
                    )
                    .color(theme::MUTED)
                    .size(10.0),
                );
            });

        plan.root %= 12;
        plan.seed = plan.seed.max(1);
        self.project.generation_plan = plan;
        self.scene_generator_keep = keep;
        self.scene_generator_open = open;
        if create {
            let scene_name = if name.trim().is_empty() {
                auto_name
            } else {
                name.clone()
            };
            // Mit den Einstellungen dieses Bildes neu erzeugen, nicht mit der
            // Vorschau vom Bildanfang.
            let lanes = scene_generator::generate_scene(&self.project, &self.scene_generator_keep);
            match scene_generator::create_scene(&mut self.project, &lanes, &scene_name) {
                Ok(index) => {
                    self.save_status = format!(
                        "SZENE {} ERZEUGT · {}",
                        index + 1,
                        self.project.scenes[index].name
                    );
                    name.clear();
                }
                Err(error) => self.save_status = format!("SZENENGENERATOR · {error}"),
            }
        }
        self.scene_generator_name = name;
    }
}
