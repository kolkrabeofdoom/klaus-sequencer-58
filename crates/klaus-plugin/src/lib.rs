//! K.L.A.U.S. Sequencer 58 als CLAP-Plug-in.
//!
//! Klaus spielt im Takt der DAW über einen Noten-Ausgang, jede Kette auf
//! ihrem MIDI-Kanal, und bringt seine gewohnte Oberfläche mit. Eingehende
//! Noten reicht er unverändert weiter, damit er in einer Instrumentenspur vor
//! dem Synth sitzen kann, ohne das Keyboard zu schlucken. Audio läuft
//! unberührt durch.

use std::sync::Arc;

use nice_plug::midi::{Channel, Key, VoiceID};
use nice_plug::prelude::*;

use klaus_core::model::{LANE_COUNT, Project};

pub mod arp;
pub mod bridge;
pub mod editor;
pub mod player;
pub mod store;

use arp::{ArpRunner, InputNote};
use bridge::{Bridge, Feedback};
use player::{Block, OutEvent, Player};
use store::{ProjectStore, start_project};

pub struct Klaus {
    params: Arc<KlausParams>,
    /// Hinter einer Box, damit ein neu geladenes Projekt per Zeigertausch
    /// übernommen werden kann.
    player: Box<Player>,
    /// Verbindung zum Plug-in-Fenster.
    bridge: Arc<Bridge>,
    editor_state: Arc<nice_plug_egui::EguiEditorState>,
    /// Vorab reservierte Puffer, damit der Audio-Thread nicht allokiert.
    generated: Vec<OutEvent>,
    merged: Vec<PluginNoteEvent<Self>>,
    incoming: Vec<PluginNoteEvent<Self>>,
    inputs: Vec<InputNote>,
    /// Der Arpeggiator, gefüttert vom Noten-Eingang der DAW.
    arp: ArpRunner,
    /// Zuletzt gesehener Wert des Szenen-Parameters; nur Änderungen starten.
    last_scene_param: i32,
    /// Zuletzt von der DAW gemeldetes Tempo, für „Frei laufen“.
    last_tempo: Option<f64>,
}

/// Was die DAW automatisieren kann, dazu das Projekt, das als Text im
/// DAW-Projekt mitreist.
#[derive(Params)]
pub struct KlausParams {
    #[persist = "project"]
    pub project: ProjectStore,
    /// Szene starten: 0 heißt „nichts tun“, 1 die erste Szene usw. Eine
    /// Änderung startet die Szene wie ein Klick in der Szenenleiste.
    #[id = "scene"]
    pub scene: IntParam,
    /// Halbtöne für alle Melodie-Reihen.
    #[id = "transpose"]
    pub transpose: IntParam,
    /// Steht die DAW, spielt Klaus im zuletzt gemeldeten Tempo weiter.
    #[id = "free_run"]
    pub free_run: BoolParam,
    /// Reihen 1 bis 8 stummschalten.
    #[nested(array, group = "Stumm")]
    pub mutes: [MuteParam; LANE_COUNT],
}

#[derive(Params)]
pub struct MuteParam {
    #[id = "mute"]
    pub muted: BoolParam,
}

impl Default for MuteParam {
    fn default() -> Self {
        Self {
            muted: BoolParam::new("Stumm", false),
        }
    }
}

impl KlausParams {
    fn new(project: ProjectStore) -> Self {
        Self {
            project,
            scene: IntParam::new("Szene", 0, IntRange::Linear { min: 0, max: 32 })
                .with_value_to_string(Arc::new(|value| {
                    if value == 0 {
                        "-".to_owned()
                    } else {
                        value.to_string()
                    }
                }))
                .with_string_to_value(Arc::new(|text| match text.trim() {
                    "-" | "" => Some(0),
                    other => other.parse().ok(),
                })),
            transpose: IntParam::new("Transposition", 0, IntRange::Linear { min: -24, max: 24 })
                .with_unit(" HT"),
            free_run: BoolParam::new("Frei laufen", false),
            mutes: Default::default(),
        }
    }
}

/// Das Projekt, mit dem das Plug-in startet: die Demo-Szene, nicht der
/// Demo-Song, damit Klaus sein Pattern loopt.
pub fn demo_project() -> Project {
    let mut project = Project::demo();
    project.song_clips.clear();
    project
}

impl Default for Klaus {
    fn default() -> Self {
        let project = start_project();
        let store = ProjectStore::with_project(&project);
        Self {
            params: Arc::new(KlausParams::new(store.clone())),
            player: Box::new(Player::new(project)),
            bridge: Bridge::new(store),
            editor_state: editor::default_state(),
            generated: Vec::with_capacity(1024),
            merged: Vec::with_capacity(2048),
            incoming: Vec::with_capacity(1024),
            inputs: Vec::with_capacity(1024),
            arp: ArpRunner::default(),
            last_scene_param: 0,
            last_tempo: None,
        }
    }
}

fn to_note_event(event: OutEvent) -> Option<PluginNoteEvent<Klaus>> {
    let [status, data1, data2] = event.data;
    let channel = status & 0x0F;
    let timing = event.timing;
    match status & 0xF0 {
        0x90 if data2 > 0 => Some(NoteEvent::NoteOn {
            timing,
            voice_id: VoiceID::Wildcard,
            channel: Channel::Number(channel),
            key: Key::Number(data1),
            velocity: f32::from(data2) / 127.0,
        }),
        0x80 | 0x90 => Some(NoteEvent::NoteOff {
            timing,
            voice_id: VoiceID::Wildcard,
            channel: Channel::Number(channel),
            key: Key::Number(data1),
            velocity: 0.0,
        }),
        0xB0 => Some(NoteEvent::MidiCC {
            timing,
            channel,
            cc: data1,
            value: f32::from(data2) / 127.0,
        }),
        0xC0 => Some(NoteEvent::MidiProgramChange {
            timing,
            channel,
            program: data1,
        }),
        _ => None,
    }
}

impl Plugin for Klaus {
    const NAME: &'static str = "K.L.A.U.S. Sequencer 58";
    const VENDOR: &'static str = "kolkrabeofdoom";
    const URL: &'static str = "https://github.com/kolkrabeofdoom/klaus-sequencer-58";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    // Stereo rein und raus, unverändert durchgereicht; manche DAWs mögen
    // Plug-ins ohne Audio-Port nicht in Instrumentenspuren.
    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[
        AudioIOLayout {
            main_input_channels: NonZeroU32::new(2),
            main_output_channels: NonZeroU32::new(2),
            aux_input_ports: &[],
            aux_output_ports: &[],
            names: PortNames::const_default(),
        },
        AudioIOLayout {
            main_input_channels: None,
            main_output_channels: None,
            aux_input_ports: &[],
            aux_output_ports: &[],
            names: PortNames::const_default(),
        },
    ];

    const MIDI_INPUT: MidiConfig = MidiConfig::MidiCCs;
    const MIDI_OUTPUT: MidiConfig = MidiConfig::MidiCCs;

    type SysExMessage = ();
    type BackgroundTask = ();
    type Editor = nice_plug_egui::EguiEditor<editor::KlausEditor>;

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Self::Editor> {
        editor::create(
            self.editor_state.clone(),
            self.bridge.clone(),
            self.params.clone(),
        )
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let transport = context.transport();
        if transport.tempo.is_some() {
            self.last_tempo = transport.tempo;
        }
        // „Frei laufen“: Steht die DAW, zählt Klaus selbst weiter. Startet
        // sie wieder, meldet sie eine andere Position, und der Player setzt
        // sich still darauf.
        let free_running = !transport.playing && self.params.free_run.value();
        let block = if free_running {
            Block {
                playing: true,
                tempo: self.last_tempo,
                pos_beats: None,
                loop_beats: None,
                samples: buffer.samples() as u32,
                sample_rate: f64::from(transport.sample_rate),
            }
        } else {
            Block {
                playing: transport.playing,
                tempo: transport.tempo,
                pos_beats: transport.pos_beats(),
                loop_beats: transport.loop_range_beats(),
                samples: buffer.samples() as u32,
                sample_rate: f64::from(transport.sample_rate),
            }
        };

        self.generated.clear();
        // Eingang zuerst lesen: Der Arpeggiator braucht seine Noten mit
        // Sample-Position, das Fenster bekommt sie für die Aufnahme.
        self.incoming.clear();
        self.inputs.clear();
        while let Some(event) = context.next_event() {
            match event {
                NoteEvent::NoteOn {
                    timing,
                    channel: Channel::Number(channel),
                    key: Key::Number(key),
                    velocity,
                    ..
                } => {
                    let velocity = ((velocity * 127.0).round() as u8).clamp(1, 127);
                    let key = key.min(127);
                    self.bridge
                        .push_input([0x90 | (channel & 0x0F), key, velocity]);
                    self.inputs.push(InputNote {
                        timing,
                        on: true,
                        pitch: key,
                        velocity,
                    });
                }
                NoteEvent::NoteOff {
                    timing,
                    channel: Channel::Number(channel),
                    key: Key::Number(key),
                    ..
                } => {
                    let key = key.min(127);
                    self.bridge.push_input([0x80 | (channel & 0x0F), key, 0]);
                    self.inputs.push(InputNote {
                        timing,
                        on: false,
                        pitch: key,
                        velocity: 0,
                    });
                }
                _ => {}
            }
            self.incoming.push(event);
        }

        // Hat die DAW einen gespeicherten Zustand geladen, wartet ein neuer
        // Player: Noten des alten beenden, dann tauschen.
        if let Some(mut fresh) = self.params.project.take_pending() {
            self.player.process(
                &Block {
                    playing: false,
                    ..block
                },
                &mut self.generated,
            );
            std::mem::swap(&mut self.player, &mut fresh);
            self.params.project.retire(fresh);
        }
        // Aus dem Fenster: bearbeitetes Projekt, Panik, Vorhören.
        if let Some(edited) = self.bridge.take_edited() {
            let old = self.player.replace_project(edited, &mut self.generated);
            self.bridge.retire(old);
        }
        if self.bridge.take_panic() {
            self.player.release_notes(&mut self.generated);
            self.arp.clear(&mut self.generated);
            for channel in 0..16 {
                self.generated.push(OutEvent {
                    timing: 0,
                    data: [0xB0 | channel, 123, 0],
                });
            }
        } else if self.bridge.take_release() {
            // Weiche Panik und „Latch leeren“ aus dem Fenster.
            self.player.release_notes(&mut self.generated);
            self.arp.clear(&mut self.generated);
        }
        // Szenen aus Fenster und Automation, Parameter der DAW.
        if let Some(scene) = self.bridge.take_scene_request() {
            self.player.request_scene(scene);
        }
        let scene_param = self.params.scene.value();
        if scene_param != self.last_scene_param {
            self.last_scene_param = scene_param;
            if scene_param > 0 {
                self.player.request_scene(scene_param as usize - 1);
            }
        }
        self.player.transpose = self.params.transpose.value() as i8;
        for (muted, param) in self.player.param_mutes.iter_mut().zip(&self.params.mutes) {
            *muted = param.muted.value();
        }
        while let Some((data, len)) = self.bridge.take_live() {
            if len >= 2 {
                self.generated.push(OutEvent { timing: 0, data });
            }
        }
        self.player.process(&block, &mut self.generated);

        // Arpeggiator auf der gewählten Kette: Er bekommt die Eingangsnoten,
        // und die gehen dann nicht zusätzlich durch.
        let arp_chain = self.bridge.arp_chain(&self.player.project);
        let arp_active = ArpRunner::active(&self.player.project, arp_chain);
        // Gehaltene Tasten merkt er sich immer, wie in der App; spielen tut
        // er nur, wenn er auf der Kette eingeschaltet ist.
        self.arp.process(
            &self.player.project,
            arp_chain,
            &self.inputs,
            block.samples,
            block.sample_rate,
            &mut self.generated,
        );
        // Alles Eigene zeitlich ordnen; instabil, aber mit eindeutigem
        // Schlüssel, weil die stabile Sortierung Speicher anfordern würde.
        self.generated.sort_unstable_by_key(|event| {
            (
                event.timing,
                event.data[0] & 0xF0 == 0x90 && event.data[2] > 0,
                event.data,
            )
        });
        self.bridge.publish(Feedback {
            free_running,
            tempo: self.player.project.bpm,
            active_scene: self.player.project.active_scene,
            queued_scene: self.player.transport.queued_scene,
            ..Feedback::from_engine(self.player.engine_view())
        });

        // Eingehende und eigene Ereignisse zeitlich sortiert zusammenführen;
        // CLAP verlangt aufsteigende Zeitpunkte. Beide Folgen sind schon
        // sortiert, also reicht ein Reißverschluss ohne Sortieren und ohne
        // Speicheranforderung.
        self.merged.clear();
        let mut generated = self
            .generated
            .iter()
            .copied()
            .filter_map(to_note_event)
            .peekable();
        for incoming in self.incoming.drain(..) {
            let is_note = matches!(
                incoming,
                NoteEvent::NoteOn { .. } | NoteEvent::NoteOff { .. }
            );
            if arp_active && is_note {
                continue;
            }
            while let Some(own) = generated.next_if(|own| own.timing() < incoming.timing()) {
                self.merged.push(own);
            }
            self.merged.push(incoming);
        }
        self.merged.extend(generated);
        for event in self.merged.drain(..) {
            // Ist der Ausgabepuffer der DAW voll, geht die Nachricht verloren;
            // bei ein paar Dutzend Noten pro Block kommt das nicht vor.
            let _ = context.try_send_event(event);
        }

        ProcessStatus::KeepAlive
    }
}

impl ClapPlugin for Klaus {
    const CLAP_ID: &'static str = "io.github.kolkrabeofdoom.klaus-sequencer-58";
    const CLAP_DESCRIPTION: Option<&'static str> =
        Some("Polyphoner kosmischer MIDI-Step-Sequencer");
    const CLAP_MANUAL_URL: Option<&'static str> = Some(Self::URL);
    const CLAP_SUPPORT_URL: Option<&'static str> =
        Some("https://github.com/kolkrabeofdoom/klaus-sequencer-58/issues");
    const CLAP_FEATURES: &'static [ClapFeature] = &[ClapFeature::NoteEffect, ClapFeature::Utility];
}

nice_export_clap!(Klaus);
