//! Dialog für den MIDI-Import: Spuren den Ketten zuordnen, Starttakt wählen,
//! als neue Szene übernehmen.

use super::*;
use crate::midi_import::{self, ImportedSong};

/// Offener Importdialog mit der gelesenen Datei.
pub(super) struct MidiImportDialog {
    pub(super) file_name: String,
    pub(super) song: ImportedSong,
    /// Part je Kette; `None` = Kette bekommt ein leeres Pattern.
    pub(super) assignment: Vec<Option<usize>>,
    /// Starttakt ab 1.
    pub(super) start_bar: u32,
    pub(super) take_tempo: bool,
    pub(super) scene_name: String,
}

impl MidiImportDialog {
    pub(super) fn new(file_name: String, song: ImportedSong, project: &Project) -> Self {
        let assignment = midi_import::suggest_assignment(&song, project);
        let scene_name = file_name
            .rsplit_once('.')
            .map_or(file_name.as_str(), |(stem, _)| stem)
            .to_uppercase();
        Self {
            file_name,
            song,
            assignment,
            start_bar: 1,
            take_tempo: false,
            scene_name,
        }
    }
}

impl KlausApp {
    pub(super) fn open_midi_import(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_title("MIDI-Datei importieren")
            .add_filter("Standard MIDI File", &["mid", "midi", "smf"])
            .pick_file()
        else {
            return;
        };
        let file_name = path.file_name().map_or_else(
            || "IMPORT".to_owned(),
            |name| name.to_string_lossy().into_owned(),
        );
        let result = std::fs::read(&path)
            .map_err(|error| format!("Datei nicht lesbar: {error}"))
            .and_then(|bytes| midi_import::parse(&bytes));
        match result {
            Ok(song)
                if song.parts.iter().all(|part| part.notes.is_empty()) || song.parts.is_empty() =>
            {
                self.save_status = "MIDI-IMPORT · DATEI ENTHÄLT KEINE NOTEN".to_owned();
            }
            Ok(song) => {
                self.midi_import = Some(MidiImportDialog::new(file_name, song, &self.project));
            }
            Err(error) => self.save_status = format!("MIDI-IMPORTFEHLER · {error}"),
        }
    }

    pub(super) fn midi_import_window(&mut self, ctx: &egui::Context) {
        let Some(mut dialog) = self.midi_import.take() else {
            return;
        };
        let mut open = true;
        let mut confirm = false;
        let mut cancel = false;
        let chains: Vec<(String, usize, Chain)> = self
            .project
            .chains
            .iter()
            .map(|chain| {
                let drums = chain
                    .lane_ids
                    .first()
                    .and_then(|id| self.project.lanes.get(*id))
                    .is_some_and(|lane| lane.kind == LaneKind::Drums);
                let kind = if drums { "DRUMS" } else { "MELODIE" };
                (
                    format!("{} · {kind}", chain.name),
                    chain.lane_ids.len() * STEPS_PER_LANE,
                    chain.clone(),
                )
            })
            .collect();
        let bars = dialog.song.bars();
        let part_label = |song: &ImportedSong, index: usize| {
            let part = &song.parts[index];
            format!(
                "{} · K{} · {} NOTEN",
                part.name,
                part.channel,
                part.notes.len()
            )
        };

        egui::Window::new("MIDI IMPORT")
            .open(&mut open)
            .default_width(620.0)
            .resizable(true)
            .frame(egui::Frame::window(&ctx.global_style()).fill(Color32::from_rgb(10, 15, 18)))
            .show(ctx, |ui| {
                ui.heading(RichText::new(&dialog.file_name).color(theme::CYAN));
                let tempo = dialog
                    .song
                    .bpm
                    .map_or_else(|| "OHNE TEMPO".to_owned(), |bpm| format!("{bpm:.1} BPM"));
                ui.label(
                    RichText::new(format!(
                        "TYPE {} · {} PARTS · {bars} TAKTE · {tempo}",
                        dialog.song.format,
                        dialog.song.parts.len()
                    ))
                    .color(theme::MUTED)
                    .size(10.0),
                );
                ui.label(
                    RichText::new(
                        "Jede Kette bekommt ein neues Pattern, alle zusammen eine neue Szene. \
                         Bestehende Szenen und Pattern bleiben unangetastet.",
                    )
                    .color(theme::MUTED),
                );
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("SZENE").color(theme::ACID));
                    ui.add_sized(
                        [200.0, 30.0],
                        egui::TextEdit::singleline(&mut dialog.scene_name).char_limit(24),
                    );
                    ui.label(RichText::new("AB TAKT").color(theme::ACID));
                    ui.add_sized(
                        [60.0, 30.0],
                        egui::DragValue::new(&mut dialog.start_bar)
                            .range(1..=bars.min(u64::from(u32::MAX)) as u32),
                    );
                    if let Some(bpm) = dialog.song.bpm {
                        ui.checkbox(
                            &mut dialog.take_tempo,
                            format!("TEMPO ÜBERNEHMEN ({bpm:.0} BPM)"),
                        );
                    }
                });
                ui.add_space(6.0);
                egui::Grid::new("midi_import_assignment")
                    .num_columns(3)
                    .spacing([12.0, 8.0])
                    .striped(true)
                    .show(ui, |ui| {
                        ui.label(RichText::new("KETTE").color(theme::MUTED).size(10.0));
                        ui.label(
                            RichText::new("SPUR AUS DER DATEI")
                                .color(theme::MUTED)
                                .size(10.0),
                        );
                        ui.label(RichText::new("ÜBERNOMMEN").color(theme::MUTED).size(10.0));
                        ui.end_row();
                        for (chain_index, (label, capacity, chain)) in chains.iter().enumerate() {
                            ui.label(RichText::new(label).strong());
                            let selected = dialog.assignment.get(chain_index).copied().flatten();
                            let mut choice = selected;
                            egui::ComboBox::from_id_salt(("midi_import_chain", chain_index))
                                .width(300.0)
                                .selected_text(selected.map_or_else(
                                    || "— LEER —".to_owned(),
                                    |index| part_label(&dialog.song, index),
                                ))
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut choice, None, "— LEER —");
                                    for index in 0..dialog.song.parts.len() {
                                        ui.selectable_value(
                                            &mut choice,
                                            Some(index),
                                            part_label(&dialog.song, index),
                                        );
                                    }
                                });
                            if choice != selected
                                && let Some(slot) = dialog.assignment.get_mut(chain_index)
                            {
                                *slot = choice;
                            }
                            let summary = choice.map_or_else(
                                || "STUMM".to_owned(),
                                |index| {
                                    let result = midi_import::chain_steps(
                                        &dialog.song,
                                        &dialog.song.parts[index],
                                        chain,
                                        dialog.start_bar - 1,
                                    );
                                    format!(
                                        "{} / {} · {capacity} STEPS",
                                        result.placed,
                                        result.placed + result.skipped
                                    )
                                },
                            );
                            ui.label(RichText::new(summary).color(theme::MUTED).size(10.0));
                            ui.end_row();
                        }
                    });
                let unused: Vec<String> = (0..dialog.song.parts.len())
                    .filter(|index| !dialog.assignment.contains(&Some(*index)))
                    .map(|index| dialog.song.parts[index].name.clone())
                    .collect();
                if !unused.is_empty() {
                    ui.label(
                        RichText::new(format!("NICHT ZUGEORDNET: {}", unused.join(", ")))
                            .color(theme::ORANGE)
                            .size(10.0),
                    );
                }
                ui.label(
                    RichText::new(
                        "Gerastet auf die Step-Teilung der Kette. Eine Reihe fasst 16 Steps; \
                         verkettete Reihen entsprechend mehr. Schlagzeug auf Kanal 10 folgt dem \
                         Geräteprofil der Kette.",
                    )
                    .color(theme::MUTED)
                    .size(10.0),
                );
                ui.separator();
                ui.horizontal(|ui| {
                    let any = dialog.assignment.iter().any(Option::is_some);
                    if ui
                        .add_enabled(
                            any,
                            egui::Button::new(
                                RichText::new("ALS NEUE SZENE IMPORTIEREN").color(theme::ACID),
                            )
                            .min_size(egui::vec2(0.0, 36.0)),
                        )
                        .clicked()
                    {
                        confirm = true;
                    }
                    if ui
                        .add(egui::Button::new("ABBRECHEN").min_size(egui::vec2(0.0, 36.0)))
                        .clicked()
                    {
                        cancel = true;
                    }
                });
            });

        if confirm {
            let name = if dialog.scene_name.trim().is_empty() {
                "IMPORT".to_owned()
            } else {
                dialog.scene_name.clone()
            };
            match midi_import::import_scene(
                &mut self.project,
                &dialog.song,
                &dialog.assignment,
                dialog.start_bar - 1,
                dialog.take_tempo,
                &name,
            ) {
                Ok(report) => {
                    self.save_status = format!(
                        "MIDI IMPORTIERT · SZENE {} · {} NOTEN{}",
                        report.scene_index + 1,
                        report.placed,
                        if report.skipped > 0 {
                            format!(" · {} AUSSERHALB/OHNE GEGENSTÜCK", report.skipped)
                        } else {
                            String::new()
                        }
                    );
                }
                Err(error) => {
                    self.save_status = format!("MIDI-IMPORTFEHLER · {error}");
                    self.midi_import = Some(dialog);
                }
            }
            return;
        }
        if open && !cancel {
            self.midi_import = Some(dialog);
        }
    }
}
