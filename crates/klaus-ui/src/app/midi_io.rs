//! MIDI-Eingang, Aufnahme, Arpeggiator-Bedienung und Sound-Ziele.

use super::*;

impl KlausApp {
    pub(super) fn poll_midi_events(&mut self) {
        while let Some(event) = self.host.poll_event() {
            match event {
                HostEvent::Ports(Port::Output, ports) => {
                    self.midi_ports = ports;
                    if self.selected_output.is_none() && self.midi_ports.len() == 1 {
                        self.selected_output = self.midi_ports.first().cloned();
                    }
                }
                HostEvent::Status(Port::Output, status) => {
                    let became_connected = !matches!(self.midi_status, MidiStatus::Connected(_))
                        && matches!(status, MidiStatus::Connected(_));
                    self.midi_status = status;
                    if became_connected {
                        self.send_automatic_sounds();
                    }
                }
                HostEvent::Ports(Port::Input, ports) => {
                    self.midi_input_ports = ports;
                    if self.selected_input.is_none() && self.midi_input_ports.len() == 1 {
                        self.selected_input = self.midi_input_ports.first().cloned();
                    }
                }
                HostEvent::Status(Port::Input, status) => self.midi_input_status = status,
                HostEvent::Input(message) => self.handle_midi_input(message),
            }
        }
    }

    pub(super) fn handle_midi_input(&mut self, message: MidiInputMessage) {
        let decoded = decode_note(message);
        let selected_chain = self.selected_chain_index();
        let arp_enabled = selected_chain
            .and_then(|index| self.project.chains.get(index))
            .is_some_and(|chain| chain.arpeggiator.enabled);
        // Im Plug-in reicht die DAW den Eingang ohnehin durch.
        if self.standalone
            && self.midi_thru
            && message.len == 3
            && (!arp_enabled || decoded.is_none())
        {
            let channel = selected_chain
                .and_then(|index| self.project.chains.get(index))
                .map_or(1, |chain| chain.route.channel.clamp(1, 16));
            let forwarded = match decoded {
                Some(NoteInput::On {
                    pitch, velocity, ..
                }) => note_on(channel, pitch, velocity),
                Some(NoteInput::Off { pitch, .. }) => note_off(channel, pitch),
                None => message.data,
            };
            self.host.send(forwarded, 3);
        }

        let Some(note) = decoded else {
            return;
        };
        match note {
            NoteInput::On {
                pitch, velocity, ..
            } => {
                self.arp.held_notes.insert(pitch);
                self.arp.velocities.insert(pitch, velocity);
                if !self.arp.note_order.contains(&pitch) {
                    self.arp.note_order.push(pitch);
                }
                if arp_enabled
                    && selected_chain
                        .and_then(|index| self.project.chains.get(index))
                        .is_some_and(|chain| chain.arpeggiator.latch)
                {
                    self.arp.latched_notes.insert(pitch);
                }
                match self.input_mode {
                    InputMode::Live => {}
                    InputMode::ChordCapture | InputMode::StepRecord => {
                        self.capture_notes.insert(pitch, velocity);
                    }
                    InputMode::QuantizedLive => self.record_quantized_note(pitch, velocity),
                }
            }
            NoteInput::Off { pitch, .. } => {
                self.arp.held_notes.remove(&pitch);
                let latch = selected_chain
                    .and_then(|index| self.project.chains.get(index))
                    .is_some_and(|chain| chain.arpeggiator.latch);
                if !latch {
                    self.arp.note_order.retain(|note| *note != pitch);
                    self.arp.velocities.remove(&pitch);
                }
                if self.arp.held_notes.is_empty()
                    && !self.capture_notes.is_empty()
                    && matches!(
                        self.input_mode,
                        InputMode::ChordCapture | InputMode::StepRecord
                    )
                {
                    self.commit_captured_chord(self.input_mode == InputMode::StepRecord);
                }
            }
        }
    }

    pub(super) fn selected_chain_index(&self) -> Option<usize> {
        self.project
            .chains
            .iter()
            .position(|chain| chain.lane_ids.contains(&self.selected_lane))
    }

    pub(super) fn commit_captured_chord(&mut self, advance: bool) {
        let notes: Vec<NoteEvent> = self
            .capture_notes
            .iter()
            .map(|(pitch, velocity)| NoteEvent {
                pitch: *pitch,
                velocity: *velocity,
                gate: 0.72,
            })
            .collect();
        self.capture_notes.clear();
        let lane = &mut self.project.lanes[self.selected_lane];
        let step = &mut lane.steps[self.selected_step];
        step.notes = notes;
        step.state = StepState::Active;
        if advance {
            self.selected_step = next_timed_index(&lane.steps, self.selected_step);
        }
    }

    pub(super) fn record_quantized_note(&mut self, pitch: u8, velocity: u8) {
        let step_index = if self.transport.engine.playing
            && self.transport.engine.lane_active[self.selected_lane]
        {
            self.transport.engine.lane_positions[self.selected_lane]
        } else {
            self.selected_step
        };
        self.selected_step = step_index;
        let step = &mut self.project.lanes[self.selected_lane].steps[step_index];
        if let Some(existing) = step.notes.iter_mut().find(|note| note.pitch == pitch) {
            existing.velocity = velocity;
        } else {
            step.notes.push(NoteEvent {
                pitch,
                velocity,
                gate: 0.72,
            });
        }
        step.state = StepState::Active;
    }

    pub(super) fn clear_arp_latch(&mut self) {
        self.arp.clear_latch();
        // Weich: Noten beenden, ohne vorausgeplante Steps zu verwerfen.
        self.host.release_notes();
        self.arp_status = "LATCH GELEERT".to_owned();
    }

    pub(super) fn render_arpeggiator_pattern(&mut self, chain_index: usize) {
        let _ = self.project.sync_active_pattern_from_lanes(chain_index);
        let Some(chain) = self.project.chains.get(chain_index).cloned() else {
            return;
        };
        let mut active_notes = self.arp.held_notes.clone();
        if chain.arpeggiator.latch {
            active_notes.extend(&self.arp.latched_notes);
        }
        let sequence = build_arp_sequence(
            &active_notes,
            &self.arp.note_order,
            chain.arpeggiator.mode,
            chain.arpeggiator.octaves,
        );
        if sequence.is_empty() {
            self.arp_status = "KEINE NOTEN ZUM RENDERN".to_owned();
            return;
        }

        let take_number = self
            .project
            .patterns
            .iter()
            .filter(|pattern| pattern.chain_id == chain.id)
            .count()
            + 1;
        let mut render_random_state = 58_u64.wrapping_add(take_number as u64);
        let mut lane_steps = vec![vec![Step::rest(); STEPS_PER_LANE]; chain.lane_ids.len()];
        for flat in 0..(chain.lane_ids.len() * STEPS_PER_LANE) {
            let lane_offset = flat / STEPS_PER_LANE;
            let step_offset = flat % STEPS_PER_LANE;
            let sequence_index = if chain.arpeggiator.mode == ArpMode::Random {
                render_random_state ^= render_random_state >> 12;
                render_random_state ^= render_random_state << 25;
                render_random_state ^= render_random_state >> 27;
                render_random_state = render_random_state.wrapping_mul(0x2545_F491_4F6C_DD1D);
                render_random_state as usize % sequence.len()
            } else {
                flat % sequence.len()
            };
            let pitch = sequence[sequence_index];
            lane_steps[lane_offset][step_offset] = Step {
                state: StepState::Active,
                notes: vec![NoteEvent {
                    pitch,
                    velocity: 100,
                    gate: chain.arpeggiator.gate,
                }],
                probability: 100,
                ratchets: chain.arpeggiator.ratchets,
                condition: None,
            };
        }
        match self.project.add_chain_pattern(
            chain_index,
            format!("ARP TAKE {take_number:02}"),
            lane_steps,
        ) {
            Ok(_) => {
                self.project.active_scene = None;
                self.arp_status = format!("ARP TAKE {take_number:02} AKTIV");
            }
            Err(error) => self.arp_status = format!("RENDER-FEHLER · {error}"),
        }
    }

    pub(super) fn send_chain_sound(&mut self, chain_index: usize) {
        if !matches!(self.midi_status, MidiStatus::Connected(_)) {
            self.sound_status = "SOUND NICHT GESENDET · MIDI OUT GETRENNT".to_owned();
            return;
        }
        let Some(chain) = self.project.chains.get(chain_index) else {
            return;
        };
        let sound = chain.route.sound.clone();
        if !sound.enabled {
            self.sound_status = format!("{} · SOUND-ZIEL IST AUS", chain.name);
            return;
        }
        let channel = chain.route.channel.clamp(1, 16);
        for (message, len) in
            sound_selection_messages(channel, sound.bank_msb, sound.bank_lsb, sound.program)
        {
            self.host.send(message, len);
        }
        self.sound_status = format!(
            "{} · BANK {}:{} · PROGRAMM {} GESENDET",
            chain.name,
            sound
                .bank_msb
                .map_or_else(|| "–".to_owned(), |value| value.to_string()),
            sound
                .bank_lsb
                .map_or_else(|| "–".to_owned(), |value| value.to_string()),
            u16::from(sound.program) + 1
        );
    }

    pub(super) fn send_automatic_sounds(&mut self) {
        let chain_indices: Vec<usize> = self
            .project
            .chains
            .iter()
            .enumerate()
            .filter_map(|(index, chain)| {
                (chain.route.sound.enabled && chain.route.sound.send_on_connect).then_some(index)
            })
            .collect();
        for chain_index in chain_indices {
            self.send_chain_sound(chain_index);
        }
    }

    /// Sichert die aktuelle Arp-Einstellung als eigenes Preset.
    pub(super) fn store_arp_preset(&mut self, preset: ArpPreset) {
        let name = preset.name.clone();
        let mut library = self.preset_library.clone();
        if let Err(error) = library.store_arp(preset) {
            self.preset_status = error;
            return;
        }
        match save_presets(&library, &self.preset_path) {
            Ok(()) => {
                self.preset_library = library;
                self.preset_name_input.clear();
                self.preset_status = format!("{name} GESICHERT");
            }
            Err(error) => self.preset_status = error,
        }
    }

    pub(super) fn remove_arp_preset(&mut self, name: &str) {
        let mut library = self.preset_library.clone();
        if !library.remove_arp(name) {
            return;
        }
        match save_presets(&library, &self.preset_path) {
            Ok(()) => {
                self.preset_library = library;
                self.preset_status = format!("{name} GELÖSCHT");
            }
            Err(error) => self.preset_status = error,
        }
    }

    /// Sichert eine Drum-Belegung als eigenes Geräteprofil und gibt der Kette
    /// die bereinigte Fassung.
    pub(super) fn store_device_profile(&mut self, chain_index: usize, profile: &DeviceProfile) {
        let mut library = self.preset_library.clone();
        let stored = match library.store_device(profile) {
            Ok(stored) => stored,
            Err(error) => {
                self.device_status = error;
                return;
            }
        };
        match save_presets(&library, &self.preset_path) {
            Ok(()) => {
                self.preset_library = library;
                if let Some(chain) = self.project.chains.get_mut(chain_index) {
                    chain.device_profile = Some(stored.clone());
                }
                self.device_name_input.clear();
                self.device_status = format!("{} GESICHERT", stored.name);
            }
            Err(error) => self.device_status = error,
        }
    }

    pub(super) fn remove_device_profile(&mut self, name: &str) {
        let mut library = self.preset_library.clone();
        if !library.remove_device(name) {
            return;
        }
        match save_presets(&library, &self.preset_path) {
            Ok(()) => {
                self.preset_library = library;
                self.device_status = format!("{name} AUS DER BIBLIOTHEK GELÖSCHT");
            }
            Err(error) => self.device_status = error,
        }
    }
}
