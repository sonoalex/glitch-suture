//! Patterns out of a hat, with the habits of techno: the kick's step is left alone most of the
//! time, things happen on offbeats and before the bar line, and the last bar gets a fill.

use crate::pattern::{Block, Lane, Pattern, LANES};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Rolling,
    Peak,
    Hard,
    Dub,
    Minimal,
}

pub const STYLES: [(Style, &str); 5] = [
    (Style::Rolling, "Rolling"),
    (Style::Peak, "Peak time"),
    (Style::Hard, "Hard"),
    (Style::Dub, "Dub"),
    (Style::Minimal, "Minimal"),
];

/// Small and good enough to shuffle blocks.
struct Dice(u64);

impl Dice {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 16
    }
    fn chance(&mut self, p: f32) -> bool {
        (self.next() % 10_000) as f32 <= p * 10_000.0 && p > 0.0
    }
    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.next() as usize % from.len()]
    }
}

/// (lane, chance per bar, steps it can start on, lengths, amounts)
type Habit = (Lane, f32, &'static [u8], &'static [u8], &'static [u8]);

const FULL: &[u8] = &[100];

fn habits(style: Style) -> (&'static [Habit], &'static [Habit]) {
    use Lane::*;
    match style {
        Style::Rolling => (
            &[
                (Stutter, 0.8, &[2, 6, 10, 14], &[1, 2], FULL),
                (Stutter, 0.5, &[7, 11, 15], &[1], FULL),
                (Slice, 0.5, &[3, 6, 11], &[1, 2], FULL),
                (Gate, 0.4, &[8, 12], &[4], &[60, 80, 100]),
                (Dub, 0.4, &[2, 6, 10], &[1], &[50, 70]),
            ],
            &[(Stutter, 1.0, &[12, 14], &[2], FULL)],
        ),
        Style::Peak => (
            &[
                (Stutter, 0.7, &[6, 14], &[2], FULL),
                (Gate, 0.4, &[4, 8], &[4, 8], &[70, 100]),
                (Filter, 0.4, &[0, 8], &[8], &[70, 100]),
                (Dub, 0.5, &[4, 10, 12], &[1], &[60, 80]),
            ],
            &[
                (Stutter, 1.0, &[8, 12], &[4], FULL),
                (Filter, 0.8, &[0, 8], &[8], FULL),
                (Crush, 0.6, &[12], &[4], &[50, 70]),
                (Dub, 0.5, &[15], &[1], &[80]),
            ],
        ),
        Style::Hard => (
            &[
                (Crush, 0.8, &[2, 6, 10, 14], &[2], &[60, 80, 100]),
                (Stutter, 0.9, &[3, 6, 7, 11, 14], &[1, 2], FULL),
                (Slice, 0.6, &[2, 5, 10, 13], &[1, 2, 3], FULL),
                (Reverse, 0.4, &[7, 11, 15], &[1], FULL),
                (Gate, 0.4, &[8, 12], &[4], FULL),
            ],
            &[
                (Stutter, 1.0, &[8, 12], &[4], FULL),
                (Crush, 1.0, &[8, 12], &[4], FULL),
                (Tape, 0.5, &[12, 14], &[2], FULL),
            ],
        ),
        Style::Dub => (
            &[
                (Dub, 0.9, &[2, 4, 10, 12], &[1], &[60, 80, 100]),
                (Dub, 0.5, &[6, 7, 14], &[1], &[50, 70]),
                (Filter, 0.5, &[0, 8], &[8], &[50, 80]),
                (Freeze, 0.25, &[8, 12], &[4], &[50, 70]),
            ],
            &[
                (Freeze, 0.5, &[8, 12], &[4], &[70, 100]),
                (Dub, 1.0, &[14, 15], &[1], &[100]),
                (Tape, 0.3, &[12], &[4], FULL),
            ],
        ),
        Style::Minimal => (
            &[
                (Slice, 0.4, &[3, 7, 11], &[1], FULL),
                (Stutter, 0.35, &[7, 11, 15], &[1], FULL),
                (Dub, 0.3, &[6, 10], &[1], &[40, 60]),
                (Reverse, 0.2, &[7, 15], &[1], FULL),
            ],
            &[(Stutter, 0.7, &[14, 15], &[1, 2], FULL)],
        ),
    }
}

/// A new pattern of `steps` steps. The same seed gives the same pattern.
pub fn random(style: Style, steps: u8, seed: u64) -> Pattern {
    let mut dice = Dice::new(seed);
    let mut p = Pattern {
        steps,
        blocks: Vec::new(),
    };
    let (every, fill) = habits(style);
    let bars = steps / 16;
    for bar in 0..bars {
        let last = if bar + 1 == bars { fill } else { &[] };
        for &(lane, chance, starts, lens, amounts) in every.iter().chain(last) {
            if dice.chance(chance) {
                let start = dice.pick(starts);
                p.put(Block {
                    lane: lane as u8,
                    start: bar * 16 + start,
                    len: dice.pick(lens).min(16 - start),
                    amount: dice.pick(amounts),
                });
            }
        }
    }
    p
}

/// A variation: about a third of the blocks move, change or go, and one or two come in.
pub fn mutate(p: &Pattern, seed: u64) -> Pattern {
    let mut dice = Dice::new(seed);
    let mut out = Pattern {
        steps: p.steps,
        blocks: Vec::new(),
    };
    for &b in &p.blocks {
        let mut b = b;
        if b.start < p.steps && dice.chance(0.35) {
            match dice.next() % 5 {
                0 => b.start = b.start.saturating_sub(1),
                1 => b.start = (b.start + 1).min(p.steps - 1),
                2 => b.len = (b.len / 2).max(1),
                3 => b.lane = (b.lane + dice.pick(&[1, LANES as u8 - 1])) % LANES as u8,
                _ => continue,
            }
            b.len = b.len.min(p.steps - b.start);
        }
        out.put(b);
    }
    for _ in 0..1 + dice.next() % 2 {
        let (style, _) = dice.pick(&STYLES);
        let from = random(style, p.steps, dice.next());
        if !from.blocks.is_empty() {
            out.put(from.blocks[dice.next() as usize % from.blocks.len()]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::LENGTHS;

    #[test]
    fn always_valid_and_repeatable() {
        for (style, _) in STYLES {
            for steps in LENGTHS {
                let mut filled = 0;
                for seed in 0..200 {
                    let p = random(style, steps, seed);
                    assert!(p.is_valid());
                    assert!(p.blocks.iter().all(|b| b.end() <= steps as usize));
                    assert_eq!(p, random(style, steps, seed));
                    filled += !p.blocks.is_empty() as u32;
                    let m = mutate(&p, seed + 7);
                    assert!(m.is_valid());
                    assert!(m.blocks.iter().all(|b| b.end() <= steps as usize));
                }
                assert!(
                    filled > 150,
                    "{style:?} {steps}: {filled} with something in it"
                );
            }
        }
    }
}
