//! K.L.A.U.S. Sequencer 58 als CLAP-Plug-in (Prototyp „Klaus hört zu“).
//!
//! Noch ohne Oberfläche: Klaus spielt die Demo-Szene im Takt der DAW über
//! einen Noten-Ausgang, eine Note pro Kette auf deren MIDI-Kanal. Eingehende
//! Noten reicht er unverändert weiter, damit er in einer Instrumentenspur vor
//! dem Synth sitzen kann, ohne das Keyboard zu schlucken. Audio läuft
//! unberührt durch.

use std::sync::Arc;

use nice_plug::midi::{Channel, Key, VoiceID};
use nice_plug::prelude::*;

use klaus_core::model::Project;

pub mod player;

use player::{Block, OutEvent, Player};

pub struct Klaus {
    params: Arc<KlausParams>,
    player: Player,
    /// Vorab reservierte Puffer, damit der Audio-Thread nicht allokiert.
    generated: Vec<OutEvent>,
    merged: Vec<PluginNoteEvent<Self>>,
}

/// Noch keine Host-Parameter; die kommen mit v2.0.
#[derive(Params, Default)]
struct KlausParams {}

/// Das Projekt, mit dem das Plug-in startet: die Demo-Szene, nicht der
/// Demo-Song, damit Klaus sein Pattern loopt.
pub fn demo_project() -> Project {
    let mut project = Project::demo();
    project.song_clips.clear();
    project
}

impl Default for Klaus {
    fn default() -> Self {
        Self {
            params: Arc::new(KlausParams::default()),
            player: Player::new(demo_project()),
            generated: Vec::with_capacity(1024),
            merged: Vec::with_capacity(2048),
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
    type Editor = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let transport = context.transport();
        let block = Block {
            playing: transport.playing,
            tempo: transport.tempo,
            pos_beats: transport.pos_beats(),
            loop_beats: transport.loop_range_beats(),
            samples: buffer.samples() as u32,
            sample_rate: f64::from(transport.sample_rate),
        };

        self.generated.clear();
        self.player.process(&block, &mut self.generated);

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
        while let Some(incoming) = context.next_event() {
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
