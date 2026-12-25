//! Parameters. IDs, types and enum orders must never change once released: see `compat`.

use crate::patterns::PatternBank;
use glitch_core::fx::*;
use glitch_core::{Settings, FACTORY_NAMES, LANES, PATTERNS};
use nih_plug::prelude::*;
use nih_plug_vizia::ViziaState;
use std::sync::Arc;

/// Note lengths, from long to short.
#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rate {
    #[id = "4"]
    #[name = "1/4"]
    Quarter,
    #[id = "8d"]
    #[name = "1/8D"]
    EighthDotted,
    #[id = "8"]
    #[name = "1/8"]
    Eighth,
    #[id = "8t"]
    #[name = "1/8T"]
    EighthTriplet,
    #[id = "16"]
    #[name = "1/16"]
    Sixteenth,
    #[id = "16t"]
    #[name = "1/16T"]
    SixteenthTriplet,
    #[id = "32"]
    #[name = "1/32"]
    ThirtySecond,
    #[id = "32t"]
    #[name = "1/32T"]
    ThirtySecondTriplet,
    #[id = "64"]
    #[name = "1/64"]
    SixtyFourth,
}

impl Rate {
    /// In steps of a sixteenth.
    pub fn steps(self) -> f64 {
        match self {
            Rate::Quarter => 4.0,
            Rate::EighthDotted => 3.0,
            Rate::Eighth => 2.0,
            Rate::EighthTriplet => 4.0 / 3.0,
            Rate::Sixteenth => 1.0,
            Rate::SixteenthTriplet => 2.0 / 3.0,
            Rate::ThirtySecond => 0.5,
            Rate::ThirtySecondTriplet => 1.0 / 3.0,
            Rate::SixtyFourth => 0.25,
        }
    }
}

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chunk {
    #[id = "block"]
    Block,
    #[id = "4"]
    #[name = "1/4"]
    Quarter,
    #[id = "8"]
    #[name = "1/8"]
    Eighth,
    #[id = "16"]
    #[name = "1/16"]
    Sixteenth,
}

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapeMode {
    #[id = "stop"]
    Stop,
    #[id = "start"]
    #[name = "Spin up"]
    Start,
}

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterMode {
    #[id = "lp"]
    #[name = "LP"]
    Low,
    #[id = "bp"]
    #[name = "BP"]
    Band,
    #[id = "hp"]
    #[name = "HP"]
    High,
}

#[derive(Params)]
pub struct GlitchParams {
    #[persist = "editor"]
    pub editor_state: Arc<ViziaState>,
    #[persist = "patterns"]
    pub patterns: PatternBank,

    #[id = "bypass"]
    pub bypass: BoolParam,
    #[id = "mix"]
    pub mix: FloatParam,
    #[id = "output"]
    pub output: FloatParam,
    #[id = "keep"]
    pub keep: BoolParam,
    #[id = "keep_hz"]
    pub keep_hz: FloatParam,
    #[id = "pattern"]
    pub pattern: IntParam,

    #[id = "slice_on"]
    pub slice_on: BoolParam,
    #[id = "reverse_on"]
    pub reverse_on: BoolParam,
    #[id = "stutter_on"]
    pub stutter_on: BoolParam,
    #[id = "freeze_on"]
    pub freeze_on: BoolParam,
    #[id = "tape_on"]
    pub tape_on: BoolParam,
    #[id = "gate_on"]
    pub gate_on: BoolParam,
    #[id = "filter_on"]
    pub filter_on: BoolParam,
    #[id = "crush_on"]
    pub crush_on: BoolParam,
    #[id = "dub_on"]
    pub dub_on: BoolParam,

    #[id = "slice_back"]
    pub slice_back: IntParam,
    #[id = "slice_chaos"]
    pub slice_chaos: FloatParam,
    #[id = "slice_size"]
    pub slice_size: EnumParam<Rate>,
    #[id = "reverse_chunk"]
    pub reverse_chunk: EnumParam<Chunk>,
    #[id = "reverse_speed"]
    pub reverse_speed: FloatParam,
    #[id = "stutter_rate"]
    pub stutter_rate: EnumParam<Rate>,
    #[id = "stutter_ramp"]
    pub stutter_ramp: FloatParam,
    #[id = "stutter_pitch"]
    pub stutter_pitch: FloatParam,
    #[id = "stutter_decay"]
    pub stutter_decay: FloatParam,
    #[id = "freeze_size"]
    pub freeze_size: FloatParam,
    #[id = "freeze_spray"]
    pub freeze_spray: FloatParam,
    #[id = "freeze_pitch"]
    pub freeze_pitch: FloatParam,
    #[id = "tape_mode"]
    pub tape_mode: EnumParam<TapeMode>,
    #[id = "tape_time"]
    pub tape_time: FloatParam,
    #[id = "gate_rate"]
    pub gate_rate: EnumParam<Rate>,
    #[id = "gate_hold"]
    pub gate_hold: FloatParam,
    #[id = "gate_fade"]
    pub gate_fade: FloatParam,
    #[id = "filter_mode"]
    pub filter_mode: EnumParam<FilterMode>,
    #[id = "filter_from"]
    pub filter_from: FloatParam,
    #[id = "filter_to"]
    pub filter_to: FloatParam,
    #[id = "filter_reso"]
    pub filter_reso: FloatParam,
    #[id = "crush_drive"]
    pub crush_drive: FloatParam,
    #[id = "crush_bits"]
    pub crush_bits: FloatParam,
    #[id = "crush_rate"]
    pub crush_rate: FloatParam,
    #[id = "dub_time"]
    pub dub_time: EnumParam<Rate>,
    #[id = "dub_feedback"]
    pub dub_feedback: FloatParam,
    #[id = "dub_tone"]
    pub dub_tone: FloatParam,
}

/// How patterns are called: A to H.
pub fn letter(pattern: usize) -> String {
    ((b'A' + pattern as u8) as char).to_string()
}

fn percent(name: &str, default: f32, min: f32, max: f32) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Linear { min, max })
        .with_unit("%")
        .with_value_to_string(formatters::v2s_f32_percentage(0))
        .with_string_to_value(formatters::s2v_f32_percentage())
}

/// A frequency with even steps for the ear.
fn hertz(name: &str, default: f32, min: f32, max: f32) -> FloatParam {
    let factor = FloatRange::skew_factor(-2.2);
    FloatParam::new(name, default, FloatRange::Skewed { min, max, factor })
        .with_unit(" Hz")
        .with_value_to_string(formatters::v2s_f32_rounded(0))
}

fn linear(
    name: &str,
    default: f32,
    min: f32,
    max: f32,
    unit: &'static str,
    step: f32,
) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Linear { min, max })
        .with_unit(unit)
        .with_step_size(step)
}

impl Default for GlitchParams {
    fn default() -> Self {
        let on = |name: &str| BoolParam::new(name, true);
        Self {
            editor_state: crate::editor::default_state(),
            patterns: PatternBank::default(),
            bypass: BoolParam::new("Bypass", false).make_bypass(),
            mix: percent("Mix", 1.0, 0.0, 1.0),
            output: linear("Output", 0.0, -24.0, 12.0, " dB", 0.1),
            keep: BoolParam::new("Keep Lows", true),
            keep_hz: hertz("Keep Below", 120.0, 40.0, 1000.0),
            pattern: IntParam::new(
                "Pattern",
                1,
                IntRange::Linear {
                    min: 1,
                    max: PATTERNS as i32,
                },
            )
            .with_value_to_string(Arc::new(|v| {
                letter((v - 1).clamp(0, PATTERNS as i32 - 1) as usize)
            }))
            .with_string_to_value(Arc::new(|s| {
                let c = s.trim().bytes().next()?.to_ascii_uppercase();
                (b'A'..b'A' + PATTERNS as u8)
                    .contains(&c)
                    .then(|| (c - b'A') as i32 + 1)
            })),

            slice_on: on("Slice On"),
            reverse_on: on("Reverse On"),
            stutter_on: on("Stutter On"),
            freeze_on: on("Freeze On"),
            tape_on: on("Tape On"),
            gate_on: on("Gate On"),
            filter_on: on("Filter On"),
            crush_on: on("Crush On"),
            dub_on: on("Dub On"),

            slice_back: IntParam::new("Slice Back", 4, IntRange::Linear { min: 1, max: 16 }),
            slice_chaos: percent("Slice Chaos", 0.25, 0.0, 1.0),
            slice_size: EnumParam::new("Slice Size", Rate::Sixteenth),
            reverse_chunk: EnumParam::new("Reverse Chunk", Chunk::Block),
            reverse_speed: linear("Reverse Speed", 1.0, 0.5, 2.0, "x", 0.01),
            stutter_rate: EnumParam::new("Stutter Rate", Rate::ThirtySecond),
            stutter_ramp: percent("Stutter Ramp", 0.0, 0.0, 1.0),
            stutter_pitch: linear("Stutter Pitch", 0.0, -12.0, 12.0, " st", 0.1),
            stutter_decay: percent("Stutter Decay", 0.0, 0.0, 1.0),
            freeze_size: linear("Freeze Size", 90.0, 10.0, 400.0, " ms", 1.0),
            freeze_spray: percent("Freeze Spray", 0.2, 0.0, 1.0),
            freeze_pitch: linear("Freeze Pitch", 0.0, -12.0, 12.0, " st", 0.1),
            tape_mode: EnumParam::new("Tape Mode", TapeMode::Stop),
            tape_time: percent("Tape Time", 1.0, 0.1, 1.0),
            gate_rate: EnumParam::new("Gate Rate", Rate::ThirtySecond),
            gate_hold: percent("Gate Hold", 0.5, 0.05, 1.0),
            gate_fade: percent("Gate Fade", 0.3, 0.0, 1.0),
            filter_mode: EnumParam::new("Filter Mode", FilterMode::Low),
            filter_from: hertz("Filter From", 300.0, 40.0, 18_000.0),
            filter_to: hertz("Filter To", 6000.0, 40.0, 18_000.0),
            filter_reso: percent("Filter Resonance", 0.6, 0.0, 1.0),
            crush_drive: linear("Crush Drive", 12.0, 0.0, 36.0, " dB", 0.1),
            crush_bits: linear("Crush Bits", 8.0, 2.0, 16.0, " bit", 0.1),
            crush_rate: hertz("Crush Rate", 9000.0, 500.0, 48_000.0),
            dub_time: EnumParam::new("Dub Time", Rate::EighthDotted),
            dub_feedback: percent("Dub Feedback", 0.55, 0.0, 0.95),
            dub_tone: hertz("Dub Tone", 3500.0, 300.0, 16_000.0),
        }
    }
}

impl GlitchParams {
    pub fn pattern_index(&self) -> usize {
        (self.pattern.value() - 1).clamp(0, PATTERNS as i32 - 1) as usize
    }

    /// What a pattern is called while it is still the factory's.
    pub fn pattern_name(&self, i: usize) -> &'static str {
        if self.patterns.get(i) == glitch_core::factory(i) {
            FACTORY_NAMES[i]
        } else {
            "Edited"
        }
    }

    /// The switches of the lanes, in the order of [`glitch_core::Lane`].
    pub fn lane_switches(&self) -> [&BoolParam; LANES] {
        [
            &self.slice_on,
            &self.reverse_on,
            &self.stutter_on,
            &self.freeze_on,
            &self.tape_on,
            &self.gate_on,
            &self.filter_on,
            &self.crush_on,
            &self.dub_on,
        ]
    }

    pub fn settings(&self) -> Settings {
        Settings {
            bypass: self.bypass.value(),
            mix: self.mix.value(),
            output: util::db_to_gain_fast(self.output.value()),
            keep_hz: self.keep.value().then(|| self.keep_hz.value()),
            lanes: self.lane_switches().map(|p| p.value()),
            slice: SliceSet {
                back: self.slice_back.value().max(1) as u32,
                chaos: self.slice_chaos.value(),
                size: self.slice_size.value().steps(),
            },
            reverse: ReverseSet {
                chunk: match self.reverse_chunk.value() {
                    Chunk::Block => None,
                    Chunk::Quarter => Some(4.0),
                    Chunk::Eighth => Some(2.0),
                    Chunk::Sixteenth => Some(1.0),
                },
                speed: self.reverse_speed.value(),
            },
            stutter: StutterSet {
                size: self.stutter_rate.value().steps(),
                ramp: self.stutter_ramp.value(),
                pitch: self.stutter_pitch.value(),
                decay: self.stutter_decay.value(),
            },
            freeze: FreezeSet {
                size_ms: self.freeze_size.value(),
                spray: self.freeze_spray.value(),
                pitch: self.freeze_pitch.value(),
            },
            tape: TapeSet {
                up: self.tape_mode.value() == TapeMode::Start,
                time: self.tape_time.value(),
            },
            gate: GateSet {
                size: self.gate_rate.value().steps(),
                hold: self.gate_hold.value(),
                fade: self.gate_fade.value(),
            },
            filter: FilterSet {
                kind: match self.filter_mode.value() {
                    FilterMode::Low => FilterKind::LowPass,
                    FilterMode::Band => FilterKind::BandPass,
                    FilterMode::High => FilterKind::HighPass,
                },
                from_hz: self.filter_from.value(),
                to_hz: self.filter_to.value(),
                reso: self.filter_reso.value(),
            },
            crush: CrushSet {
                drive_db: self.crush_drive.value(),
                bits: self.crush_bits.value(),
                rate_hz: self.crush_rate.value(),
            },
            dub: DubSet {
                time: self.dub_time.value().steps(),
                feedback: self.dub_feedback.value(),
                tone_hz: self.dub_tone.value(),
            },
        }
    }
}
