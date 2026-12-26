//! Fills: a bar of their own that plays instead of the pattern for as long as they are held.
//!
//! They follow the bar of the song, beat by beat, so the same moment always sounds the same, and
//! one that starts on the last beat gets the part that leads into the next bar.

use crate::engine::Settings;
use crate::fx::*;
use crate::pattern::{Hit, Lane, PATTERNS};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fill {
    /// Repeats that get faster with each beat, while the lows drain away.
    Roll,
    /// Slices from all over, some of them backwards.
    Chop,
    /// The tape stops on every beat; the last one echoes.
    Brake,
}

pub const FILLS: [Fill; 3] = [Fill::Roll, Fill::Chop, Fill::Brake];

const BEAT: i64 = 4;

impl Fill {
    fn beat(step: i64) -> usize {
        step.div_euclid(BEAT).rem_euclid(4) as usize
    }

    /// The block a lane is in at a step of the song, and the step it began on.
    pub(crate) fn hit(self, lane: usize, step: i64) -> Option<(i64, Hit)> {
        let beat = Self::beat(step);
        let amount = |l: Lane| (l as usize == lane).then_some(1.0);
        let amount = match (self, beat) {
            (Fill::Roll, _) => amount(Lane::Stutter).or(amount(Lane::Filter)),
            (Fill::Chop, 0) => amount(Lane::Slice),
            (Fill::Chop, 2) => amount(Lane::Slice).or(amount(Lane::Reverse)),
            (Fill::Chop, _) => amount(Lane::Slice).or(amount(Lane::Gate)),
            (Fill::Brake, 3) => amount(Lane::Tape).or(amount(Lane::Dub)),
            (Fill::Brake, _) => amount(Lane::Tape),
        }?;
        let hit = Hit {
            start: beat * BEAT as usize,
            len: BEAT as usize,
            amount,
        };
        Some((step - step.rem_euclid(BEAT), hit))
    }

    /// The settings of the beat a step is in. Mix, Keep lows and Output stay the user's; the
    /// switches of the lanes do not count.
    pub(crate) fn settings(self, base: &Settings, step: i64) -> Settings {
        let beat = Self::beat(step);
        let mut set = Settings {
            lanes: [true; crate::pattern::LANES],
            // Each beat is a pattern of its own to the engine: it starts its blocks afresh.
            pattern: PATTERNS + self as usize * 4 + beat,
            ..*base
        };
        match self {
            Fill::Roll => {
                set.stutter = StutterSet {
                    size: [2.0, 1.0, 0.5, 0.5][beat],
                    ramp: if beat == 3 { 0.5 } else { 0.0 },
                    pitch: 0.0,
                    decay: 0.0,
                };
                // One sweep over the bar, in four parts.
                let hz = |beat: usize| 60.0 * 2f32.powi(beat as i32);
                set.filter = FilterSet {
                    kind: FilterKind::HighPass,
                    from_hz: hz(beat),
                    to_hz: hz(beat + 1),
                    reso: 0.3,
                };
            }
            Fill::Chop => {
                set.slice = SliceSet {
                    back: 4,
                    chaos: 1.0,
                    size: if beat == 3 { 0.5 } else { 1.0 },
                };
                set.reverse = ReverseSet {
                    chunk: Some(1.0),
                    speed: 1.0,
                };
                set.gate = GateSet {
                    size: if beat == 3 { 0.5 } else { 1.0 },
                    hold: 0.6,
                    fade: 0.3,
                };
            }
            Fill::Brake => {
                set.tape = TapeSet {
                    up: false,
                    time: 1.0,
                };
                set.dub = DubSet {
                    time: 3.0,
                    feedback: 0.5,
                    tone_hz: 3000.0,
                };
            }
        }
        set
    }
}
