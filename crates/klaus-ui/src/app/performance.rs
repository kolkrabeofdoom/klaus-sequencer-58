//! Performance-Capture-Fenster mit Takes, Timeline und Schleifenblöcken.

use super::labels::*;
use super::*;

impl KlausApp {
    pub(super) fn performance_window(&mut self, ctx: &egui::Context) {
        if !self.performance_window_open {
            return;
        }
        let mut open = self.performance_window_open;
        let events = self.project.performance_timeline.clone();
        let status = self.transport.performance_status.clone();
        let capture_active = self.transport.performance_capture_active;
        let playback_active = self.transport.performance_playback_active;
        let current_pulse = self.transport.pulses;
        let last_pulse = events.last().map_or(0, |event| event.pulse);
        let takes: Vec<(usize, String)> = self
            .project
            .performance_takes
            .iter()
            .enumerate()
            .map(|(index, take)| (index, take.name.clone()))
            .collect();
        let active_take = self.project.active_performance_take;
        let mut take_name = takes
            .get(active_take)
            .map_or_else(|| "TAKE".to_owned(), |(_, name)| name.clone());
        let active_loop = self.project.active_performance_loop().cloned();
        let mut loop_enabled = active_loop.is_some();
        let mut loop_start = active_loop.as_ref().map_or(0, |block| block.start_pulse);
        let mut loop_end = active_loop
            .as_ref()
            .map_or(last_pulse.max(96), |block| block.end_pulse);
        let mut loop_passes = active_loop.as_ref().map_or(2, |block| block.passes);
        let mut toggle_capture = false;
        let mut start_playback = false;
        let mut stop_playback = false;
        let mut clear_timeline = false;
        let mut remove_event = None;
        let mut select_take = None;
        let mut add_take = false;
        let mut duplicate_take = false;
        let mut remove_take = false;
        let mut move_event = None;
        let mut selected_event = self.selected_performance_event;
        let mut take_edit = None;
        let mut zoom_edit = None;
        // Neue Pixel pro Takt nach Spreizen oder Zusammenziehen.
        let mut pinch_zoom: Option<f32> = None;
        let mut range_from = self.take_range_start + 1;
        let mut range_to = self.take_range_end.max(self.take_range_start + 1);
        let mut paste_bar = self.take_paste_bar + 1;
        let zoom = self.performance_zoom;
        let has_clipboard = self.take_clipboard.is_some();
        let editable = !capture_active && !playback_active;

        egui::Window::new("PERFORMANCE CAPTURE")
            .open(&mut open)
            .default_width(760.0)
            .default_height(560.0)
            .resizable(true)
            .frame(egui::Frame::window(&ctx.global_style()).fill(Color32::from_rgb(10, 15, 18)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(RichText::new("PERFORMANCE-TAKE").color(theme::CYAN));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("24 PPQN · {} EVENTS", events.len()))
                                .color(theme::MUTED)
                                .size(9.0),
                        );
                    });
                });
                ui.label(
                    RichText::new(
                        "Szenen, Pattern und Live-Skips werden auf der gemeinsamen Transportzeit aufgezeichnet.",
                    )
                    .color(theme::MUTED),
                );
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("TAKE").color(theme::CYAN).strong());
                    egui::ComboBox::from_id_salt("performance_take_select")
                        .selected_text(&take_name)
                        .show_ui(ui, |ui| {
                            for (index, name) in &takes {
                                if ui.selectable_label(*index == active_take, name).clicked() {
                                    select_take = Some(*index);
                                }
                            }
                        });
                    if ui
                        .add(egui::Button::new("+ NEU").min_size(egui::vec2(70.0, 30.0)))
                        .clicked()
                    {
                        add_take = true;
                    }
                    if ui
                        .add(
                            egui::Button::new("DUPLIZIEREN")
                                .min_size(egui::vec2(112.0, 30.0)),
                        )
                        .clicked()
                    {
                        duplicate_take = true;
                    }
                    if ui
                        .add_enabled(
                            takes.len() > 1,
                            egui::Button::new("LÖSCHEN").min_size(egui::vec2(88.0, 30.0)),
                        )
                        .clicked()
                    {
                        remove_take = true;
                    }
                    ui.add(
                        egui::TextEdit::singleline(&mut take_name)
                            .desired_width(170.0)
                            .hint_text("Take-Name"),
                    );
                });
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(if capture_active {
                                    "AUFNAHME BEENDEN"
                                } else {
                                    "AUFNAHME BEREIT"
                                })
                                .color(Color32::WHITE),
                            )
                            .fill(if capture_active {
                                Color32::from_rgb(92, 28, 31)
                            } else {
                                Color32::from_rgb(54, 31, 32)
                            })
                            .min_size(egui::vec2(164.0, 38.0)),
                        )
                        .clicked()
                    {
                        toggle_capture = true;
                    }
                    if ui
                        .add_enabled(
                            !events.is_empty() && !capture_active,
                            egui::Button::new(
                                RichText::new("TAKE ABSPIELEN").color(Color32::WHITE),
                            )
                                .fill(Color32::from_rgb(30, 61, 52))
                                .min_size(egui::vec2(142.0, 38.0)),
                        )
                        .clicked()
                    {
                        start_playback = true;
                    }
                    if ui
                        .add_enabled(
                            playback_active,
                            egui::Button::new(
                                RichText::new("TAKE STOPP").color(Color32::WHITE),
                            )
                                .min_size(egui::vec2(112.0, 38.0)),
                        )
                        .clicked()
                    {
                        stop_playback = true;
                    }
                    if ui
                        .add_enabled(
                            !events.is_empty() && !capture_active && !playback_active,
                            egui::Button::new("TIMELINE LEEREN"),
                        )
                        .on_hover_text("Den gespeicherten Performance-Take entfernen")
                        .clicked()
                    {
                        clear_timeline = true;
                    }
                });

                let progress = if last_pulse == 0 {
                    0.0
                } else {
                    (current_pulse as f32 / last_pulse as f32).clamp(0.0, 1.0)
                };
                let (progress_rect, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 22.0),
                    Sense::hover(),
                );
                ui.painter()
                    .rect_filled(progress_rect, 6.0, Color32::from_rgb(22, 30, 34));
                if progress > 0.0 {
                    let mut filled = progress_rect;
                    filled.max.x = filled.min.x + filled.width() * progress;
                    ui.painter().rect_filled(
                        filled,
                        6.0,
                        if capture_active {
                            theme::DANGER
                        } else {
                            theme::CYAN
                        },
                    );
                }
                ui.painter().text(
                    progress_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    format!(
                        "{} · PULS {} / {}",
                        performance_position_label(current_pulse),
                        current_pulse,
                        last_pulse
                    ),
                    egui::FontId::proportional(10.0),
                    Color32::WHITE,
                );
                ui.label(RichText::new(status).color(theme::ACID).size(9.0));
                ui.separator();

                let timeline_max = last_pulse.max(loop_end).max(96);
                egui::ScrollArea::horizontal()
                    .id_salt("performance_timeline")
                    .show(ui, |ui| {
                    let timeline_width = zoom.map_or(ui.available_width(), |pixels_per_bar| {
                        (timeline_max as f32 / 96.0 * pixels_per_bar).max(ui.available_width())
                    });
                    // Nur Tipps, kein Ziehen: Wischen scrollt weiter, Marker
                    // liegen obenauf und bleiben ziehbar.
                    let (timeline_rect, timeline_response) = ui.allocate_exact_size(
                        egui::vec2(timeline_width, 74.0),
                        Sense::click(),
                    );
                    if timeline_response.double_clicked() {
                        zoom_edit = Some(TakeZoom::Fit);
                    }
                    let pinch = ui.input(|input| input.zoom_delta());
                    if ui.rect_contains_pointer(timeline_rect) && (pinch - 1.0).abs() > 0.001 {
                        let pixels_per_bar = timeline_rect.width() / (timeline_max as f32 / 96.0);
                        pinch_zoom = Some(pixels_per_bar * pinch);
                    }
                    ui.painter().rect_filled(
                        timeline_rect,
                        5.0,
                        Color32::from_rgb(13, 21, 25),
                    );
                    let pulse_x = |pulse: u64| {
                        timeline_rect.left()
                            + timeline_rect.width() * pulse.min(timeline_max) as f32
                                / timeline_max as f32
                    };
                    for pulse in (0..=timeline_max).step_by(24) {
                        let x = pulse_x(pulse);
                        let is_bar = pulse % 96 == 0;
                        ui.painter().line_segment(
                            [egui::pos2(x, timeline_rect.top()), egui::pos2(x, timeline_rect.bottom())],
                            Stroke::new(
                                if is_bar { 1.5_f32 } else { 0.5_f32 },
                                if is_bar { theme::ORANGE } else { Color32::from_rgb(50, 65, 70) },
                            ),
                        );
                        if is_bar {
                            ui.painter().text(
                                egui::pos2(x + 4.0, timeline_rect.top() + 4.0),
                                egui::Align2::LEFT_TOP,
                                format!("{}", pulse / 96 + 1),
                                egui::FontId::monospace(9.0),
                                theme::MUTED,
                            );
                        }
                    }
                    if loop_enabled && loop_end > loop_start {
                        let loop_rect = egui::Rect::from_min_max(
                            egui::pos2(pulse_x(loop_start), timeline_rect.top() + 18.0),
                            egui::pos2(pulse_x(loop_end), timeline_rect.bottom()),
                        );
                        ui.painter().rect_filled(
                            loop_rect,
                            3.0,
                            Color32::from_rgba_unmultiplied(157, 105, 227, 38),
                        );
                    }
                    let range_rect = egui::Rect::from_min_max(
                        egui::pos2(
                            pulse_x(u64::from(range_from - 1) * 96),
                            timeline_rect.top() + 14.0,
                        ),
                        egui::pos2(pulse_x(u64::from(range_to) * 96), timeline_rect.bottom()),
                    );
                    ui.painter().rect_filled(
                        range_rect,
                        3.0,
                        Color32::from_rgba_unmultiplied(160, 220, 60, 30),
                    );
                    let paste_x = pulse_x(u64::from(paste_bar - 1) * 96);
                    ui.painter().line_segment(
                        [
                            egui::pos2(paste_x, timeline_rect.top()),
                            egui::pos2(paste_x, timeline_rect.bottom()),
                        ],
                        Stroke::new(2.0_f32, theme::VIOLET),
                    );
                    for (index, event) in events.iter().enumerate() {
                        let x = pulse_x(event.pulse);
                        let y = timeline_rect.center().y + (index % 3) as f32 * 11.0 - 11.0;
                        let marker = egui::Rect::from_center_size(
                            egui::pos2(x, y),
                            egui::vec2(30.0, 40.0),
                        );
                        let response = ui.interact(
                            marker,
                            ui.scope_id().with(("performance_event", index)),
                            Sense::click_and_drag(),
                        );
                        if !capture_active && !playback_active && response.clicked() {
                            selected_event = Some(index);
                        }
                        if !capture_active && !playback_active && response.dragged() {
                            let relative = ((response.interact_pointer_pos().map_or(x, |pos| pos.x)
                                - timeline_rect.left())
                                / timeline_rect.width())
                                .clamp(0.0, 1.0);
                            move_event = Some((index, (relative * timeline_max as f32).round() as u64));
                            selected_event = Some(index);
                        }
                        ui.painter().circle_filled(
                            egui::pos2(x, y),
                            if selected_event == Some(index) { 7.0 } else { 5.0 },
                            if selected_event == Some(index) { theme::ACID } else { theme::CYAN },
                        );
                    }
                    });
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(
                        &mut loop_enabled,
                        RichText::new("WIEDERHOLUNGSBLOCK").color(Color32::WHITE),
                    );
                    ui.label(RichText::new("START").color(theme::MUTED));
                    ui.add_sized(
                        [62.0, 30.0],
                        egui::DragValue::new(&mut loop_start).range(0..=999_999),
                    );
                    ui.label(RichText::new("ENDE").color(theme::MUTED));
                    ui.add_sized(
                        [62.0, 30.0],
                        egui::DragValue::new(&mut loop_end).range(1..=999_999),
                    );
                    ui.label(RichText::new("DURCHLÄUFE").color(theme::MUTED));
                    ui.add_sized(
                        [52.0, 30.0],
                        egui::DragValue::new(&mut loop_passes).range(2..=16),
                    );
                });
                ui.horizontal_wrapped(|ui| {
                    let tool = |ui: &mut egui::Ui, label: &str, enabled: bool| {
                        ui.add_enabled(
                            enabled,
                            egui::Button::new(RichText::new(label).size(11.0))
                                .min_size(egui::vec2(40.0, 32.0)),
                        )
                        .clicked()
                    };
                    ui.label(RichText::new("BEREICH TAKT").color(theme::ACID));
                    ui.add_sized([52.0, 30.0], egui::DragValue::new(&mut range_from).range(1..=9999));
                    ui.label(RichText::new("BIS").color(theme::MUTED));
                    ui.add_sized(
                        [52.0, 30.0],
                        egui::DragValue::new(&mut range_to).range(range_from..=9999),
                    );
                    if tool(ui, "= BLOCK", editable) {
                        take_edit = Some(TakeEdit::RangeFromLoop);
                    }
                    if tool(ui, "= GANZER TAKE", editable) {
                        take_edit = Some(TakeEdit::RangeWholeTake);
                    }
                    if tool(ui, "KOPIEREN", editable) {
                        take_edit = Some(TakeEdit::Copy);
                    }
                    if tool(ui, "BEREICH ENTFERNEN", editable) {
                        take_edit = Some(TakeEdit::RemoveRange);
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    let tool = |ui: &mut egui::Ui, label: &str, enabled: bool| {
                        ui.add_enabled(
                            enabled,
                            egui::Button::new(RichText::new(label).size(11.0))
                                .min_size(egui::vec2(40.0, 32.0)),
                        )
                        .clicked()
                    };
                    ui.label(RichText::new("ZIEL TAKT").color(theme::VIOLET));
                    ui.add_sized([52.0, 30.0], egui::DragValue::new(&mut paste_bar).range(1..=9999));
                    if tool(ui, "EINFÜGEN", editable && has_clipboard) {
                        take_edit = Some(TakeEdit::Insert);
                    }
                    if tool(ui, "ÜBERLAGERN", editable && has_clipboard) {
                        take_edit = Some(TakeEdit::Overlay);
                    }
                    ui.separator();
                    ui.label(RichText::new("ZOOM").color(theme::MUTED).size(9.0));
                    if tool(ui, "-", true) {
                        zoom_edit = Some(TakeZoom::Out);
                    }
                    if tool(ui, "+", true) {
                        zoom_edit = Some(TakeZoom::In);
                    }
                    if tool(ui, "EINPASSEN", true) {
                        zoom_edit = Some(TakeZoom::Fit);
                    }
                });
                ui.label(
                    RichText::new("MARKER ANTIPPEN UND ZIEHEN · RASTER: 24 PPQN")
                        .color(theme::MUTED)
                        .size(8.0),
                );
                ui.separator();

                if events.is_empty() {
                    ui.add_space(30.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new("NOCH KEIN TAKE")
                                .color(theme::MUTED)
                                .strong(),
                        );
                        ui.label(
                            RichText::new(
                                "Aufnahme bereit schalten, Transport starten und performen.",
                            )
                            .color(theme::MUTED)
                            .italics(),
                        );
                    });
                } else {
                    egui::ScrollArea::vertical()
                        .max_height(290.0)
                        .show(ui, |ui| {
                            for (index, event) in events.iter().enumerate() {
                                ui.horizontal(|ui| {
                                    ui.add_sized(
                                        [100.0, 24.0],
                                        egui::Label::new(
                                            RichText::new(performance_position_label(event.pulse))
                                                .color(theme::ORANGE)
                                                .monospace(),
                                        ),
                                    );
                                    ui.add_sized(
                                        [72.0, 24.0],
                                        egui::Label::new(
                                            RichText::new(format!("P {:05}", event.pulse))
                                                .color(theme::MUTED)
                                                .monospace(),
                                        ),
                                    );
                                    ui.label(
                                        RichText::new(performance_action_label(
                                            &event.action,
                                            &self.project,
                                        ))
                                        .color(Color32::WHITE),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if ui
                                            .add_enabled(
                                                !capture_active && !playback_active,
                                                egui::Button::new("X")
                                                    .min_size(egui::vec2(32.0, 30.0)),
                                            )
                                            .on_hover_text("Ereignis entfernen")
                                            .clicked()
                                        {
                                            remove_event = Some(index);
                                        }
                                    });
                                });
                                ui.separator();
                            }
                        });
                }
            });

        self.performance_window_open = open;
        self.selected_performance_event = selected_event;
        let take_management_action =
            select_take.is_some() || add_take || duplicate_take || remove_take;
        if !capture_active && !playback_active {
            if let Some(index) = select_take {
                if self.project.select_performance_take(index) {
                    self.transport.pulses = 0;
                    self.transport.performance_playback_cursor = 0;
                    self.selected_performance_event = None;
                    self.transport.performance_status =
                        format!("{} GELADEN", self.project.performance_takes[index].name);
                }
            } else if add_take {
                self.project.add_performance_take(false);
                self.transport.pulses = 0;
                self.selected_performance_event = None;
                self.transport.performance_status = "NEUER TAKE BEREIT".to_owned();
            } else if duplicate_take {
                self.project.add_performance_take(true);
                self.transport.pulses = 0;
                self.selected_performance_event = None;
                self.transport.performance_status = "TAKE DUPLIZIERT".to_owned();
            } else if remove_take && self.project.remove_active_performance_take() {
                self.transport.pulses = 0;
                self.selected_performance_event = None;
                self.transport.performance_status = "TAKE GELÖSCHT".to_owned();
            }
        }
        if !take_management_action
            && !capture_active
            && !playback_active
            && let Some(take) = self
                .project
                .performance_takes
                .get_mut(self.project.active_performance_take)
        {
            let trimmed = take_name.trim();
            if !trimmed.is_empty() {
                take.name = trimmed.chars().take(40).collect();
            }
            take.loop_block = loop_enabled.then(|| PerformanceLoop {
                start_pulse: loop_start.min(loop_end.saturating_sub(1)),
                end_pulse: loop_end.max(loop_start + 1),
                passes: loop_passes.clamp(2, 16),
            });
        }
        if !take_management_action
            && let Some((index, pulse)) = move_event
            && let Some(event) = self.project.performance_timeline.get_mut(index)
        {
            event.pulse = pulse;
            self.project
                .performance_timeline
                .sort_by_key(|event| event.pulse);
            self.project.sync_active_performance_take();
            self.transport.performance_status = format!("EREIGNIS VERSCHOBEN · PULS {pulse}");
        }
        if toggle_capture {
            if self.transport.performance_capture_active {
                self.transport.performance_capture_active = false;
                self.transport.performance_status = format!(
                    "AUFNAHME BEENDET · {} EVENTS",
                    self.project.performance_timeline.len()
                );
            } else {
                if self.transport.performance_playback_active {
                    self.stop_performance_playback();
                }
                if !self.transport.engine.playing
                    && let Some(last_event) = self.project.performance_timeline.last()
                {
                    let continuation_pulse = last_event.pulse;
                    if matches!(&last_event.action, PerformanceAction::TransportStop) {
                        self.project.performance_timeline.pop();
                        self.project.sync_active_performance_take();
                    }
                    self.transport.pulses = continuation_pulse;
                    self.transport.clock_accumulator = 0.0;
                }
                self.transport.performance_capture_active = true;
                self.mode = WorkMode::Perform;
                self.transport.performance_status = format!(
                    "AUFNAHME BEREIT · TRANSPORT STARTEN · PULS {}",
                    self.transport.pulses
                );
            }
        }
        if start_playback {
            self.start_performance_playback();
        }
        if stop_playback {
            self.stop_performance_playback();
        }
        if clear_timeline {
            self.project.performance_timeline.clear();
            self.project.sync_active_performance_take();
            self.transport.performance_playback_cursor = 0;
            self.transport.performance_status = "TIMELINE GELEERT".to_owned();
        }
        if let Some(index) = remove_event
            && index < self.project.performance_timeline.len()
        {
            self.project.performance_timeline.remove(index);
            self.project.sync_active_performance_take();
            self.transport.performance_playback_cursor = 0;
            self.transport.performance_status = "EREIGNIS ENTFERNT".to_owned();
        }
        self.take_range_start = range_from.max(1) - 1;
        self.take_range_end = range_to.max(range_from);
        self.take_paste_bar = paste_bar.max(1) - 1;
        if let Some(pixels_per_bar) = pinch_zoom {
            self.performance_zoom = Some(pixels_per_bar.clamp(8.0, 240.0));
        }
        if let Some(edit) = zoom_edit {
            self.performance_zoom = match edit {
                TakeZoom::In => Some(self.performance_zoom.unwrap_or(48.0) * 1.5),
                TakeZoom::Out => Some(self.performance_zoom.unwrap_or(48.0) / 1.5),
                TakeZoom::Fit => None,
            }
            .map(|zoom| zoom.clamp(8.0, 240.0));
        }
        if editable && let Some(edit) = take_edit {
            self.apply_take_edit(edit);
        }
    }

    /// Bearbeitet den aktiven Take in Takt-Bereichen (siehe `take_edit`).
    pub(super) fn apply_take_edit(&mut self, edit: TakeEdit) {
        let start = u64::from(self.take_range_start) * 96;
        let end = u64::from(self.take_range_end) * 96;
        let at = u64::from(self.take_paste_bar) * 96;
        let bars = format!(
            "TAKTE {}–{}",
            self.take_range_start + 1,
            self.take_range_end
        );
        let Project {
            performance_timeline,
            performance_takes,
            active_performance_take,
            ..
        } = &mut self.project;
        let mut loop_block = performance_takes
            .get(*active_performance_take)
            .and_then(|take| take.loop_block.clone());
        let status = match edit {
            TakeEdit::RangeFromLoop => {
                if let Some(block) = &loop_block {
                    self.take_range_start = (block.start_pulse / 96) as u32;
                    self.take_range_end = block.end_pulse.div_ceil(96).max(1) as u32;
                    "BEREICH = WIEDERHOLUNGSBLOCK".to_owned()
                } else {
                    "KEIN WIEDERHOLUNGSBLOCK".to_owned()
                }
            }
            TakeEdit::RangeWholeTake => {
                let last = performance_timeline.last().map_or(96, |event| event.pulse);
                self.take_range_start = 0;
                self.take_range_end = last.div_ceil(96).max(1) as u32;
                "BEREICH = GANZER TAKE".to_owned()
            }
            TakeEdit::Copy => {
                let clipboard = take_edit::copy_range(performance_timeline, start, end);
                let status = format!("{bars} KOPIERT · {} EVENTS", clipboard.events.len());
                self.take_clipboard = Some(clipboard);
                status
            }
            TakeEdit::Insert | TakeEdit::Overlay => {
                let Some(clipboard) = self.take_clipboard.clone() else {
                    self.transport.performance_status = "ZWISCHENABLAGE LEER".to_owned();
                    return;
                };
                let target = self.take_paste_bar + 1;
                if edit == TakeEdit::Insert {
                    take_edit::insert(performance_timeline, &mut loop_block, at, &clipboard);
                    format!(
                        "{} TAKTE AB TAKT {target} EINGEFÜGT",
                        clipboard.length.div_ceil(96)
                    )
                } else {
                    take_edit::overlay(performance_timeline, at, &clipboard);
                    format!("AB TAKT {target} ÜBERLAGERT")
                }
            }
            TakeEdit::RemoveRange => {
                take_edit::remove_range(performance_timeline, &mut loop_block, start, end);
                format!("{bars} ENTFERNT")
            }
        };
        if let Some(take) = performance_takes.get_mut(*active_performance_take) {
            take.loop_block = loop_block;
        }
        self.project.sync_active_performance_take();
        self.transport.performance_playback_cursor = 0;
        self.selected_performance_event = None;
        self.transport.performance_status = status;
    }
}

/// Bearbeitungen des aktiven Takes in Takt-Bereichen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TakeEdit {
    RangeFromLoop,
    RangeWholeTake,
    Copy,
    Insert,
    Overlay,
    RemoveRange,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TakeZoom {
    In,
    Out,
    Fit,
}
