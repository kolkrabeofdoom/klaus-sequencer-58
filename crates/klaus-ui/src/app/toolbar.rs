//! Obere Leisten: Transport, Projekt, MIDI und Szenen.

use super::labels::*;
use super::*;

impl KlausApp {
    pub(super) fn top_bar(&mut self, root: &mut egui::Ui) {
        egui::Panel::top("top_bar")
            .min_size(68.0)
            .frame(egui::Frame::new().fill(Color32::from_rgb(9, 13, 15)))
            .show(root, |ui| {
                ui.add_space(7.0);
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(10.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("K.L.A.U.S. SEQUENCER 58")
                                .size(18.0)
                                .color(Color32::WHITE)
                                .strong(),
                        );
                        ui.label(
                            RichText::new("KETTEN-LOOPER FÜR ARPEGGIEN UND UNABHÄNGIGE STEPS")
                                .size(8.5)
                                .color(theme::MUTED),
                        );
                    });

                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add_space(18.0);
                        if !self.standalone {
                            // Im Plug-in starten, stoppen und takten die DAW;
                            // die Zeile darüber meldet der Host.
                            ui.label(
                                RichText::new(&self.clock_status)
                                    .color(theme::CYAN)
                                    .strong(),
                            );
                            if let Some(mut free_run) = self.host.free_run()
                                && ui
                                    .checkbox(&mut free_run, "FREI LAUFEN")
                                    .on_hover_text(
                                        "Steht die DAW, spielt Klaus im zuletzt gemeldeten Tempo weiter; startet sie, übernimmt sie wieder",
                                    )
                                    .changed()
                            {
                                self.host.set_free_run(free_run);
                            }
                            return;
                        }
                        let play_label = if self.transport.engine.playing {
                            "II"
                        } else {
                            "PLAY"
                        };
                        if ui
                            .add_sized(
                                [48.0, 48.0],
                                egui::Button::new(RichText::new(play_label).size(18.0)).fill(
                                    if self.transport.engine.playing {
                                        theme::CYAN
                                    } else {
                                        theme::PANEL_RAISED
                                    },
                                ),
                            )
                            .on_hover_text("Start / Pause")
                            .clicked()
                        {
                            self.toggle_transport();
                        }
                        if ui
                            .add_sized(
                                [44.0, 44.0],
                                egui::Button::new("STOP")
                                    .fill(theme::PANEL_RAISED)
                                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(63, 76, 82))),
                            )
                            .on_hover_text("Stopp und Rückkehr zum Anfang")
                            .clicked()
                        {
                            self.stop_transport();
                        }
                        ui.add_enabled(
                            self.project.midi_clock_mode != MidiClockMode::Follower,
                            egui::DragValue::new(&mut self.project.bpm)
                                .range(20.0..=300.0)
                                .speed(0.1)
                                .suffix(" BPM"),
                        );
                        ui.label(
                            RichText::new(clock_mode_label(self.project.midi_clock_mode))
                                .color(theme::CYAN)
                                .size(10.0),
                        );
                        if self.transport.performance_capture_active {
                            ui.label(
                                RichText::new("REC")
                                    .color(theme::DANGER)
                                    .strong()
                                    .size(11.0),
                            );
                        } else if self.transport.performance_playback_active {
                            ui.label(
                                RichText::new("TAKE PLAY")
                                    .color(theme::ACID)
                                    .strong()
                                    .size(11.0),
                            );
                        }
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_sized(
                                [62.0, 42.0],
                                egui::Button::new(RichText::new("PANIC").color(theme::DANGER))
                                    .fill(Color32::from_rgb(38, 22, 23))
                                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(105, 52, 54))),
                            )
                            .on_hover_text("All Notes Off")
                            .clicked()
                        {
                            self.stop_transport();
                        }
                        if ui
                            .add_sized(
                                [44.0, 42.0],
                                egui::Button::new("INFO")
                                    .fill(theme::PANEL_RAISED)
                                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(63, 76, 82))),
                            )
                            .on_hover_text("Über K.L.A.U.S.")
                            .clicked()
                        {
                            self.about_open = true;
                        }
                        let perform = ui
                            .selectable_label(self.mode == WorkMode::Perform, "PERFORM")
                            .clicked();
                        let edit = ui
                            .selectable_label(self.mode == WorkMode::Edit, "EDIT")
                            .clicked();
                        if perform {
                            self.mode = WorkMode::Perform;
                        }
                        if edit {
                            self.mode = WorkMode::Edit;
                            self.clear_live_skips_recorded();
                        }
                    });
                });
                if ui.min_rect().bottom() > ui.clip_rect().bottom() {
                    ui.ctx().request_discard("toolbar height changed");
                }
            });
    }

    pub(super) fn project_bar(&mut self, root: &mut egui::Ui) {
        egui::Panel::top("project_bar")
            .min_size(50.0)
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(10, 15, 18))
                    .inner_margin(egui::Margin::symmetric(12, 4)),
            )
            .show(root, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if self.standalone && is_compact(ui.ctx()) {
                        if ui
                            .selectable_label(self.midi_bar_open, "MIDI")
                            .on_hover_text("MIDI-Leiste ein- oder ausklappen")
                            .clicked()
                        {
                            self.midi_bar_open = !self.midi_bar_open;
                        }
                        ui.separator();
                    }
                    if ui
                        .button("PROJEKTE")
                        .on_hover_text(format!(
                            "Projektbrowser: zuletzt geöffnet, Projektordner, neu\nAktuell: {}",
                            self.project_path
                                .as_ref()
                                .and_then(|path| path.file_name())
                                .map_or_else(
                                    || "Autosave-Projekt".to_owned(),
                                    |name| name.to_string_lossy().into_owned()
                                )
                        ))
                        .clicked()
                    {
                        self.open_project_browser();
                    }
                    if ui.button("SPEICHERN").clicked() {
                        self.save_project();
                    }
                    if ui.button("SPEICHERN UNTER").clicked() {
                        self.save_project_as();
                    }
                    ui.separator();
                    if ui
                        .add_enabled(!self.undo_stack.is_empty(), egui::Button::new("UNDO"))
                        .clicked()
                    {
                        self.undo();
                    }
                    if ui
                        .add_enabled(!self.redo_stack.is_empty(), egui::Button::new("REDO"))
                        .clicked()
                    {
                        self.redo();
                    }
                    if ui
                        .add(
                            egui::Button::new(RichText::new("GENERATOR").color(theme::ACID))
                                .fill(theme::PANEL_RAISED)
                                .stroke(Stroke::new(1.0_f32, theme::ACID.gamma_multiply(0.7))),
                        )
                        .on_hover_text(
                            "Berlin-School-inspirierte Motive für die gewählte Reihe erzeugen",
                        )
                        .clicked()
                    {
                        self.generator_open = true;
                    }
                    if ui
                        .add(
                            egui::Button::new(RichText::new("CAPTURE").color(
                                if self.transport.performance_capture_active {
                                    theme::DANGER
                                } else {
                                    theme::CYAN
                                },
                            ))
                            .fill(theme::PANEL_RAISED)
                            .stroke(Stroke::new(1.0_f32, theme::CYAN.gamma_multiply(0.7))),
                        )
                        .clicked()
                    {
                        self.performance_window_open = true;
                    }
                    if ui
                        .add(
                            egui::Button::new(RichText::new("COMPOSER").color(theme::ORANGE))
                                .min_size(egui::vec2(112.0, 44.0))
                                .fill(theme::PANEL_RAISED)
                                .stroke(Stroke::new(1.0_f32, theme::ORANGE.gamma_multiply(0.7))),
                        )
                        .on_hover_text("Takes und Szenen zu einem Song arrangieren")
                        .clicked()
                    {
                        self.composer_open = true;
                    }
                    if self.standalone && ui.ctx().content_rect().width() >= NARROW_WIDTH {
                        ui.separator();
                        self.clock_controls(ui);
                    }
                    // Der Dateiname braucht Platz; in schmalen Fenstern verrät
                    // ihn der Tooltip von PROJEKTE.
                    if ui.ctx().content_rect().width() >= WIDE_WIDTH {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let file = self
                                .project_path
                                .as_ref()
                                .and_then(|path| path.file_name())
                                .and_then(|name| name.to_str())
                                .unwrap_or("AUTOSAVE-PROJEKT");
                            ui.label(RichText::new(file).color(theme::MUTED).size(9.0));
                        });
                    }
                });
                if ui.min_rect().bottom() > ui.clip_rect().bottom() {
                    ui.ctx().request_discard("toolbar height changed");
                }
            });
    }

    /// MIDI-Clock-Modus und -Status; in breiten Fenstern in der Projektleiste,
    /// in schmalen in der MIDI-Leiste.
    pub(super) fn clock_controls(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("MIDI CLOCK").color(theme::MUTED).size(9.0));
        let mut selected_mode = self.project.midi_clock_mode;
        egui::ComboBox::from_id_salt("midi_clock_mode")
            .selected_text(clock_mode_label(selected_mode))
            .show_ui(ui, |ui| {
                for mode in [
                    MidiClockMode::Internal,
                    MidiClockMode::Master,
                    MidiClockMode::Follower,
                ] {
                    ui.selectable_value(&mut selected_mode, mode, clock_mode_label(mode));
                }
            });
        if selected_mode != self.project.midi_clock_mode {
            self.stop_transport();
            self.project.midi_clock_mode = selected_mode;
            self.clock_status = match selected_mode {
                MidiClockMode::Internal => "CLOCK INTERN".to_owned(),
                MidiClockMode::Master => "CLOCK MASTER BEREIT".to_owned(),
                MidiClockMode::Follower => "WARTE AUF MIDI CLOCK".to_owned(),
            };
        }
        ui.label(
            RichText::new(&self.clock_status)
                .color(
                    if self.project.midi_clock_mode == MidiClockMode::Follower
                        && self
                            .last_external_clock
                            .is_none_or(|last| last.elapsed() > Duration::from_secs(1))
                    {
                        theme::ORANGE
                    } else {
                        theme::ACID
                    },
                )
                .size(9.0),
        );
    }

    pub(super) fn midi_bar(&mut self, root: &mut egui::Ui) {
        egui::Panel::top("midi_bar")
            .min_size(76.0)
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(12, 18, 21))
                    .inner_margin(egui::Margin::symmetric(12, 4)),
            )
            .show(root, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.ctx().content_rect().width() < NARROW_WIDTH {
                        self.clock_controls(ui);
                        ui.separator();
                    }
                    ui.label(RichText::new("MIDI OUT").color(theme::MUTED).size(9.0));
                    let selected_text = self
                        .selected_output
                        .as_deref()
                        .unwrap_or("Kein Ausgang gewählt");
                    egui::ComboBox::from_id_salt("midi_output")
                        .width(280.0)
                        .selected_text(selected_text)
                        .show_ui(ui, |ui| {
                            if self.midi_ports.is_empty() {
                                ui.label(
                                    RichText::new("Keine MIDI-Ausgänge gefunden")
                                        .color(theme::MUTED),
                                );
                            }
                            for port in &self.midi_ports {
                                ui.selectable_value(
                                    &mut self.selected_output,
                                    Some(port.clone()),
                                    port,
                                );
                            }
                        });

                    let connected = matches!(self.midi_status, MidiStatus::Connected(_));
                    let button_text = if connected { "TRENNEN" } else { "VERBINDEN" };
                    if ui
                        .add_enabled(
                            connected || self.selected_output.is_some(),
                            egui::Button::new(button_text).fill(theme::PANEL_RAISED),
                        )
                        .clicked()
                    {
                        if connected {
                            self.host.disconnect(Port::Output);
                        } else if let Some(port) = self.selected_output.clone() {
                            for chain in &mut self.project.chains {
                                chain.route.output_name = Some(port.clone());
                            }
                            self.host.connect(Port::Output, port);
                        }
                    }
                    if ui
                        .button("NEU")
                        .on_hover_text("MIDI-Geräte neu einlesen")
                        .clicked()
                    {
                        self.host.refresh_ports(Port::Output);
                    }

                    ui.separator();
                    let (status_text, status_color) = match &self.midi_status {
                        MidiStatus::Disconnected => ("GETRENNT".to_owned(), theme::MUTED),
                        MidiStatus::Connecting(name) => (format!("VERBINDE {name}"), theme::ORANGE),
                        MidiStatus::Connected(name) => (format!("VERBUNDEN · {name}"), theme::ACID),
                        MidiStatus::Error(error) => (error.clone(), theme::DANGER),
                    };
                    ui.label(RichText::new(status_text).color(status_color).size(9.0));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let color = if self.save_status.starts_with("AUTOSAVE-FEHLER") {
                            theme::DANGER
                        } else {
                            theme::MUTED
                        };
                        ui.label(RichText::new(&self.save_status).color(color).size(9.0));
                    });
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("MIDI IN ").color(theme::MUTED).size(9.0));
                    egui::ComboBox::from_id_salt("midi_input")
                        .width(280.0)
                        .selected_text(
                            self.selected_input
                                .as_deref()
                                .unwrap_or("Kein Eingang gewählt"),
                        )
                        .show_ui(ui, |ui| {
                            if self.midi_input_ports.is_empty() {
                                ui.label(
                                    RichText::new("Keine MIDI-Eingänge gefunden")
                                        .color(theme::MUTED),
                                );
                            }
                            for port in &self.midi_input_ports {
                                ui.selectable_value(
                                    &mut self.selected_input,
                                    Some(port.clone()),
                                    port,
                                );
                            }
                        });
                    let connected = matches!(self.midi_input_status, MidiStatus::Connected(_));
                    if ui
                        .add_enabled(
                            connected || self.selected_input.is_some(),
                            egui::Button::new(if connected { "TRENNEN" } else { "VERBINDEN" })
                                .fill(theme::PANEL_RAISED),
                        )
                        .clicked()
                    {
                        if connected {
                            self.host.disconnect(Port::Input);
                        } else if let Some(port) = self.selected_input.clone() {
                            self.host.connect(Port::Input, port);
                        }
                    }
                    if ui
                        .button("NEU")
                        .on_hover_text("MIDI-Eingänge neu einlesen")
                        .clicked()
                    {
                        self.host.refresh_ports(Port::Input);
                    }
                    egui::ComboBox::from_id_salt("midi_input_mode")
                        .selected_text(input_mode_label(self.input_mode))
                        .show_ui(ui, |ui| {
                            for mode in [
                                InputMode::Live,
                                InputMode::ChordCapture,
                                InputMode::StepRecord,
                                InputMode::QuantizedLive,
                            ] {
                                ui.selectable_value(
                                    &mut self.input_mode,
                                    mode,
                                    input_mode_label(mode),
                                );
                            }
                        });
                    ui.checkbox(&mut self.midi_thru, "THRU");
                    let (text, color) = midi_status_label(&self.midi_input_status);
                    ui.label(RichText::new(text).color(color).size(9.0));
                });
                if ui.min_rect().bottom() > ui.clip_rect().bottom() {
                    ui.ctx().request_discard("toolbar height changed");
                }
            });
    }

    pub(super) fn scenes_bar(&mut self, root: &mut egui::Ui) {
        egui::Panel::top("scenes_bar")
            .min_size(64.0)
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(13, 19, 22))
                    .inner_margin(egui::Margin::symmetric(12, 5)),
            )
            .show(root, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("SCENES").color(theme::CYAN).strong())
                        .on_hover_text(&self.transport.scene_status);
                    egui::ComboBox::from_id_salt("scene_quantization")
                        .selected_text(scene_quantization_label(
                            self.project.scene_launch_quantization,
                        ))
                        .show_ui(ui, |ui| {
                            for quantization in [
                                SceneLaunchQuantization::Immediate,
                                SceneLaunchQuantization::NextStep,
                                SceneLaunchQuantization::NextBeat,
                                SceneLaunchQuantization::NextBar,
                            ] {
                                ui.selectable_value(
                                    &mut self.project.scene_launch_quantization,
                                    quantization,
                                    scene_quantization_label(quantization),
                                );
                            }
                        });
                    if ui.button("+ SCENE").clicked() {
                        let name = format!("SCENE {:02}", self.project.scenes.len() + 1);
                        let index = self.project.add_scene(name.clone());
                        self.transport.scene_status = format!("{name} ANGELEGT");
                        self.project.active_scene = Some(index);
                    }
                    if ui.button("TIMELINE").clicked() {
                        self.scene_timeline_open = true;
                    }
                    if ui
                        .add_enabled(
                            self.project.active_scene.is_some(),
                            egui::Button::new("AKTUALISIEREN"),
                        )
                        .on_hover_text("Aktuelle Kettenpatterns in der aktiven Szene speichern")
                        .clicked()
                        && let Some(index) = self.project.active_scene
                    {
                        if let Err(error) = self.project.capture_scene(index) {
                            self.transport.scene_status = format!("SZENENFEHLER · {error}");
                        } else {
                            self.transport.scene_status = "SZENE AKTUALISIERT".to_owned();
                        }
                    }
                    if ui
                        .add_enabled(
                            self.project.active_scene.is_some(),
                            egui::Button::new("DUPLIZIEREN"),
                        )
                        .on_hover_text("Aktive Szene als unabhängige Kopie anlegen")
                        .clicked()
                        && let Some(index) = self.project.active_scene
                    {
                        match self.project.duplicate_scene(index) {
                            Ok(duplicate) => {
                                if let Some(queued) = self.transport.queued_scene
                                    && queued > index
                                {
                                    self.transport.queued_scene = Some(queued + 1);
                                }
                                let name = &self.project.scenes[duplicate].name;
                                self.transport.scene_status = format!("{name} ANGELEGT");
                            }
                            Err(error) => {
                                self.transport.scene_status = format!("SZENENFEHLER · {error}");
                            }
                        }
                    }
                    if ui
                        .add_enabled(
                            self.project.active_scene.is_some() && self.project.scenes.len() > 1,
                            egui::Button::new("LÖSCHEN"),
                        )
                        .on_hover_text(if self.project.scenes.len() > 1 {
                            "Aktive Szene löschen; verwendete Szenen sind geschützt"
                        } else {
                            "Die letzte Szene kann nicht gelöscht werden"
                        })
                        .clicked()
                        && let Some(index) = self.project.active_scene
                    {
                        match self.project.remove_scene(index) {
                            Ok(active) => {
                                self.transport.queued_scene = match self.transport.queued_scene {
                                    Some(queued) if queued == index => None,
                                    Some(queued) if queued > index => Some(queued - 1),
                                    queued => queued,
                                };
                                let name = &self.project.scenes[active].name;
                                self.transport.scene_status =
                                    format!("SZENE GELÖSCHT · {name} AKTIV");
                            }
                            Err(error) => {
                                self.transport.scene_status = format!("NICHT GELÖSCHT · {error}");
                            }
                        }
                    }
                    if let Some(index) = self.project.active_scene
                        && let Some(scene) = self.project.scenes.get_mut(index)
                    {
                        // In schmalen Fenstern lässt ein kürzeres Namensfeld
                        // den Szenentasten Platz in derselben Zeile.
                        let width = if ui.ctx().content_rect().width() < NARROW_WIDTH {
                            96.0
                        } else {
                            132.0
                        };
                        ui.add_sized(
                            [width, 36.0],
                            egui::TextEdit::singleline(&mut scene.name).hint_text("Szenenname"),
                        );
                    }
                    ui.separator();
                    let scenes: Vec<(usize, String)> = self
                        .project
                        .scenes
                        .iter()
                        .enumerate()
                        .map(|(index, scene)| (index, scene.name.clone()))
                        .collect();
                    // Reicht der Rest der Zeile nicht für ein paar Szenen,
                    // beginnen die Szenen in einer neuen Zeile.
                    if ui.available_size_before_wrap().x < 80.0 {
                        ui.end_row();
                    }
                    egui::ScrollArea::horizontal()
                        .id_salt("scene_buttons")
                        .max_width(ui.available_size_before_wrap().x)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                for (index, name) in scenes {
                                    let active = self.project.active_scene == Some(index);
                                    let queued = self.transport.queued_scene == Some(index);
                                    let label = if queued {
                                        format!("{name} · NEXT")
                                    } else if active {
                                        format!("{name} · AKTIV")
                                    } else {
                                        name
                                    };
                                    if ui
                                        .add(egui::Button::new(label).fill(if active {
                                            Color32::from_rgb(35, 95, 89)
                                        } else if queued {
                                            Color32::from_rgb(79, 54, 104)
                                        } else {
                                            theme::PANEL_RAISED
                                        }))
                                        .clicked()
                                    {
                                        self.request_scene(index);
                                    }
                                }
                            });
                        });
                    // Die Statuszeile braucht Platz; in schmalen Fenstern steht
                    // sie im Tooltip von SCENES.
                    if ui.ctx().content_rect().width() >= WIDE_WIDTH {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(&self.transport.scene_status)
                                    .color(theme::MUTED)
                                    .size(9.0),
                            );
                        });
                    }
                });
                if ui.min_rect().bottom() > ui.clip_rect().bottom() {
                    ui.ctx().request_discard("toolbar height changed");
                }
            });
    }
}
