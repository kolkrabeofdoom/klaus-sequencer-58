#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use klaus_sequencer_58::app::KlausApp;
use klaus_sequencer_58::host::StandaloneHost;

fn main() -> eframe::Result {
    let promo_capture = std::env::var_os("KLAUS_PROMO_CAPTURE").is_some();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("K.L.A.U.S. Sequencer 58")
            .with_inner_size(if promo_capture {
                [1440.0, 1120.0]
            } else {
                [1440.0, 900.0]
            })
            // Passt auch auf 1920 × 1280 bei 200 % (960 × 640 Punkte).
            .with_min_inner_size([900.0, 600.0])
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../assets/klaus58-icon.png"))
                    .unwrap_or_default(),
            ),
        ..Default::default()
    };

    eframe::run_native(
        "K.L.A.U.S. Sequencer 58",
        options,
        Box::new(|cc| {
            let mut app = KlausApp::new(&cc.egui_ctx, Box::new(StandaloneHost::new()));
            // Doppelklick auf eine Projektdatei übergibt ihren Pfad als erstes
            // Argument; Demo-Aufnahmen starten ohne Browser.
            let capture = promo_capture
                || std::env::var_os("KLAUS_TIMELINE_CAPTURE").is_some()
                || std::env::var_os("KLAUS_COMPOSER_CAPTURE").is_some();
            if !capture {
                app.open_at_start(std::env::args_os().nth(1).map(std::path::PathBuf::from));
            }
            Ok(Box::new(app))
        }),
    )
}
