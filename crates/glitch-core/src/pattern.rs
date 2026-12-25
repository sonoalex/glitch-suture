//! What is drawn on the grid: blocks on lanes, one lane per effect.

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU8, Ordering};

/// Effects, in the order the sound runs through them. The order is frozen: projects store it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Lane {
    Slice,
    Reverse,
    Stutter,
    Freeze,
    Tape,
    Gate,
    Filter,
    Crush,
    Dub,
}

pub const LANES: usize = 9;
pub const LANE_NAMES: [&str; LANES] = [
    "Slice", "Reverse", "Stutter", "Freeze", "Tape", "Gate", "Filter", "Crush", "Dub",
];
/// Most steps in a pattern, each a sixteenth.
pub const STEPS: usize = 64;
/// Patterns per plugin instance.
pub const PATTERNS: usize = 8;
/// The lengths a pattern can have: 1, 2 or 4 bars.
pub const LENGTHS: [u8; 3] = [16, 32, 64];

/// `lane` works from step `start` for `len` steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Block {
    pub lane: u8,
    pub start: u8,
    pub len: u8,
    /// How much of the effect is heard, 1..=100 percent.
    pub amount: u8,
}

impl Block {
    pub fn end(&self) -> usize {
        self.start as usize + self.len as usize
    }
    fn is_valid(&self) -> bool {
        (self.lane as usize) < LANES
            && self.len > 0
            && self.end() <= STEPS
            && (1..=100).contains(&self.amount)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pattern {
    /// One of [`LENGTHS`]. Blocks past it are kept but not played.
    pub steps: u8,
    pub blocks: Vec<Block>,
}

impl Default for Pattern {
    fn default() -> Self {
        Self {
            steps: 16,
            blocks: Vec::new(),
        }
    }
}

impl Pattern {
    /// Blocks written as (lane, start, length, amount).
    pub fn of(steps: u8, blocks: &[(Lane, u8, u8, u8)]) -> Self {
        let mut p = Self {
            steps,
            blocks: Vec::new(),
        };
        for &(lane, start, len, amount) in blocks {
            p.put(Block {
                lane: lane as u8,
                start,
                len,
                amount,
            });
        }
        p
    }

    pub fn is_valid(&self) -> bool {
        LENGTHS.contains(&self.steps)
            && self.blocks.iter().all(Block::is_valid)
            && self.blocks.iter().enumerate().all(|(i, a)| {
                let apart = |b: &Block| {
                    a.lane != b.lane || a.end() <= b.start as usize || b.end() <= a.start as usize
                };
                self.blocks[i + 1..].iter().all(apart)
            })
    }

    /// Index of the block that covers a step.
    pub fn at(&self, lane: usize, step: usize) -> Option<usize> {
        self.blocks
            .iter()
            .position(|b| b.lane as usize == lane && (b.start as usize..b.end()).contains(&step))
    }

    /// Adds a block. What it covers makes room: blocks under it are cut or removed.
    pub fn put(&mut self, new: Block) {
        if !new.is_valid() {
            return;
        }
        let mut kept = Vec::with_capacity(self.blocks.len() + 2);
        for b in self.blocks.drain(..) {
            if b.lane != new.lane || b.end() <= new.start as usize || new.end() <= b.start as usize
            {
                kept.push(b);
                continue;
            }
            if b.start < new.start {
                kept.push(Block {
                    len: new.start - b.start,
                    ..b
                });
            } else if b.end() > new.end() {
                kept.push(Block {
                    start: new.end() as u8,
                    len: (b.end() - new.end()) as u8,
                    ..b
                });
            }
        }
        kept.push(new);
        self.blocks = kept;
    }
}

/// A block as the audio thread sees it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    pub start: usize,
    pub len: usize,
    /// 0..1
    pub amount: f32,
}

/// A pattern laid out for the audio thread: written by the editor, read without locks.
pub struct Grid {
    steps: AtomicU8,
    /// 0: nothing. Otherwise the amount, plus [`Grid::START`] on the first step of a block.
    cells: Box<[[AtomicU8; STEPS]; LANES]>,
}

impl Default for Grid {
    fn default() -> Self {
        Self {
            steps: AtomicU8::new(16),
            cells: Box::new(std::array::from_fn(|_| {
                std::array::from_fn(|_| AtomicU8::new(0))
            })),
        }
    }
}

impl Grid {
    const START: u8 = 0x80;

    pub fn new(p: &Pattern) -> Self {
        let g = Self::default();
        g.bake(p);
        g
    }

    pub fn bake(&self, p: &Pattern) {
        let mut cells = [[0u8; STEPS]; LANES];
        for b in &p.blocks {
            let lane = &mut cells[b.lane as usize];
            lane[b.start as usize..b.end()].fill(b.amount);
            lane[b.start as usize] |= Self::START;
        }
        for (to, from) in self.cells.iter().flatten().zip(cells.iter().flatten()) {
            to.store(*from, Ordering::Relaxed);
        }
        self.steps.store(p.steps, Ordering::Relaxed);
    }

    pub fn steps(&self) -> usize {
        (self.steps.load(Ordering::Relaxed) as usize).clamp(1, STEPS)
    }

    /// The block that covers a step, cut at the end of the pattern.
    pub fn hit(&self, lane: usize, step: usize) -> Option<Hit> {
        let steps = self.steps();
        let cell = |i: usize| self.cells[lane][i].load(Ordering::Relaxed);
        let here = cell(step.min(steps - 1));
        if here == 0 {
            return None;
        }
        let mut start = step.min(steps - 1);
        while start > 0 && cell(start) & Self::START == 0 {
            start -= 1;
        }
        let mut end = start + 1;
        while end < steps && cell(end) != 0 && cell(end) & Self::START == 0 {
            end += 1;
        }
        Some(Hit {
            start,
            len: end - start,
            amount: (here & !Self::START) as f32 / 100.0,
        })
    }
}

pub const FACTORY_NAMES: [&str; PATTERNS] = [
    "Rolls",
    "Fill on four",
    "Chopped tops",
    "Tape end",
    "Dub throws",
    "Gated",
    "Acid sweep",
    "Breakdown",
];

/// The patterns a new instance starts with.
pub fn factory(i: usize) -> Pattern {
    use Lane::*;
    match i {
        0 => Pattern::of(
            16,
            &[
                (Stutter, 6, 2, 100),
                (Stutter, 14, 2, 100),
                (Crush, 14, 2, 60),
                (Dub, 10, 1, 60),
            ],
        ),
        1 => Pattern::of(
            64,
            &[
                (Stutter, 14, 2, 100),
                (Reverse, 30, 2, 100),
                (Stutter, 46, 2, 100),
                (Dub, 47, 1, 70),
                (Stutter, 56, 8, 100),
                (Filter, 56, 8, 100),
                (Crush, 60, 4, 70),
            ],
        ),
        2 => Pattern::of(
            32,
            &[
                (Slice, 2, 2, 100),
                (Slice, 6, 1, 100),
                (Reverse, 11, 1, 100),
                (Slice, 14, 2, 100),
                (Slice, 18, 2, 100),
                (Stutter, 23, 1, 100),
                (Slice, 26, 3, 100),
                (Stutter, 30, 2, 100),
            ],
        ),
        3 => Pattern::of(
            32,
            &[
                (Stutter, 14, 2, 100),
                (Gate, 24, 4, 80),
                (Tape, 28, 4, 100),
                (Dub, 28, 1, 60),
            ],
        ),
        4 => Pattern::of(
            32,
            &[
                (Dub, 4, 1, 80),
                (Dub, 14, 1, 60),
                (Dub, 20, 1, 80),
                (Filter, 24, 8, 70),
                (Dub, 30, 2, 90),
            ],
        ),
        5 => Pattern::of(
            16,
            &[
                (Gate, 0, 12, 100),
                (Gate, 12, 4, 70),
                (Filter, 0, 16, 60),
                (Stutter, 14, 2, 100),
            ],
        ),
        6 => Pattern::of(
            32,
            &[
                (Filter, 0, 16, 100),
                (Filter, 16, 16, 100),
                (Crush, 8, 4, 40),
                (Crush, 24, 8, 60),
                (Stutter, 28, 4, 100),
            ],
        ),
        _ => Pattern::of(
            64,
            &[
                (Freeze, 0, 12, 100),
                (Gate, 8, 4, 80),
                (Freeze, 16, 14, 100),
                (Dub, 30, 2, 90),
                (Freeze, 32, 16, 100),
                (Gate, 32, 16, 100),
                (Stutter, 48, 16, 100),
                (Filter, 32, 32, 100),
            ],
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(start: u8, len: u8) -> Block {
        Block {
            lane: 2,
            start,
            len,
            amount: 100,
        }
    }

    #[test]
    fn a_new_block_makes_room() {
        let mut p = Pattern::default();
        p.put(block(2, 6));
        p.put(block(4, 2));
        assert!(p.is_valid());
        assert_eq!(p.at(2, 3), Some(0));
        assert_eq!(p.blocks[p.at(2, 4).unwrap()], block(4, 2));
        // What was behind it goes, so the old block does not start twice.
        assert_eq!(p.at(2, 7), None);
        p.put(block(5, 4));
        assert_eq!(p.blocks[p.at(2, 4).unwrap()], block(4, 1));
        p.put(block(0, 16));
        assert_eq!(p.blocks, [block(0, 16)]);
    }

    #[test]
    fn the_grid_tells_touching_blocks_apart() {
        let mut p = Pattern::default();
        p.put(block(4, 2));
        p.put(block(6, 3));
        p.put(block(14, 8));
        let g = Grid::new(&p);
        let at = |s| g.hit(2, s).map(|h| (h.start, h.len));
        assert_eq!(at(3), None);
        assert_eq!(at(5), Some((4, 2)));
        assert_eq!(at(6), Some((6, 3)));
        assert_eq!(at(8), Some((6, 3)));
        assert_eq!(at(15), Some((14, 2)), "cut at the end of the pattern");
        assert_eq!(g.hit(1, 5), None);
    }

    #[test]
    fn factory_patterns_are_valid() {
        for i in 0..PATTERNS {
            let p = factory(i);
            assert!(p.is_valid(), "{i}");
            assert!(p.blocks.iter().all(|b| b.end() <= p.steps as usize), "{i}");
        }
        assert!(!Pattern {
            steps: 7,
            blocks: vec![]
        }
        .is_valid());
        let twice = Pattern {
            steps: 16,
            blocks: vec![block(0, 3), block(2, 2)],
        };
        assert!(!twice.is_valid());
    }
}
