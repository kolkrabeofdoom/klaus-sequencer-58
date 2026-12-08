//! Das Plug-in-Fenster: die gewohnte K.L.A.U.S.-Oberfläche in einem Fenster,
//! das die DAW öffnet.

use std::sync::Arc;

use nice_plug::context::gui::GuiContext;
use nice_plug::editor::dpi::LogicalSize;
use nice_plug_egui::{
    EguiEditor, EguiEditorState, EguiNiceSettings, Frame, NiceEguiApp, RepaintNotifier,
};

use klaus_ui::app::KlausApp;

use crate::KlausParams;
use crate::bridge::{Bridge, FreeRunControl, PluginHost};

/// Startgröße des Fensters in logischen Punkten. Klein genug für 1366 × 768,
/// die Oberfläche schaltet darunter ohnehin in ihr kompaktes Layout.
const WIDTH: f32 = 1280.0;
const HEIGHT: f32 = 800.0;

pub fn default_state() -> Arc<EguiEditorState> {
    EguiEditorState::from_size(LogicalSize::new(WIDTH, HEIGHT), 1.0)
}

pub fn create(
    state: Arc<EguiEditorState>,
    bridge: Arc<Bridge>,
    params: Arc<KlausParams>,
) -> Option<EguiEditor<KlausEditor>> {
    nice_plug_egui::create_egui_editor(
        state,
        RepaintNotifier::default(),
        EguiNiceSettings::new().with_tile("K.L.A.U.S. Sequencer 58"),
        KlausEditor {
            bridge,
            params,
            app: None,
        },
    )
}

/// Hält die Oberfläche, solange das Fenster offen ist. Beim Schließen wird
/// sie abgebaut; das Projekt bleibt im Audio-Thread und im DAW-Zustand.
pub struct KlausEditor {
    bridge: Arc<Bridge>,
    params: Arc<KlausParams>,
    app: Option<KlausApp>,
}

impl NiceEguiApp for KlausEditor {
    fn build(
        &mut self,
        egui_ctx: egui::Context,
        nice_gui_ctx: GuiContext,
        _frame: &mut Frame,
    ) -> Result<(), nice_plug_egui::baseview::HandlerError> {
        let host = PluginHost::with_free_run(
            self.bridge.clone(),
            Some(FreeRunControl {
                gui: nice_gui_ctx,
                params: self.params.clone(),
            }),
        );
        self.app = Some(KlausApp::new(&egui_ctx, Box::new(host)));
        Ok(())
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut Frame) {
        if let Some(app) = &mut self.app {
            app.show(ui);
            // Lauflichter brauchen laufend neue Bilder, solange die DAW spielt.
            ui.ctx().request_repaint();
        }
    }

    fn editor_closed(&mut self) {
        self.app = None;
    }
}
