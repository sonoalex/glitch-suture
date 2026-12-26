//! Glitch Suture plugin: wraps `glitch-core` as a CLAP and VST3 effect.

// Triggered inside nih-plug's `nih_export_vst3!` expansion (vst3-com vtables), not our code.
#![allow(semicolon_in_expressions_from_non_local_macros)]

use glitch_core::{Engine, Scope, Transport, PATTERNS};
use nih_plug::prelude::*;
use std::num::NonZeroU32;
use std::sync::Arc;

mod compat;
#[cfg(feature = "demo")]
mod demo;
mod editor;
mod params;
mod patterns;
mod widgets;

pub use params::GlitchParams;

/// Holding this note (C1 in Live) plays pattern A, the next one B, and so on.
pub const FIRST_NOTE: u8 = 36;
/// Holding the note after the last pattern (G#1 in Live) plays the fill.
pub const FILL_NOTE: u8 = FIRST_NOTE + PATTERNS as u8;

pub struct GlitchSuture {
    params: Arc<GlitchParams>,
    scope: Arc<Scope>,
    engine: Engine,
    /// The second channel of a mono track: the engine always runs in stereo.
    spare: Vec<f32>,
    /// Pattern notes held down, one bit each, and the last one pressed.
    held: u8,
    last_note: u8,
    fill_held: bool,
    #[cfg(feature = "demo")]
    demo: demo::Demo,
}

impl Default for GlitchSuture {
    fn default() -> Self {
        Self {
            params: Arc::default(),
            scope: Arc::default(),
            engine: Engine::new(44_100.0),
            spare: Vec::new(),
            held: 0,
            last_note: 0,
            fill_held: false,
            #[cfg(feature = "demo")]
            demo: demo::Demo::default(),
        }
    }
}

const STEREO: NonZeroU32 = NonZeroU32::new(2).unwrap();
const MONO: NonZeroU32 = NonZeroU32::new(1).unwrap();

const fn layout(channels: NonZeroU32) -> AudioIOLayout {
    AudioIOLayout {
        main_input_channels: Some(channels),
        main_output_channels: Some(channels),
        ..AudioIOLayout::const_default()
    }
}

impl GlitchSuture {
    /// The pattern to play: a held note wins over the parameter.
    fn pattern(&self) -> usize {
        if self.held & 1 << self.last_note != 0 {
            self.last_note as usize
        } else if self.held != 0 {
            self.held.trailing_zeros() as usize
        } else {
            self.params.pattern_index()
        }
    }

    fn note(&mut self, note: u8, down: bool) {
        if note == FILL_NOTE {
            self.fill_held = down;
        }
        let i = note.wrapping_sub(FIRST_NOTE);
        if i as usize >= PATTERNS {
            return;
        }
        if down {
            self.held |= 1 << i;
            self.last_note = i;
        } else {
            self.held &= !(1 << i);
        }
    }
}

impl Plugin for GlitchSuture {
    const NAME: &'static str = "Glitch Suture";
    const VENDOR: &'static str = "Glitch Suture";
    const URL: &'static str = "";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[layout(STEREO), layout(MONO)];

    const MIDI_INPUT: MidiConfig = MidiConfig::Basic;

    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        editor::create(self.params.clone(), self.scope.clone())
    }

    fn initialize(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl InitContext<Self>,
    ) -> bool {
        // Zero latency, so there is nothing to report to the host.
        self.engine = Engine::new(buffer_config.sample_rate);
        self.spare = vec![0.0; buffer_config.max_buffer_size as usize];
        true
    }

    fn reset(&mut self) {
        self.engine.reset();
        self.held = 0;
        self.fill_held = false;
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        #[cfg(feature = "demo")]
        self.demo.fill(buffer, context.transport());

        let params = self.params.clone();
        // The display costs nothing while the window is closed.
        let scope = params.editor_state.is_open().then(|| self.scope.clone());

        let samples = buffer.samples();
        let mut spare = std::mem::take(&mut self.spare);
        let (left, right): (&mut [f32], &mut [f32]) = match buffer.as_slice() {
            [l, r] => (l, r),
            [m] => {
                let spare = &mut spare[..samples];
                spare.copy_from_slice(m);
                (m, spare)
            }
            _ => return ProcessStatus::Normal,
        };

        let host = context.transport();
        let mut transport = Transport {
            playing: host.playing,
            bpm: host.tempo.unwrap_or(120.0),
            beat: host.pos_beats(),
        };
        let beats_per_sample = transport.bpm / 60.0 / host.sample_rate as f64;

        let mut at = 0;
        while at < samples {
            // Up to the next note, sample-accurate.
            let event = context.next_event();
            let end = event
                .as_ref()
                .map_or(samples, |e| (e.timing() as usize).clamp(at, samples));
            if end > at {
                let pattern = self.pattern();
                let mut set = params.settings(pattern);
                if self.fill_held {
                    set.fill = Some(params.fill_kind());
                }
                if let Some(scope) = &scope {
                    scope.set_pattern(pattern);
                }
                self.engine.process(
                    &mut left[at..end],
                    &mut right[at..end],
                    &set,
                    transport,
                    params.patterns.grid(pattern),
                    scope.as_deref(),
                );
                if let Some(beat) = &mut transport.beat {
                    *beat += (end - at) as f64 * beats_per_sample;
                }
            }
            match event {
                Some(NoteEvent::NoteOn { note, velocity, .. }) => self.note(note, velocity > 0.0),
                Some(NoteEvent::NoteOff { note, .. }) => self.note(note, false),
                _ => {}
            }
            at = end;
        }
        // Notes on the very last sample, so none is left hanging.
        while let Some(event) = context.next_event() {
            match event {
                NoteEvent::NoteOn { note, velocity, .. } => self.note(note, velocity > 0.0),
                NoteEvent::NoteOff { note, .. } => self.note(note, false),
                _ => {}
            }
        }
        self.spare = spare;
        // The echoes of Dub go on after the sound has stopped.
        ProcessStatus::KeepAlive
    }
}

impl ClapPlugin for GlitchSuture {
    const CLAP_ID: &'static str = "dev.kicksurgeon.glitchsuture";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("Open-source glitch sequencer");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Stereo,
        ClapFeature::Mono,
        ClapFeature::Glitch,
    ];
}

impl Vst3Plugin for GlitchSuture {
    const VST3_CLASS_ID: [u8; 16] = *b"GlitchSutureGls1";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
        &[Vst3SubCategory::Fx, Vst3SubCategory::Modulation];
}

nih_export_clap!(GlitchSuture);
nih_export_vst3!(GlitchSuture);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_note_wins_over_the_parameter() {
        let mut p = GlitchSuture::default();
        assert_eq!(p.pattern(), 0);
        p.note(FIRST_NOTE + 3, true);
        p.note(FIRST_NOTE + 7, true);
        assert_eq!(p.pattern(), 7);
        p.note(FIRST_NOTE + 7, false);
        assert_eq!(p.pattern(), 3, "back to the one still held");
        p.note(FIRST_NOTE + 3, false);
        assert_eq!(p.pattern(), 0);
        // Other keys do nothing.
        p.note(FIRST_NOTE - 1, true);
        p.note(FILL_NOTE + 1, true);
        assert_eq!(p.pattern(), 0);
        assert!(!p.fill_held);
        // The one after H is the fill, whatever pattern plays.
        p.note(FILL_NOTE, true);
        assert!(p.fill_held && p.pattern() == 0);
        p.note(FILL_NOTE, false);
        assert!(!p.fill_held);
    }
}
