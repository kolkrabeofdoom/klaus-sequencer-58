//! Info-Fenster mit Splash.

use super::*;

impl KlausApp {
    pub(super) fn about_window(&mut self, ctx: &egui::Context) {
        if !self.about_open {
            return;
        }
        let mut open = self.about_open;
        let texture = &self.splash_texture;
        egui::Window::new("K.L.A.U.S. SEQUENCER 58")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .frame(egui::Frame::window(&ctx.global_style()).fill(Color32::from_rgb(9, 13, 15)))
            .show(ctx, |ui| {
                let width = 720.0_f32.min(ui.ctx().content_rect().width() * 0.72);
                let size = egui::vec2(width, width / 16.0 * 9.0);
                ui.add(egui::Image::new(texture).fit_to_exact_size(size));
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.heading(RichText::new("K.L.A.U.S. Sequencer 58").color(Color32::WHITE));
                        ui.label(
                            RichText::new("Ketten-Looper für Arpeggien und unabhängige Steps")
                                .color(theme::MUTED),
                        );
                        ui.label(
                            RichText::new("Cosmic sequencing from somewhere near Berlin")
                                .color(theme::CYAN)
                                .italics(),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                                .color(theme::MUTED),
                        );
                    });
                });
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("UI-GRÖSSE").color(theme::CYAN).strong());
                    let zoom = ui.ctx().zoom_factor();
                    let mut target = None;
                    if ui
                        .add_enabled(zoom > UI_ZOOM_MIN + 0.01, egui::Button::new("-"))
                        .clicked()
                    {
                        target = Some(zoom - 0.1);
                    }
                    ui.label(RichText::new(format!("{:.0} %", zoom * 100.0)).strong());
                    if ui
                        .add_enabled(zoom < UI_ZOOM_MAX - 0.01, egui::Button::new("+"))
                        .clicked()
                    {
                        target = Some(zoom + 0.1);
                    }
                    if ui.button("100 %").clicked() {
                        target = Some(1.0);
                    }
                    ui.label(
                        RichText::new("zusätzlich zur Windows-Skalierung · Strg + / - / 0")
                            .color(theme::MUTED)
                            .size(10.0),
                    );
                    if let Some(target) = target {
                        // Auf Zehntel runden, damit 0,8 + 0,1 nicht 0,90000004 wird.
                        let rounded = (target * 10.0).round() / 10.0;
                        ui.ctx()
                            .set_zoom_factor(rounded.clamp(UI_ZOOM_MIN, UI_ZOOM_MAX));
                    }
                });
            });
        self.about_open = open;
    }
}
