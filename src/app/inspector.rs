//! Inspector für Step, Kette, Sound-Ziel und Arpeggiator.

use super::labels::*;
use super::*;

impl KlausApp {
    pub(super) fn inspector(&mut self, root: &mut egui::Ui) {
        egui::Panel::right("step_inspector")
            .exact_size(246.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(theme::PANEL).inner_margin(14.0))
            .show(root, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.heading(format!("STEP {:02}", self.selected_step + 1));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(RichText::new("ACTIVE").color(theme::CYAN).size(10.0));
                            });
                        });
                        ui.separator();

                        let lane = &mut self.project.lanes[self.selected_lane];
                        let default_pitch = lane.default_pitch();
                        let step = &mut lane.steps[self.selected_step];
                        ui.label(
                            RichText::new(&lane.name).color(theme::lane_color(self.selected_lane)),
                        );
                        ui.add_space(6.0);
                        ui.label(RichText::new("PROBABILITY").color(theme::MUTED).size(9.0));
                        ui.add(egui::Slider::new(&mut step.probability, 0..=100).suffix(" %"));
                        ui.label(RichText::new("RATCHETS").color(theme::MUTED).size(9.0));
                        ui.add(egui::Slider::new(&mut step.ratchets, 1..=8));

                        ui.label(RichText::new("BEDINGUNG").color(theme::MUTED).size(9.0));
                        ui.horizontal(|ui| {
                            if touch_choice(ui, step.condition.is_none(), "IMMER").clicked() {
                                step.condition = None;
                            }
                            if touch_choice(ui, step.condition.is_some(), "A:B").clicked()
                                && step.condition.is_none()
                            {
                                step.condition = Some(TrigCondition::new(1, 2));
                            }
                        });
                        if let Some(condition) = &mut step.condition {
                            let mut a = condition.a;
                            let mut b = condition.b;
                            ui.add(
                                egui::Slider::new(
                                    &mut b,
                                    TrigCondition::MIN_CYCLE..=TrigCondition::MAX_CYCLE,
                                )
                                .text("B · ZYKLUS"),
                            );
                            a = a.min(b);
                            ui.add(egui::Slider::new(&mut a, 1..=b).text("A · DURCHLAUF"));
                            *condition = TrigCondition::new(a, b);
                            ui.label(
                                RichText::new(format!(
                                    "{} · SPIELT IM {}. VON {} DURCHLÄUFEN",
                                    condition.label(),
                                    condition.a,
                                    condition.b
                                ))
                                .color(theme::CYAN)
                                .size(10.0),
                            );
                        }

                        let mut velocity = step.notes.first().map_or(100, |note| note.velocity);
                        ui.label(RichText::new("VELOCITY").color(theme::MUTED).size(9.0));
                        if ui.add(egui::Slider::new(&mut velocity, 1..=127)).changed() {
                            for note in &mut step.notes {
                                note.velocity = velocity;
                            }
                        }
                        let mut gate = step.notes.first().map_or(0.72, |note| note.gate);
                        ui.label(RichText::new("GATE").color(theme::MUTED).size(9.0));
                        if ui
                            .add(egui::Slider::new(&mut gate, 0.05..=1.0).suffix(" x"))
                            .changed()
                        {
                            for note in &mut step.notes {
                                note.gate = gate;
                            }
                        }

                        ui.add_space(10.0);
                        ui.label(RichText::new("STEP-STATUS").color(theme::MUTED).size(9.0));
                        ui.horizontal(|ui| {
                            if ui
                                .selectable_label(step.state == StepState::Active, "ACTIVE")
                                .clicked()
                            {
                                step.state = StepState::Active;
                                if step.notes.is_empty() {
                                    step.notes.push(crate::model::NoteEvent::new(default_pitch));
                                }
                            }
                            if ui
                                .selectable_label(step.state == StepState::Rest, "REST")
                                .clicked()
                            {
                                step.state = StepState::Rest;
                            }
                            if ui
                                .selectable_label(step.state == StepState::Skip, "SKIP")
                                .clicked()
                            {
                                step.state = StepState::Skip;
                            }
                        });

                        ui.separator();
                        ui.label(RichText::new("KETTE").color(theme::MUTED).size(9.0));
                        let mut clear_arp_latch = false;
                        let mut store_arp_preset: Option<ArpPreset> = None;
                        let mut remove_arp_preset: Option<String> = None;
                        let arp_presets = self.preset_library.all_arp_presets();
                        let device_profiles = self.preset_library.all_device_profiles();
                        let mut store_device_profile: Option<(usize, DeviceProfile)> = None;
                        let mut remove_device_profile: Option<String> = None;
                        let selected_is_drums =
                            self.project.lanes[self.selected_lane].kind == LaneKind::Drums;
                        let mut render_arp = false;
                        let mut switch_pattern = None;
                        let mut send_sound = None;
                        let mut link_with_next = false;
                        let mut split_chain = false;
                        let midi_connected = matches!(self.midi_status, MidiStatus::Connected(_));
                        let sound_status = self.sound_status.clone();
                        if let Some(chain_index) = self
                            .project
                            .chains
                            .iter()
                            .position(|chain| chain.lane_ids.contains(&self.selected_lane))
                        {
                            let can_link = self
                                .project
                                .can_link_lane_with_next(self.selected_lane);
                            let can_split = self
                                .project
                                .can_split_chain_for_lane(self.selected_lane);
                            let active_pattern_name = self
                                .project
                                .active_pattern_by_chain
                                .get(chain_index)
                                .and_then(|index| self.project.patterns.get(*index))
                                .map_or("OHNE PATTERN", |pattern| pattern.name.as_str())
                                .to_owned();
                            let pattern_count = self
                                .project
                                .patterns
                                .iter()
                                .filter(|pattern| {
                                    pattern.chain_id == self.project.chains[chain_index].id
                                })
                                .count();
                            let pattern_choices: Vec<(usize, String)> = self
                                .project
                                .patterns
                                .iter()
                                .enumerate()
                                .filter(|(_, pattern)| {
                                    pattern.chain_id == self.project.chains[chain_index].id
                                })
                                .map(|(index, pattern)| (index, pattern.name.clone()))
                                .collect();
                            let active_pattern = self
                                .project
                                .active_pattern_by_chain
                                .get(chain_index)
                                .copied();
                            let chain = &mut self.project.chains[chain_index];
                            ui.label(RichText::new(&chain.name).strong());
                            ui.label(format!(
                                "{} Steps · {} · {} Patterns",
                                chain.lane_ids.len() * 16,
                                active_pattern_name,
                                pattern_count
                            ));
                            ui.horizontal(|ui| {
                                if ui
                                    .add_enabled(
                                        can_link,
                                        egui::Button::new(RichText::new(
                                            "MIT NÄCHSTER REIHE VERKETTEN",
                                        ))
                                        .fill(Color32::from_rgb(24, 72, 74))
                                        .min_size(egui::vec2(ui.available_width(), 34.0)),
                                    )
                                    .on_hover_text(
                                        "Nur benachbarte Reihen desselben Typs können eine Kette bilden",
                                    )
                                    .clicked()
                                {
                                    link_with_next = true;
                                }
                            });
                            if ui
                                .add_enabled(
                                    can_split,
                                    egui::Button::new(RichText::new("KETTE TRENNEN"))
                                        .fill(Color32::from_rgb(82, 47, 28))
                                        .min_size(egui::vec2(ui.available_width(), 34.0)),
                                )
                                .on_hover_text(
                                    "Alle Reihen dieser Kette wieder als unabhängige 16-Step-Ketten anlegen",
                                )
                                .clicked()
                            {
                                split_chain = true;
                            }
                            egui::ComboBox::from_id_salt("chain_pattern")
                                .selected_text(&active_pattern_name)
                                .show_ui(ui, |ui| {
                                    for (pattern_index, pattern_name) in &pattern_choices {
                                        if ui
                                            .selectable_label(
                                                active_pattern == Some(*pattern_index),
                                                pattern_name,
                                            )
                                            .clicked()
                                        {
                                            switch_pattern = Some(*pattern_index);
                                        }
                                    }
                                });

                            ui.horizontal(|ui| {
                                ui.label(RichText::new("MIDI-KANAL").color(theme::MUTED).size(9.0));
                                ui.add(
                                    egui::DragValue::new(&mut chain.route.channel)
                                        .range(1..=16)
                                        .speed(0.2),
                                );
                            });
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new("SOUND-ZIEL")
                                    .color(theme::ORANGE)
                                    .size(10.0),
                            );
                            ui.checkbox(&mut chain.route.sound.enabled, "BANK + PROGRAM SENDEN");
                            if chain.route.sound.enabled {
                                ui.horizontal(|ui| {
                                    let mut enabled = chain.route.sound.bank_msb.is_some();
                                    if ui.checkbox(&mut enabled, "BANK MSB").changed() {
                                        chain.route.sound.bank_msb = enabled.then_some(0);
                                    }
                                    if let Some(value) = &mut chain.route.sound.bank_msb {
                                        ui.add(
                                            egui::DragValue::new(value)
                                                .range(0..=127)
                                                .speed(0.2),
                                        );
                                    }
                                });
                                ui.horizontal(|ui| {
                                    let mut enabled = chain.route.sound.bank_lsb.is_some();
                                    if ui.checkbox(&mut enabled, "BANK LSB").changed() {
                                        chain.route.sound.bank_lsb = enabled.then_some(0);
                                    }
                                    if let Some(value) = &mut chain.route.sound.bank_lsb {
                                        ui.add(
                                            egui::DragValue::new(value)
                                                .range(0..=127)
                                                .speed(0.2),
                                        );
                                    }
                                });
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("PROGRAMM 1–128")
                                            .color(theme::MUTED)
                                            .size(9.0),
                                    );
                                    let mut displayed_program =
                                        u16::from(chain.route.sound.program) + 1;
                                    if ui
                                        .add(
                                            egui::DragValue::new(&mut displayed_program)
                                                .range(1..=128)
                                                .speed(0.2),
                                        )
                                        .changed()
                                    {
                                        chain.route.sound.program =
                                            displayed_program.saturating_sub(1) as u8;
                                    }
                                });
                                ui.checkbox(
                                    &mut chain.route.sound.send_on_connect,
                                    "BEIM VERBINDEN SENDEN",
                                );
                                if ui
                                    .add_enabled(
                                        midi_connected,
                                        egui::Button::new("SOUND JETZT SENDEN")
                                            .fill(Color32::from_rgb(58, 39, 22)),
                                    )
                                    .on_hover_text(
                                        "Bank Select MSB, Bank Select LSB und danach Program Change senden",
                                    )
                                    .clicked()
                                {
                                    send_sound = Some(chain_index);
                                }
                                ui.label(
                                    RichText::new(&sound_status)
                                        .color(theme::MUTED)
                                        .size(8.5),
                                );
                            }
                            ui.separator();
                            ui.label(RichText::new("RICHTUNG").color(theme::MUTED).size(9.0));
                            egui::ComboBox::from_id_salt("chain_direction")
                                .selected_text(direction_label(chain.direction))
                                .show_ui(ui, |ui| {
                                    for direction in [
                                        Direction::Forward,
                                        Direction::Reverse,
                                        Direction::PingPong,
                                        Direction::Random,
                                    ] {
                                        ui.selectable_value(
                                            &mut chain.direction,
                                            direction,
                                            direction_label(direction),
                                        );
                                    }
                                });

                            ui.label(RichText::new("TEILUNG").color(theme::MUTED).size(9.0));
                            egui::ComboBox::from_id_salt("chain_division")
                                .selected_text(division_label(chain.division))
                                .show_ui(ui, |ui| {
                                    for division in [
                                        StepDivision::Quarter,
                                        StepDivision::Eighth,
                                        StepDivision::EighthTriplet,
                                        StepDivision::Sixteenth,
                                        StepDivision::SixteenthTriplet,
                                        StepDivision::ThirtySecond,
                                    ] {
                                        ui.selectable_value(
                                            &mut chain.division,
                                            division,
                                            division_label(division),
                                        );
                                    }
                                });

                            ui.label(RichText::new("SWING").color(theme::MUTED).size(9.0));
                            let mut swing_percent = chain.swing * 100.0;
                            if ui
                                .add(
                                    egui::Slider::new(&mut swing_percent, 50.0..=75.0).suffix(" %"),
                                )
                                .changed()
                            {
                                chain.swing = swing_percent / 100.0;
                            }

                            if selected_is_drums {
                                ui.separator();
                                ui.label(
                                    RichText::new("GERÄTEPROFIL").color(theme::ORANGE).size(10.0),
                                );
                                let modified = chain.device_profile.as_ref().is_some_and(|profile| {
                                    !device_profiles.iter().any(|(_, known)| known == profile)
                                });
                                let current = chain.device_profile.as_ref().map_or_else(
                                    || "STANDARD".to_owned(),
                                    |profile| {
                                        if modified {
                                            format!("{} · GEÄNDERT", profile.name)
                                        } else {
                                            profile.name.clone()
                                        }
                                    },
                                );
                                egui::ComboBox::from_id_salt("device_profile")
                                    .width(ui.available_width())
                                    .selected_text(current)
                                    .show_ui(ui, |ui| {
                                        if ui
                                            .selectable_label(
                                                chain.device_profile.is_none(),
                                                "STANDARD",
                                            )
                                            .clicked()
                                        {
                                            chain.device_profile = None;
                                            self.device_status = "STANDARD-BELEGUNG".to_owned();
                                        }
                                        for (factory, profile) in &device_profiles {
                                            let label = if *factory {
                                                format!("WERK · {}", profile.name)
                                            } else {
                                                profile.name.clone()
                                            };
                                            if ui
                                                .selectable_label(
                                                    chain.device_profile.as_ref() == Some(profile),
                                                    label,
                                                )
                                                .clicked()
                                            {
                                                chain.device_profile = Some(profile.clone());
                                                self.device_status =
                                                    format!("{} GEWÄHLT", profile.name);
                                            }
                                        }
                                    });
                                egui::CollapsingHeader::new("BELEGUNG BEARBEITEN")
                                    .id_salt("device_profile_editor")
                                    .show(ui, |ui| {
                                        if chain.device_profile.is_none()
                                            && ui
                                                .add(
                                                    egui::Button::new("STANDARD ANPASSEN")
                                                        .min_size(egui::vec2(0.0, 32.0)),
                                                )
                                                .clicked()
                                        {
                                            chain.device_profile = Some(DeviceProfile::standard());
                                        }
                                        let Some(profile) = chain.device_profile.as_mut() else {
                                            return;
                                        };
                                        let mut remove_row = None;
                                        for (row, note) in profile.drum_notes.iter_mut().enumerate()
                                        {
                                            ui.horizontal(|ui| {
                                                ui.add_sized(
                                                    [48.0, 28.0],
                                                    egui::DragValue::new(&mut note.pitch)
                                                        .range(0..=127),
                                                );
                                                ui.add_sized(
                                                    [112.0, 28.0],
                                                    egui::TextEdit::singleline(&mut note.label),
                                                );
                                                if ui
                                                    .add_sized([30.0, 28.0], egui::Button::new("X"))
                                                    .clicked()
                                                {
                                                    remove_row = Some(row);
                                                }
                                            });
                                        }
                                        if let Some(row) = remove_row {
                                            profile.drum_notes.remove(row);
                                        }
                                        if ui
                                            .add(
                                                egui::Button::new("ZEILE HINZU")
                                                    .min_size(egui::vec2(0.0, 32.0)),
                                            )
                                            .clicked()
                                        {
                                            let next = profile
                                                .drum_notes
                                                .iter()
                                                .map(|note| note.pitch.saturating_add(1))
                                                .max()
                                                .unwrap_or(36)
                                                .min(127);
                                            profile.drum_notes.push(DrumNote::new(next, ""));
                                        }
                                        ui.horizontal(|ui| {
                                            ui.add_sized(
                                                [118.0, 32.0],
                                                egui::TextEdit::singleline(
                                                    &mut self.device_name_input,
                                                )
                                                .hint_text("PROFILNAME"),
                                            );
                                            if ui
                                                .add(
                                                    egui::Button::new("SICHERN")
                                                        .min_size(egui::vec2(0.0, 32.0)),
                                                )
                                                .clicked()
                                            {
                                                let mut stored = profile.clone();
                                                if !self.device_name_input.trim().is_empty() {
                                                    stored.name = self.device_name_input.clone();
                                                }
                                                store_device_profile = Some((chain_index, stored));
                                            }
                                        });
                                        if let Some((false, known)) = device_profiles
                                            .iter()
                                            .find(|(_, known)| known.name == profile.name)
                                            && ui
                                                .add(
                                                    egui::Button::new(format!(
                                                        "{} LÖSCHEN",
                                                        known.name
                                                    ))
                                                    .min_size(egui::vec2(0.0, 32.0)),
                                                )
                                                .clicked()
                                        {
                                            remove_device_profile = Some(known.name.clone());
                                        }
                                    });
                                if !self.device_status.is_empty() {
                                    ui.label(
                                        RichText::new(&self.device_status)
                                            .color(theme::MUTED)
                                            .size(9.0),
                                    );
                                }
                            }

                            ui.separator();
                            ui.label(RichText::new("ARPEGGIATOR").color(theme::ORANGE).size(10.0));
                            ui.checkbox(&mut chain.arpeggiator.enabled, "LIVE ARP AKTIV");
                            if chain.arpeggiator.enabled {
                                ui.label(RichText::new("ARP-PRESET").color(theme::MUTED).size(9.0));
                                let current = arp_presets
                                    .iter()
                                    .find(|(_, preset)| preset.matches(&chain.arpeggiator));
                                egui::ComboBox::from_id_salt("arp_preset")
                                    .width(ui.available_width())
                                    .selected_text(current.map_or_else(
                                        || "EIGENE EINSTELLUNG".to_owned(),
                                        |(_, preset)| preset.name.clone(),
                                    ))
                                    .show_ui(ui, |ui| {
                                        for (factory, preset) in &arp_presets {
                                            let label = if *factory {
                                                format!("WERK · {}", preset.name)
                                            } else {
                                                preset.name.clone()
                                            };
                                            if ui
                                                .selectable_label(
                                                    preset.matches(&chain.arpeggiator),
                                                    label,
                                                )
                                                .clicked()
                                            {
                                                preset.apply_to(&mut chain.arpeggiator);
                                                self.preset_status =
                                                    format!("{} GELADEN", preset.name);
                                            }
                                        }
                                    });
                                ui.horizontal(|ui| {
                                    ui.add_sized(
                                        [118.0, 32.0],
                                        egui::TextEdit::singleline(&mut self.preset_name_input)
                                            .hint_text("NAME"),
                                    );
                                    if ui
                                        .add(
                                            egui::Button::new("SICHERN")
                                                .min_size(egui::vec2(0.0, 32.0)),
                                        )
                                        .clicked()
                                    {
                                        store_arp_preset = Some(ArpPreset::from_settings(
                                            &self.preset_name_input,
                                            &chain.arpeggiator,
                                        ));
                                    }
                                });
                                if let Some((false, preset)) = current
                                    && ui
                                        .add(
                                            egui::Button::new(format!("{} LÖSCHEN", preset.name))
                                                .min_size(egui::vec2(0.0, 32.0)),
                                        )
                                        .clicked()
                                {
                                    remove_arp_preset = Some(preset.name.clone());
                                }
                                if !self.preset_status.is_empty() {
                                    ui.label(
                                        RichText::new(&self.preset_status)
                                            .color(theme::MUTED)
                                            .size(9.0),
                                    );
                                }
                                egui::ComboBox::from_id_salt("arp_mode")
                                    .selected_text(arp_mode_label(chain.arpeggiator.mode))
                                    .show_ui(ui, |ui| {
                                        for mode in [
                                            ArpMode::Up,
                                            ArpMode::Down,
                                            ArpMode::UpDown,
                                            ArpMode::Random,
                                            ArpMode::AsPlayed,
                                        ] {
                                            ui.selectable_value(
                                                &mut chain.arpeggiator.mode,
                                                mode,
                                                arp_mode_label(mode),
                                            );
                                        }
                                    });
                                ui.horizontal(|ui| {
                                    ui.checkbox(&mut chain.arpeggiator.latch, "LATCH");
                                    if ui.button("LATCH LEEREN").clicked() {
                                        clear_arp_latch = true;
                                    }
                                });
                                ui.label(RichText::new("OKTAVEN").color(theme::MUTED).size(9.0));
                                ui.add(egui::Slider::new(&mut chain.arpeggiator.octaves, 1..=4));
                                ui.label(RichText::new("ARP-RATE").color(theme::MUTED).size(9.0));
                                egui::ComboBox::from_id_salt("arp_division")
                                    .selected_text(division_label(chain.arpeggiator.division))
                                    .show_ui(ui, |ui| {
                                        for division in [
                                            StepDivision::Quarter,
                                            StepDivision::Eighth,
                                            StepDivision::EighthTriplet,
                                            StepDivision::Sixteenth,
                                            StepDivision::SixteenthTriplet,
                                            StepDivision::ThirtySecond,
                                        ] {
                                            ui.selectable_value(
                                                &mut chain.arpeggiator.division,
                                                division,
                                                division_label(division),
                                            );
                                        }
                                    });
                                ui.label(
                                    RichText::new("ARP-RATCHETS").color(theme::MUTED).size(9.0),
                                );
                                ui.add(egui::Slider::new(&mut chain.arpeggiator.ratchets, 1..=8));
                                ui.label(RichText::new("ARP-GATE").color(theme::MUTED).size(9.0));
                                ui.add(
                                    egui::Slider::new(&mut chain.arpeggiator.gate, 0.05..=1.0)
                                        .suffix(" x"),
                                );
                                if ui
                                    .add_sized(
                                        [ui.available_width(), 36.0],
                                        egui::Button::new("ARP ALS NEUES PATTERN")
                                            .fill(Color32::from_rgb(54, 33, 70)),
                                    )
                                    .clicked()
                                {
                                    render_arp = true;
                                }
                                ui.label(
                                    RichText::new(&self.arp_status)
                                        .color(theme::MUTED)
                                        .size(9.0),
                                );
                            }
                        }

                        if clear_arp_latch {
                            self.clear_arp_latch();
                        }
                        if let Some(preset) = store_arp_preset {
                            self.store_arp_preset(preset);
                        }
                        if let Some(name) = remove_arp_preset {
                            self.remove_arp_preset(&name);
                        }
                        if let Some((chain_index, profile)) = store_device_profile {
                            self.store_device_profile(chain_index, &profile);
                        }
                        if let Some(name) = remove_device_profile {
                            self.remove_device_profile(&name);
                        }
                        if link_with_next {
                            self.transport.engine.stop();
                            self.midi.panic();
                            self.clear_live_skips_recorded();
                            match self.project.link_lane_with_next(self.selected_lane) {
                                Ok(()) => {
                                    self.project.active_scene = None;
                                    self.save_status = "REIHEN VERKETTET".to_owned();
                                }
                                Err(error) => self.save_status = format!("KETTENFEHLER · {error}"),
                            }
                        }
                        if split_chain {
                            self.transport.engine.stop();
                            self.midi.panic();
                            self.clear_live_skips_recorded();
                            match self.project.split_chain_for_lane(self.selected_lane) {
                                Ok(()) => {
                                    self.project.active_scene = None;
                                    self.save_status = "KETTE GETRENNT".to_owned();
                                }
                                Err(error) => self.save_status = format!("KETTENFEHLER · {error}"),
                            }
                        }
                        if let Some(chain_index) = send_sound {
                            self.send_chain_sound(chain_index);
                        }
                        if render_arp && let Some(chain_index) = self.selected_chain_index() {
                            self.render_arpeggiator_pattern(chain_index);
                        }
                        if let Some(pattern_index) = switch_pattern
                            && let Some(chain_index) = self.selected_chain_index()
                        {
                            let performance_ids = self
                                .project
                                .chains
                                .get(chain_index)
                                .zip(self.project.patterns.get(pattern_index))
                                .map(|(chain, pattern)| (chain.id, pattern.id));
                            let _ = self.project.sync_active_pattern_from_lanes(chain_index);
                            if let Err(error) =
                                self.project.apply_chain_pattern(chain_index, pattern_index)
                            {
                                self.arp_status = format!("PATTERN-FEHLER · {error}");
                            } else {
                                self.project.active_scene = None;
                                // Weich: klingende Noten beenden, ohne die bereits
                                // vorausgeplanten Steps der anderen Ketten zu verwerfen.
                                self.midi.sender().schedule_panic(Instant::now());
                                if let Some((chain_id, pattern_id)) = performance_ids {
                                    self.record_performance_action(
                                        PerformanceAction::PatternChange {
                                            chain_id,
                                            pattern_id,
                                        },
                                    );
                                }
                                self.clear_live_skips_recorded();
                            }
                        }

                        ui.add_space(12.0);
                        ui.separator();
                        ui.label(
                            RichText::new("Klaus hat die Clock.")
                                .italics()
                                .color(theme::MUTED),
                        );
                    });
            });
    }
}
