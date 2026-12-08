//! Composer-Arbeitsbereich mit Clip-Bibliothek, Fahrplan und Export.

use super::*;

impl KlausApp {
    pub(super) fn composer_window(&mut self, ctx: &egui::Context) {
        if !self.composer_open {
            return;
        }
        let mut open = self.composer_open;
        let takes: Vec<(usize, String)> = self
            .project
            .performance_takes
            .iter()
            .map(|take| (take.id, take.name.clone()))
            .collect();
        let scenes: Vec<(usize, String)> = self
            .project
            .scenes
            .iter()
            .map(|scene| (scene.id, scene.name.clone()))
            .collect();
        let clips = self.project.song_clips.clone();
        let markers = self.project.song_markers.clone();
        let lanes = self.project.automation_lanes.clone();
        let lane_labels: Vec<String> = lanes
            .iter()
            .map(|lane| {
                let chain = self
                    .project
                    .chains
                    .iter()
                    .find(|chain| chain.id == lane.chain_id)
                    .map_or("KETTE FEHLT".to_owned(), |chain| chain.name.clone());
                match controller_name(lane.controller) {
                    Some(name) => format!("CC {} · {name} · {chain}", lane.controller),
                    None => format!("CC {} · {chain}", lane.controller),
                }
            })
            .collect();
        let chain_choices: Vec<(usize, String)> = self
            .project
            .chains
            .iter()
            .map(|chain| (chain.id, chain.name.clone()))
            .collect();
        let mut automation_hit = TimelineHit::default();
        let mut pinch_zoom = None;
        let mut add_lane = false;
        let mut remove_lane = false;
        let mut remove_point = false;
        let mut selected_marker = self.selected_song_marker;
        let mut zoom_action = None;
        let mut fit_width = 0.0;
        let mut add_marker = false;
        let mut remove_marker = None;
        let mut sort_markers = false;
        let mut play_from_bar = None;
        let mut add_source = None;
        let mut select_clip = self.selected_song_clip;
        let mut move_left = false;
        let mut move_right = false;
        let mut duplicate = false;
        let mut remove = false;
        let mut toggle_fullscreen = false;
        let mut play_song = false;
        let mut stop_song = false;
        let mut export_midi = false;
        let mut import_midi = false;

        egui::Window::new("K.L.A.U.S. COMPOSER")
            .open(&mut open)
            .default_width(1120.0)
            .default_height(650.0)
            .resizable(true)
            .frame(egui::Frame::window(&ctx.global_style()).fill(Color32::from_rgb(8, 13, 17)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(RichText::new("SONG-ARRANGEMENT").color(theme::ORANGE));
                    ui.label(
                        RichText::new(format!(
                            "{} CLIPS · {} TAKTE",
                            clips.len(),
                            self.project.song_length_pulses().div_ceil(96)
                        ))
                        .color(theme::MUTED),
                    );
                    if ui
                        .add_enabled(!clips.is_empty(), egui::Button::new("SONG PLAY"))
                        .clicked()
                    {
                        play_song = true;
                    }
                    if ui
                        .add_enabled(self.transport.song_playback_active, egui::Button::new("STOPP"))
                        .clicked()
                    {
                        stop_song = true;
                    }
                    if ui
                        .add_enabled(!clips.is_empty(), egui::Button::new("MIDI EXPORT"))
                        .on_hover_text("Song als Standard-MIDI-Datei speichern")
                        .clicked()
                    {
                        export_midi = true;
                    }
                    egui::ComboBox::from_id_salt("midi_export_layout")
                        .selected_text(RichText::new(self.export_layout.label()).size(10.0))
                        .show_ui(ui, |ui| {
                            for layout in ExportLayout::ALL {
                                ui.selectable_value(&mut self.export_layout, layout, layout.label());
                            }
                        });
                    ui.separator();
                    if ui
                        .button("MIDI IMPORT")
                        .on_hover_text("MIDI-Datei als neue Szene übernehmen")
                        .clicked()
                    {
                        import_midi = true;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .button(if self.composer_fullscreen {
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
                ui.label(
                    RichText::new(
                        "Takes und Szenen werden nicht destruktiv als lineare Clips angeordnet.",
                    )
                    .color(theme::MUTED),
                );
                ui.separator();

                ui.columns(2, |columns| {
                    columns[0].set_width(245.0);
                    columns[0].heading(RichText::new("BIBLIOTHEK").color(theme::CYAN));
                    columns[0].label(RichText::new("PERFORMANCE-TAKES").color(theme::MUTED));
                    egui::ScrollArea::vertical()
                        .id_salt("composer_library")
                        .max_height(230.0)
                        .show(&mut columns[0], |ui| {
                            for (id, name) in &takes {
                                if ui
                                    .add_sized(
                                        [225.0, 34.0],
                                        egui::Button::new(format!("+ TAKE · {name}")),
                                    )
                                    .clicked()
                                {
                                    add_source = Some(SongClipSource::Take { take_id: *id });
                                }
                            }
                            ui.separator();
                            ui.label(RichText::new("SZENEN").color(theme::MUTED));
                            for (id, name) in &scenes {
                                if ui
                                    .add_sized(
                                        [225.0, 34.0],
                                        egui::Button::new(format!("+ SZENE · {name}")),
                                    )
                                    .clicked()
                                {
                                    add_source = Some(SongClipSource::Scene { scene_id: *id });
                                }
                            }
                        });

                    columns[1].heading(RichText::new("FAHRPLAN").color(theme::ORANGE));
                    columns[1].horizontal_wrapped(|ui| {
                        let touch = |ui: &mut egui::Ui, label: &str| {
                            ui.add(
                                egui::Button::new(RichText::new(label).size(11.0))
                                    .min_size(egui::vec2(40.0, 32.0)),
                            )
                            .clicked()
                        };
                        ui.label(RichText::new("ZOOM").color(theme::MUTED).size(9.0));
                        if touch(ui, "-") {
                            zoom_action = Some(ZoomAction::Out);
                        }
                        if touch(ui, "+") {
                            zoom_action = Some(ZoomAction::In);
                        }
                        if touch(ui, "EINPASSEN") {
                            zoom_action = Some(ZoomAction::Fit);
                        }
                        ui.label(
                            RichText::new(format!("{:.0} PX/TAKT", self.composer_zoom))
                                .color(theme::MUTED)
                                .size(10.0),
                        );
                        ui.separator();
                        ui.label(
                            RichText::new(format!("CURSOR TAKT {}", self.composer_cursor_bar + 1))
                                .color(theme::ACID)
                                .size(10.0),
                        );
                        if touch(ui, "MARKER +") {
                            add_marker = true;
                        }
                        if ui
                            .add_enabled(
                                !clips.is_empty(),
                                egui::Button::new(RichText::new("AB CURSOR").size(11.0))
                                    .min_size(egui::vec2(40.0, 32.0)),
                            )
                            .clicked()
                        {
                            play_from_bar = Some(self.composer_cursor_bar);
                        }
                    });
                    let view = TimelineView {
                        clips: &clips,
                        markers: &markers,
                        zoom: self.composer_zoom,
                        cursor_bar: self.composer_cursor_bar,
                        playhead_pulse: self
                            .transport
                            .song_playback_active
                            .then_some(self.transport.pulses),
                        selected_clip: select_clip,
                        selected_marker,
                        lanes: &lanes,
                        lane_labels: &lane_labels,
                        selected_lane: self.selected_automation_lane,
                        selected_point: self.selected_automation_point,
                        dragging: self.automation_drag,
                    };
                    let mut timeline_width = 0.0;
                    egui::ScrollArea::horizontal()
                        .id_salt("composer_arrangement")
                        .show(&mut columns[1], |ui| {
                            timeline_width = ui.available_width();
                            let hit = song_timeline(ui, &view);
                            automation_hit = hit;
                            if hit.fit {
                                zoom_action = Some(ZoomAction::Fit);
                            }
                            if let Some(bar) = hit.bar {
                                self.composer_cursor_bar = bar;
                            }
                            if let Some(index) = hit.clip {
                                select_clip = Some(index);
                            }
                            if let Some(index) = hit.marker {
                                selected_marker = Some(index);
                                if let Some(marker) = markers.get(index) {
                                    self.composer_cursor_bar = marker.bar;
                                }
                            }
                        });
                    fit_width = timeline_width;
                    // Zwei Finger spreizen oder zusammenziehen (auch Touchpad
                    // und Strg + Mausrad) zoomen die Zeitleiste.
                    if columns[1].ui_contains_pointer() {
                        let pinch = columns[1].input(|input| input.zoom_delta());
                        if (pinch - 1.0).abs() > 0.001 {
                            pinch_zoom = Some(pinch);
                        }
                    }
                    if clips.is_empty() {
                        columns[1].label(
                            RichText::new("TAKE ODER SZENE AUS DER BIBLIOTHEK EINFÜGEN")
                                .color(theme::MUTED),
                        );
                    }
                    if let Some(index) = selected_marker
                        && let Some(marker) = self.project.song_markers.get_mut(index)
                    {
                        columns[1].horizontal_wrapped(|ui| {
                            ui.label(RichText::new("MARKER").color(theme::ORANGE));
                            ui.add(
                                egui::TextEdit::singleline(&mut marker.name).desired_width(140.0),
                            );
                            ui.label("TAKT");
                            let mut bar = marker.bar + 1;
                            if ui
                                .add(egui::DragValue::new(&mut bar).range(1..=9999))
                                .changed()
                            {
                                marker.bar = bar - 1;
                                sort_markers = true;
                            }
                            if ui
                                .add(
                                    egui::Button::new("AB MARKER")
                                        .min_size(egui::vec2(0.0, 32.0)),
                                )
                                .clicked()
                            {
                                play_from_bar = Some(marker.bar);
                            }
                            if ui
                                .add(egui::Button::new("LÖSCHEN").min_size(egui::vec2(0.0, 32.0)))
                                .clicked()
                            {
                                remove_marker = Some(index);
                            }
                        });
                    }

                    columns[1].horizontal_wrapped(|ui| {
                        ui.label(RichText::new("AUTOMATION").color(theme::VIOLET));
                        if ui
                            .add(egui::Button::new("SPUR +").min_size(egui::vec2(0.0, 32.0)))
                            .clicked()
                        {
                            add_lane = true;
                        }
                        let selected = self
                            .selected_automation_lane
                            .filter(|index| *index < self.project.automation_lanes.len());
                        if let Some(index) = selected {
                            let lane = &mut self.project.automation_lanes[index];
                            ui.label("KETTE");
                            egui::ComboBox::from_id_salt("automation_chain")
                                .selected_text(
                                    chain_choices
                                        .iter()
                                        .find(|(id, _)| *id == lane.chain_id)
                                        .map_or("KETTE FEHLT", |(_, name)| name.as_str()),
                                )
                                .show_ui(ui, |ui| {
                                    for (id, name) in &chain_choices {
                                        ui.selectable_value(&mut lane.chain_id, *id, name);
                                    }
                                });
                            ui.label("CC");
                            ui.add(egui::DragValue::new(&mut lane.controller).range(0..=127));
                            if let Some(name) = controller_name(lane.controller) {
                                ui.label(RichText::new(name).color(theme::MUTED).size(10.0));
                            }
                            if let Some(point_index) = self.selected_automation_point
                                && let Some(point) = lane.points.get_mut(point_index)
                            {
                                ui.separator();
                                ui.label(
                                    RichText::new(super::labels::performance_position_label(
                                        point.pulse,
                                    ))
                                    .color(theme::ACID)
                                    .size(10.0),
                                );
                                ui.label("WERT");
                                ui.add(egui::DragValue::new(&mut point.value).range(0..=127));
                                if ui
                                    .add(
                                        egui::Button::new("PUNKT LÖSCHEN")
                                            .min_size(egui::vec2(0.0, 32.0)),
                                    )
                                    .clicked()
                                {
                                    remove_point = true;
                                }
                            }
                            if ui
                                .add(
                                    egui::Button::new("SPUR LÖSCHEN")
                                        .min_size(egui::vec2(0.0, 32.0)),
                                )
                                .clicked()
                            {
                                remove_lane = true;
                            }
                        } else if !lanes.is_empty() {
                            ui.label(
                                RichText::new("SPUR ANTIPPEN ZUM BEARBEITEN")
                                    .color(theme::MUTED)
                                    .size(10.0),
                            );
                        }
                    });

                    columns[1].separator();
                    if let Some(index) = select_clip
                        && let Some(clip) = self.project.song_clips.get_mut(index)
                    {
                        columns[1].heading(RichText::new("CLIP-INSPECTOR").color(theme::CYAN));
                        columns[1].horizontal_wrapped(|ui| {
                            ui.label("NAME");
                            ui.add(
                                egui::TextEdit::singleline(&mut clip.name).desired_width(180.0),
                            );
                            ui.label("TAKTE");
                            ui.add(egui::DragValue::new(&mut clip.bars).range(1..=256));
                            ui.label("WIEDERHOLUNGEN");
                            ui.add(egui::DragValue::new(&mut clip.repeats).range(1..=32));
                            ui.label("TRANSPOSE");
                            ui.add(egui::DragValue::new(&mut clip.transpose).range(-24..=24));
                        });
                        columns[1].horizontal_wrapped(|ui| {
                            ui.label("ÜBERGANG");
                            ui.selectable_value(
                                &mut clip.transition,
                                ClipTransition::Legato,
                                "LEGATO",
                            );
                            ui.selectable_value(
                                &mut clip.transition,
                                ClipTransition::Restart,
                                "NEUSTART",
                            );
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
                        columns[1].label(
                            RichText::new(
                                "Transposition wirkt ausschließlich auf Melodie-Ketten; Drums bleiben standhaft.",
                            )
                            .color(theme::MUTED)
                            .size(9.0),
                        );
                    }
                });
            });

        self.composer_open = open;
        self.selected_song_clip = select_clip;
        self.selected_song_marker = selected_marker;
        if let Some(factor) = pinch_zoom {
            self.composer_zoom = (self.composer_zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        }
        if let Some(action) = zoom_action {
            let total_bars = self.project.song_length_pulses().div_ceil(96).max(1) as f32;
            self.composer_zoom = match action {
                ZoomAction::In => self.composer_zoom * 1.5,
                ZoomAction::Out => self.composer_zoom / 1.5,
                ZoomAction::Fit => (fit_width - 2.0 * TIMELINE_PADDING) / (total_bars + 1.0),
            }
            .clamp(MIN_ZOOM, MAX_ZOOM);
        }
        if add_marker {
            let index = self.project.add_song_marker(self.composer_cursor_bar, "");
            self.selected_song_marker = Some(index);
        }
        if sort_markers {
            let id = self
                .selected_song_marker
                .and_then(|index| self.project.song_markers.get(index))
                .map(|marker| marker.id);
            self.project.sort_song_markers();
            self.selected_song_marker =
                id.and_then(|id| self.project.song_markers.iter().position(|m| m.id == id));
        }
        if let Some(index) = remove_marker
            && index < self.project.song_markers.len()
        {
            self.project.song_markers.remove(index);
            self.selected_song_marker = None;
        }
        self.apply_automation_hit(automation_hit, add_lane, remove_lane, remove_point);
        if let Some(bar) = play_from_bar {
            self.start_song_playback_at(u64::from(bar) * 96);
        }
        if let Some(source) = add_source {
            self.selected_song_clip = Some(self.project.add_song_clip(source));
        }
        if let Some(index) = self.selected_song_clip {
            if move_left && index > 0 {
                self.project.song_clips.swap(index, index - 1);
                self.selected_song_clip = Some(index - 1);
            } else if move_right && index + 1 < self.project.song_clips.len() {
                self.project.song_clips.swap(index, index + 1);
                self.selected_song_clip = Some(index + 1);
            } else if duplicate && index < self.project.song_clips.len() {
                let mut copy = self.project.song_clips[index].clone();
                copy.id = self
                    .project
                    .song_clips
                    .iter()
                    .map(|clip| clip.id)
                    .max()
                    .map_or(0, |id| id + 1);
                copy.name = format!("{} KOPIE", copy.name);
                self.project.song_clips.insert(index + 1, copy);
                self.selected_song_clip = Some(index + 1);
            } else if remove && index < self.project.song_clips.len() {
                self.project.song_clips.remove(index);
                self.selected_song_clip = (!self.project.song_clips.is_empty())
                    .then_some(index.min(self.project.song_clips.len() - 1));
            }
        }
        if toggle_fullscreen {
            self.composer_fullscreen = !self.composer_fullscreen;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.composer_fullscreen));
        }
        if play_song {
            self.start_song_playback();
        }
        if stop_song {
            self.stop_transport();
        }
        if import_midi {
            self.open_midi_import();
        }
        if export_midi
            && let Some(path) = rfd::FileDialog::new()
                .add_filter("Standard MIDI File", &["mid"])
                .set_file_name(format!("{}.mid", self.project.title))
                .save_file()
        {
            let layout = self.export_layout;
            self.save_status = match export_song_as(&self.project, &path, layout) {
                Ok(()) => format!(
                    "MIDI {} GEPRÜFT + EXPORTIERT · {}",
                    layout.label(),
                    path.display()
                ),
                Err(error) => format!("MIDI-EXPORTFEHLER · {error}"),
            };
        }
    }
}

impl KlausApp {
    /// Setzt Eingaben aus der Zeitleiste und der Automations-Steuerzeile um.
    pub(super) fn apply_automation_hit(
        &mut self,
        hit: TimelineHit,
        add_lane: bool,
        remove_lane: bool,
        remove_point: bool,
    ) {
        if add_lane {
            let chain_id = self
                .selected_chain_index()
                .and_then(|index| self.project.chains.get(index))
                .or_else(|| self.project.chains.first())
                .map_or(0, |chain| chain.id);
            let index = self.project.add_automation_lane(chain_id, 74);
            self.selected_automation_lane = Some(index);
            self.selected_automation_point = None;
        }
        if let Some(lane) = hit.lane {
            if self.selected_automation_lane != Some(lane) {
                self.selected_automation_point = None;
            }
            self.selected_automation_lane = Some(lane);
        }
        if let Some((lane, pulse, value)) = hit.add_point
            && let Some(automation) = self.project.automation_lanes.get_mut(lane)
        {
            self.selected_automation_point = Some(automation.set_point(pulse, value));
        }
        if let Some((_, point)) = hit.select_point {
            self.selected_automation_point = Some(point);
        }
        if let Some((lane, point)) = hit.drag_begin {
            self.automation_drag = Some((lane, point));
            self.selected_automation_point = Some(point);
        }
        if let Some((lane, point, pulse, value)) = hit.move_point
            && let Some(automation) = self.project.automation_lanes.get_mut(lane)
            && let Some(moved) = automation.move_point(point, pulse, value)
        {
            self.automation_drag = Some((lane, moved));
            self.selected_automation_point = Some(moved);
        }
        if hit.drag_end {
            self.automation_drag = None;
        }
        if remove_point
            && let (Some(lane), Some(point)) = (
                self.selected_automation_lane,
                self.selected_automation_point,
            )
            && let Some(automation) = self.project.automation_lanes.get_mut(lane)
            && automation.remove_point(point)
        {
            self.selected_automation_point = None;
        }
        if remove_lane
            && let Some(lane) = self.selected_automation_lane
            && lane < self.project.automation_lanes.len()
        {
            self.project.automation_lanes.remove(lane);
            self.selected_automation_lane = None;
            self.selected_automation_point = None;
            self.automation_drag = None;
        }
    }
}

pub(super) const MIN_ZOOM: f32 = 4.0;
pub(super) const MAX_ZOOM: f32 = 96.0;
pub(super) const DEFAULT_ZOOM: f32 = 24.0;
const TIMELINE_PADDING: f32 = 8.0;
const RULER_HEIGHT: f32 = 22.0;
const MARKER_HEIGHT: f32 = 26.0;
const CLIP_HEIGHT: f32 = 88.0;
const ROW_GAP: f32 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ZoomAction {
    In,
    Out,
    Fit,
}

/// Alles, was die Zeitleiste zum Zeichnen braucht.
pub(super) struct TimelineView<'a> {
    pub clips: &'a [SongClip],
    pub markers: &'a [SongMarker],
    /// Pixel pro Takt.
    pub zoom: f32,
    pub cursor_bar: u32,
    pub playhead_pulse: Option<u64>,
    pub selected_clip: Option<usize>,
    pub selected_marker: Option<usize>,
    pub lanes: &'a [AutomationLane],
    /// Beschriftung je Spur, etwa „CC 74 · CUTOFF · BASS“.
    pub lane_labels: &'a [String],
    pub selected_lane: Option<usize>,
    pub selected_point: Option<usize>,
    /// Gerade gezogener Punkt (Spur, Punkt).
    pub dragging: Option<(usize, usize)>,
}

/// Was in der Zeitleiste angetippt wurde.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct TimelineHit {
    /// Doppeltipp auf Lineal, Marker- oder Clipzeile: Zoom einpassen.
    pub fit: bool,
    pub bar: Option<u32>,
    pub clip: Option<usize>,
    pub marker: Option<usize>,
    /// Angetippte Automationsspur.
    pub lane: Option<usize>,
    /// Neuer Punkt (Spur, Puls, Wert) nach einem Tipp auf freie Fläche.
    pub add_point: Option<(usize, u64, u8)>,
    /// Angetippter vorhandener Punkt (Spur, Punkt).
    pub select_point: Option<(usize, usize)>,
    /// Ziehen eines Punkts beginnt (Spur, Punkt).
    pub drag_begin: Option<(usize, usize)>,
    /// Neue Lage des gezogenen Punkts (Spur, Punkt, Puls, Wert).
    pub move_point: Option<(usize, usize, u64, u8)>,
    pub drag_end: bool,
}

/// Automationspunkte rasten auf Sechzehntel ein (6 Pulse).
pub(super) const AUTOMATION_SNAP: u64 = 6;
const LANE_HEIGHT: f32 = 64.0;
/// Wie nah ein Tipp an einem Punkt liegen muss, um ihn zu treffen.
const POINT_GRAB: f32 = 12.0;

/// Abstand der beschrifteten Takte: so groß, dass Zahlen sich nicht berühren.
pub(super) fn ruler_step(zoom: f32) -> u32 {
    [1, 2, 4, 8, 16, 32, 64, 128]
        .into_iter()
        .find(|step| *step as f32 * zoom >= 36.0)
        .unwrap_or(256)
}

/// Zeitproportionale Zeitleiste: Taktlineal, Marker, Clips und Abspielposition.
pub(super) fn song_timeline(ui: &mut egui::Ui, view: &TimelineView<'_>) -> TimelineHit {
    let pulses: u64 = view.clips.iter().map(SongClip::total_pulses).sum();
    let last_marker = view
        .markers
        .iter()
        .map(|marker| marker.bar + 1)
        .max()
        .unwrap_or(0);
    let bars = (pulses.div_ceil(96) as u32).max(last_marker).max(1) + 1;
    let zoom = view.zoom.clamp(MIN_ZOOM, MAX_ZOOM);
    let width = (bars as f32 * zoom + 2.0 * TIMELINE_PADDING).max(ui.available_width());
    let lanes_height = view.lanes.len() as f32 * (LANE_HEIGHT + ROW_GAP);
    let height = RULER_HEIGHT + MARKER_HEIGHT + CLIP_HEIGHT + 2.0 * ROW_GAP + lanes_height;
    // Die Zeitleiste selbst reagiert nur auf Tipps, damit sie per Wischen
    // scrollbar bleibt; Ziehen gibt es nur in den Automationsspuren.
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), Sense::click());
    let painter = ui.painter_at(rect);
    let x = |bar: f32| rect.left() + TIMELINE_PADDING + bar * zoom;
    let ruler = egui::Rect::from_min_size(rect.min, egui::vec2(width, RULER_HEIGHT));
    let marker_row = egui::Rect::from_min_size(
        egui::pos2(rect.left(), ruler.bottom() + ROW_GAP),
        egui::vec2(width, MARKER_HEIGHT),
    );
    let clip_row = egui::Rect::from_min_size(
        egui::pos2(rect.left(), marker_row.bottom() + ROW_GAP),
        egui::vec2(width, CLIP_HEIGHT),
    );
    painter.rect_filled(rect, 4.0, Color32::from_rgb(11, 17, 21));

    // Taktlineal
    let step = ruler_step(zoom);
    for bar in 0..=bars {
        let left = x(bar as f32);
        let labelled = bar % step == 0;
        if !labelled && zoom < 8.0 {
            continue;
        }
        painter.line_segment(
            [
                egui::pos2(left, ruler.bottom() - if labelled { 8.0 } else { 4.0 }),
                egui::pos2(left, ruler.bottom()),
            ],
            Stroke::new(1.0_f32, theme::MUTED.gamma_multiply(0.6)),
        );
        if labelled {
            painter.text(
                egui::pos2(left + 3.0, ruler.top() + 2.0),
                egui::Align2::LEFT_TOP,
                format!("{}", bar + 1),
                egui::FontId::proportional(10.0),
                theme::MUTED,
            );
        }
    }

    // Clips
    let mut start = 0_u64;
    let mut clip_rects = Vec::new();
    for (index, clip) in view.clips.iter().enumerate() {
        let end = start + clip.total_pulses();
        let clip_rect = egui::Rect::from_min_max(
            egui::pos2(x(start as f32 / 96.0) + 1.0, clip_row.top()),
            egui::pos2(x(end as f32 / 96.0) - 1.0, clip_row.bottom()),
        );
        let color = match clip.color_index % 4 {
            0 => theme::CYAN,
            1 => theme::ORANGE,
            2 => theme::VIOLET,
            _ => theme::ACID,
        };
        let selected = view.selected_clip == Some(index);
        painter.rect_filled(clip_rect, 4.0, color.gamma_multiply(0.28));
        painter.rect_stroke(
            clip_rect,
            4.0,
            Stroke::new(if selected { 3.0_f32 } else { 1.0_f32 }, color),
            egui::StrokeKind::Inside,
        );
        let source = match clip.source {
            SongClipSource::Take { .. } => "TAKE",
            SongClipSource::Scene { .. } => "SZENE",
        };
        painter.with_clip_rect(clip_rect.shrink(4.0)).text(
            clip_rect.left_top() + egui::vec2(8.0, 8.0),
            egui::Align2::LEFT_TOP,
            format!(
                "{source}\n{}\n{} TAKTE x {}",
                clip.name, clip.bars, clip.repeats
            ),
            egui::FontId::proportional(12.0),
            Color32::WHITE,
        );
        clip_rects.push(clip_rect);
        start = end;
    }

    // Marker: Fähnchen in der Markerzeile, feine Linie durch die Clips
    let mut marker_rects = Vec::new();
    for (index, marker) in view.markers.iter().enumerate() {
        let left = x(marker.bar as f32);
        let galley = painter.layout_no_wrap(
            marker.name.clone(),
            egui::FontId::proportional(11.0),
            Color32::BLACK,
        );
        let flag = egui::Rect::from_min_size(
            egui::pos2(left, marker_row.top() + 2.0),
            egui::vec2(galley.size().x + 12.0, MARKER_HEIGHT - 4.0),
        );
        let selected = view.selected_marker == Some(index);
        painter.rect_filled(
            flag,
            3.0,
            if selected {
                theme::ORANGE
            } else {
                theme::ORANGE.gamma_multiply(0.6)
            },
        );
        painter.galley(
            flag.left_top() + egui::vec2(6.0, (flag.height() - galley.size().y) / 2.0),
            galley,
            Color32::BLACK,
        );
        painter.line_segment(
            [
                egui::pos2(left, flag.bottom()),
                egui::pos2(left, clip_row.bottom()),
            ],
            Stroke::new(1.0_f32, theme::ORANGE.gamma_multiply(0.7)),
        );
        marker_rects.push(flag);
    }

    // Automationsspuren unter den Clips
    let lane_rects: Vec<egui::Rect> = (0..view.lanes.len())
        .map(|index| {
            egui::Rect::from_min_size(
                egui::pos2(
                    rect.left(),
                    clip_row.bottom() + ROW_GAP + index as f32 * (LANE_HEIGHT + ROW_GAP),
                ),
                egui::vec2(width, LANE_HEIGHT),
            )
        })
        .collect();
    let value_y = |lane_rect: &egui::Rect, value: u8| {
        lane_rect.bottom() - 4.0 - f32::from(value) / 127.0 * (LANE_HEIGHT - 8.0)
    };
    for (index, lane) in view.lanes.iter().enumerate() {
        let lane_rect = lane_rects[index];
        let selected = view.selected_lane == Some(index);
        painter.rect_filled(
            lane_rect,
            3.0,
            if selected {
                theme::VIOLET.gamma_multiply(0.18)
            } else {
                Color32::from_rgb(16, 22, 27)
            },
        );
        let points: Vec<egui::Pos2> = lane
            .points
            .iter()
            .map(|point| {
                egui::pos2(
                    x(point.pulse as f32 / 96.0),
                    value_y(&lane_rect, point.value),
                )
            })
            .collect();
        if let (Some(first), Some(last)) = (points.first(), points.last()) {
            let mut line = vec![egui::pos2(lane_rect.left(), first.y)];
            line.extend(points.iter().copied());
            line.push(egui::pos2(lane_rect.right(), last.y));
            painter.add(egui::Shape::line(line, Stroke::new(2.0_f32, theme::VIOLET)));
        }
        for (point_index, point) in points.iter().enumerate() {
            let active = selected && view.selected_point == Some(point_index);
            painter.circle_filled(
                *point,
                if active { 7.0 } else { 5.0 },
                if active { theme::ACID } else { theme::VIOLET },
            );
        }
        painter.text(
            lane_rect.left_top() + egui::vec2(TIMELINE_PADDING, 4.0),
            egui::Align2::LEFT_TOP,
            view.lane_labels.get(index).map_or("", String::as_str),
            egui::FontId::proportional(10.0),
            theme::MUTED,
        );
    }

    // Cursor und Abspielposition
    let cursor = x(view.cursor_bar as f32);
    painter.line_segment(
        [
            egui::pos2(cursor, ruler.top()),
            egui::pos2(cursor, rect.bottom()),
        ],
        Stroke::new(1.5_f32, theme::ACID),
    );
    if let Some(pulse) = view.playhead_pulse {
        let playhead = x(pulse as f32 / 96.0);
        painter.line_segment(
            [
                egui::pos2(playhead, ruler.top()),
                egui::pos2(playhead, rect.bottom()),
            ],
            Stroke::new(2.0_f32, Color32::WHITE),
        );
    }

    // Position in einer Spur → (Puls auf Sechzehntel gerastet, Wert)
    let to_point = |lane_rect: &egui::Rect, pos: egui::Pos2| {
        let bars = ((pos.x - rect.left() - TIMELINE_PADDING) / zoom).max(0.0);
        let pulse = ((bars * 96.0 / AUTOMATION_SNAP as f32).round() as u64) * AUTOMATION_SNAP;
        let value = ((lane_rect.bottom() - 4.0 - pos.y) / (LANE_HEIGHT - 8.0) * 127.0)
            .round()
            .clamp(0.0, 127.0) as u8;
        (pulse, value)
    };
    let nearest_point = |lane: usize, pos: egui::Pos2| {
        let lane_rect = lane_rects[lane];
        view.lanes[lane]
            .points
            .iter()
            .enumerate()
            .map(|(index, point)| {
                let center = egui::pos2(
                    x(point.pulse as f32 / 96.0),
                    value_y(&lane_rect, point.value),
                );
                (index, center.distance(pos))
            })
            .filter(|(_, distance)| *distance <= POINT_GRAB)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(index, _)| index)
    };

    let mut hit = TimelineHit::default();
    for (lane, lane_rect) in lane_rects.iter().enumerate() {
        let lane_response = ui.interact(
            *lane_rect,
            ui.scope_id().with(("automation_lane", lane)),
            Sense::click_and_drag(),
        );
        // Der Punkt wird dort gesucht, wo Finger oder Maus aufgesetzt haben:
        // egui meldet das Ziehen erst nach ein paar Pixeln Bewegung.
        if lane_response.drag_started()
            && let Some(pos) = ui
                .input(|input| input.pointer.press_origin())
                .or_else(|| lane_response.interact_pointer_pos())
            && let Some(point) = nearest_point(lane, pos)
        {
            hit.drag_begin = Some((lane, point));
            hit.lane = Some(lane);
        }
        if let Some((dragged_lane, point)) = view.dragging
            && dragged_lane == lane
        {
            if lane_response.dragged()
                && let Some(pos) = lane_response.interact_pointer_pos()
            {
                let (pulse, value) = to_point(lane_rect, pos);
                hit.move_point = Some((lane, point, pulse, value));
            }
            if lane_response.drag_stopped() {
                hit.drag_end = true;
            }
        }
        if lane_response.clicked()
            && let Some(pos) = lane_response.interact_pointer_pos()
        {
            hit.lane = Some(lane);
            match nearest_point(lane, pos) {
                Some(point) => hit.select_point = Some((lane, point)),
                None => {
                    let (pulse, value) = to_point(lane_rect, pos);
                    hit.add_point = Some((lane, pulse, value));
                }
            }
            return hit;
        }
    }
    if response.double_clicked()
        && response
            .interact_pointer_pos()
            .is_some_and(|pos| pos.y <= clip_row.bottom())
    {
        hit.fit = true;
    }
    if response.clicked()
        && let Some(pos) = response.interact_pointer_pos()
    {
        if let Some(index) = marker_rects.iter().rposition(|flag| flag.contains(pos)) {
            hit.marker = Some(index);
        } else {
            let bar = ((pos.x - rect.left() - TIMELINE_PADDING) / zoom)
                .floor()
                .max(0.0) as u32;
            hit.bar = Some(bar);
            hit.clip = clip_rects.iter().position(|clip| clip.contains(pos));
        }
    }
    hit
}
