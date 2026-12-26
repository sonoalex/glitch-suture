//! Parameters. IDs, types and enum orders must never change once released: see `compat`.

use crate::patterns::PatternBank;
use glitch_core::fx::*;
use glitch_core::{Fill, Settings, FACTORY_NAMES, LANES, PATTERNS};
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

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum FillKind {
    #[id = "roll"]
    Roll,
    #[id = "chop"]
    Chop,
    #[id = "brake"]
    Brake,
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
    #[id = "fill"]
    pub fill: BoolParam,
    #[id = "fill_kind"]
    pub fill_kind: EnumParam<FillKind>,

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

    #[nested(array, group = "Pattern")]
    pub fx: [PatternParams; PATTERNS],
}

/// The controls of the effects. Every pattern has its own; their IDs end in `_1` to `_8`.
#[derive(Params)]
pub struct PatternParams {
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

            fill: BoolParam::new("Fill", false),
            fill_kind: EnumParam::new("Fill Kind", FillKind::Roll),

            slice_on: on("Slice On"),
            reverse_on: on("Reverse On"),
            stutter_on: on("Stutter On"),
            freeze_on: on("Freeze On"),
            tape_on: on("Tape On"),
            gate_on: on("Gate On"),
            filter_on: on("Filter On"),
            crush_on: on("Crush On"),
            dub_on: on("Dub On"),

            fx: std::array::from_fn(PatternParams::new),
        }
    }
}

/// Where the controls of a factory pattern start, when not at the usual place.
struct Start {
    chaos: f32,
    stutter: Rate,
    ramp: f32,
    grain: f32,
    gate: Rate,
    filter: (FilterMode, f32, f32, f32),
    feedback: f32,
}

impl Start {
    /// Goes with [`glitch_core::factory`].
    fn of(pattern: usize) -> Self {
        let usual = Self {
            chaos: 0.25,
            stutter: Rate::ThirtySecond,
            ramp: 0.0,
            grain: 90.0,
            gate: Rate::ThirtySecond,
            filter: (FilterMode::Low, 300.0, 6000.0, 0.6),
            feedback: 0.55,
        };
        match pattern {
            // Fill on four: the roll speeds up into the one.
            1 => Self {
                stutter: Rate::Sixteenth,
                ramp: 0.5,
                ..usual
            },
            2 => Self {
                chaos: 0.6,
                ..usual
            },
            3 => Self {
                stutter: Rate::Sixteenth,
                gate: Rate::Sixteenth,
                ..usual
            },
            // Dub throws: long echoes, and a filter that closes.
            4 => Self {
                filter: (FilterMode::Low, 6000.0, 400.0, 0.4),
                feedback: 0.72,
                ..usual
            },
            5 => Self {
                gate: Rate::Sixteenth,
                filter: (FilterMode::Band, 500.0, 2500.0, 0.4),
                ..usual
            },
            6 => Self {
                filter: (FilterMode::Low, 200.0, 5000.0, 0.85),
                ..usual
            },
            // Breakdown: a slow cloud, and the lows drain away.
            7 => Self {
                stutter: Rate::Eighth,
                ramp: 1.0,
                grain: 200.0,
                gate: Rate::Sixteenth,
                filter: (FilterMode::High, 60.0, 2000.0, 0.4),
                ..usual
            },
            _ => usual,
        }
    }
}

impl PatternParams {
    fn new(pattern: usize) -> Self {
        // The letter first: hosts show the parameters as one long list.
        let n = |name: &str| format!("{} {name}", letter(pattern));
        let d = Start::of(pattern);
        Self {
            slice_back: IntParam::new(n("Slice Back"), 4, IntRange::Linear { min: 1, max: 16 }),
            slice_chaos: percent(&n("Slice Chaos"), d.chaos, 0.0, 1.0),
            slice_size: EnumParam::new(n("Slice Size"), Rate::Sixteenth),
            reverse_chunk: EnumParam::new(n("Reverse Chunk"), Chunk::Block),
            reverse_speed: linear(&n("Reverse Speed"), 1.0, 0.5, 2.0, "x", 0.01),
            stutter_rate: EnumParam::new(n("Stutter Rate"), d.stutter),
            stutter_ramp: percent(&n("Stutter Ramp"), d.ramp, 0.0, 1.0),
            stutter_pitch: linear(&n("Stutter Pitch"), 0.0, -12.0, 12.0, " st", 0.1),
            stutter_decay: percent(&n("Stutter Decay"), 0.0, 0.0, 1.0),
            freeze_size: linear(&n("Freeze Size"), d.grain, 10.0, 400.0, " ms", 1.0),
            freeze_spray: percent(&n("Freeze Spray"), 0.2, 0.0, 1.0),
            freeze_pitch: linear(&n("Freeze Pitch"), 0.0, -12.0, 12.0, " st", 0.1),
            tape_mode: EnumParam::new(n("Tape Mode"), TapeMode::Stop),
            tape_time: percent(&n("Tape Time"), 1.0, 0.1, 1.0),
            gate_rate: EnumParam::new(n("Gate Rate"), d.gate),
            gate_hold: percent(&n("Gate Hold"), 0.5, 0.05, 1.0),
            gate_fade: percent(&n("Gate Fade"), 0.3, 0.0, 1.0),
            filter_mode: EnumParam::new(n("Filter Mode"), d.filter.0),
            filter_from: hertz(&n("Filter From"), d.filter.1, 40.0, 18_000.0),
            filter_to: hertz(&n("Filter To"), d.filter.2, 40.0, 18_000.0),
            filter_reso: percent(&n("Filter Resonance"), d.filter.3, 0.0, 1.0),
            crush_drive: linear(&n("Crush Drive"), 12.0, 0.0, 36.0, " dB", 0.1),
            crush_bits: linear(&n("Crush Bits"), 8.0, 2.0, 16.0, " bit", 0.1),
            crush_rate: hertz(&n("Crush Rate"), 9000.0, 500.0, 48_000.0),
            dub_time: EnumParam::new(n("Dub Time"), Rate::EighthDotted),
            dub_feedback: percent(&n("Dub Feedback"), d.feedback, 0.0, 0.95),
            dub_tone: hertz(&n("Dub Tone"), 3500.0, 300.0, 16_000.0),
        }
    }

    /// Every control, always in the same order.
    pub fn all(&self) -> Vec<ParamPtr> {
        self.param_map().into_iter().map(|(_, p, _)| p).collect()
    }

    /// Where every control stands (normalized), in the order of [`Self::all`].
    pub fn values(&self) -> Vec<f32> {
        let value = |p: ParamPtr| {
            // SAFETY: the pointers live as long as `self`.
            unsafe { p.unmodulated_normalized_value() }
        };
        self.all().into_iter().map(value).collect()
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

    /// What Fill plays.
    pub fn fill_kind(&self) -> Fill {
        match self.fill_kind.value() {
            FillKind::Roll => Fill::Roll,
            FillKind::Chop => Fill::Chop,
            FillKind::Brake => Fill::Brake,
        }
    }

    /// Everything the engine needs to play a pattern.
    pub fn settings(&self, pattern: usize) -> Settings {
        let fx = &self.fx[pattern];
        Settings {
            bypass: self.bypass.value(),
            mix: self.mix.value(),
            output: util::db_to_gain_fast(self.output.value()),
            keep_hz: self.keep.value().then(|| self.keep_hz.value()),
            lanes: self.lane_switches().map(|p| p.value()),
            fill: self.fill.value().then(|| self.fill_kind()),
            pattern,
            slice: SliceSet {
                back: fx.slice_back.value().max(1) as u32,
                chaos: fx.slice_chaos.value(),
                size: fx.slice_size.value().steps(),
            },
            reverse: ReverseSet {
                chunk: match fx.reverse_chunk.value() {
                    Chunk::Block => None,
                    Chunk::Quarter => Some(4.0),
                    Chunk::Eighth => Some(2.0),
                    Chunk::Sixteenth => Some(1.0),
                },
                speed: fx.reverse_speed.value(),
            },
            stutter: StutterSet {
                size: fx.stutter_rate.value().steps(),
                ramp: fx.stutter_ramp.value(),
                pitch: fx.stutter_pitch.value(),
                decay: fx.stutter_decay.value(),
            },
            freeze: FreezeSet {
                size_ms: fx.freeze_size.value(),
                spray: fx.freeze_spray.value(),
                pitch: fx.freeze_pitch.value(),
            },
            tape: TapeSet {
                up: fx.tape_mode.value() == TapeMode::Start,
                time: fx.tape_time.value(),
            },
            gate: GateSet {
                size: fx.gate_rate.value().steps(),
                hold: fx.gate_hold.value(),
                fade: fx.gate_fade.value(),
            },
            filter: FilterSet {
                kind: match fx.filter_mode.value() {
                    FilterMode::Low => FilterKind::LowPass,
                    FilterMode::Band => FilterKind::BandPass,
                    FilterMode::High => FilterKind::HighPass,
                },
                from_hz: fx.filter_from.value(),
                to_hz: fx.filter_to.value(),
                reso: fx.filter_reso.value(),
            },
            crush: CrushSet {
                drive_db: fx.crush_drive.value(),
                bits: fx.crush_bits.value(),
                rate_hz: fx.crush_rate.value(),
            },
            dub: DubSet {
                time: fx.dub_time.value().steps(),
                feedback: fx.dub_feedback.value(),
                tone_hz: fx.dub_tone.value(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_pattern_plays_its_own_controls() {
        let p = GlitchParams::default();
        assert_eq!(p.settings(0).stutter.size, 0.5);
        assert_eq!(p.settings(1).stutter.size, 1.0);
        assert_eq!(p.settings(6).filter.reso, 0.85);
        assert!((0..PATTERNS).all(|i| p.settings(i).pattern == i));
    }

    /// Copy and Paste match controls by position, so the order must be the same everywhere.
    #[test]
    fn controls_line_up_between_patterns() {
        let p = GlitchParams::default();
        let names = |i: usize| -> Vec<String> {
            let name = |p: ParamPtr| unsafe { p.name() }[2..].to_string();
            p.fx[i].all().into_iter().map(name).collect()
        };
        for i in 1..PATTERNS {
            assert_eq!(names(i), names(0));
        }
        assert_eq!(names(0).len(), p.fx[0].values().len());
        assert_eq!(p.param_map().len(), 17 + PATTERNS * names(0).len());
    }
}
