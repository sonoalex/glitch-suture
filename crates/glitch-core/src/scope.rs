//! What the editor shows: the waveform before and after along the pattern, and the playhead.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// Stretches of the pattern with their own reading.
pub const BINS: usize = 1024;

/// The lowest and highest sample of a stretch of sound, reaching to zero.
#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub struct Range {
    pub lo: f32,
    pub hi: f32,
}

impl Range {
    #[inline]
    pub(crate) fn add(&mut self, v: f32) {
        self.lo = self.lo.min(v);
        self.hi = self.hi.max(v);
    }
}

#[derive(Default, Clone, Copy)]
pub struct Peaks {
    pub input: Range,
    pub output: Range,
}

/// Written by the audio thread, read by the editor, without locks.
pub struct Scope {
    bins: Box<[[AtomicU32; 4]]>,
    /// Position in the pattern, 0..1. Negative: stopped.
    phase: AtomicU32,
    /// The pattern being played.
    pattern: AtomicU32,
    /// A fill plays instead of the pattern.
    filling: AtomicBool,
    frame: AtomicU32,
    clear: AtomicBool,
}

impl Default for Scope {
    fn default() -> Self {
        Self {
            bins: (0..BINS).map(|_| Default::default()).collect(),
            phase: AtomicU32::new((-1f32).to_bits()),
            pattern: AtomicU32::new(0),
            filling: AtomicBool::new(false),
            frame: AtomicU32::new(0),
            clear: AtomicBool::new(false),
        }
    }
}

impl Scope {
    pub(crate) fn write(&self, bin: usize, p: Peaks) {
        let values = [p.input.lo, p.input.hi, p.output.lo, p.output.hi];
        for (to, v) in self.bins[bin].iter().zip(values) {
            to.store(v.to_bits(), Ordering::Relaxed);
        }
    }

    pub(crate) fn publish(&self, phase: f32) {
        let clear = self.clear.swap(false, Ordering::Relaxed);
        if clear {
            for i in 0..BINS {
                self.write(i, Peaks::default());
            }
        }
        let before = f32::from_bits(self.phase.swap(phase.to_bits(), Ordering::Relaxed));
        // While nothing moves the window has nothing to redraw.
        if clear || before != phase {
            self.frame.fetch_add(1, Ordering::Release);
        }
    }

    /// Tells the editor which pattern plays; a new one starts a new picture.
    pub fn set_pattern(&self, i: usize) {
        if self.pattern.swap(i as u32, Ordering::Relaxed) != i as u32 {
            self.clear.store(true, Ordering::Relaxed);
        }
    }
    pub fn pattern(&self) -> usize {
        self.pattern.load(Ordering::Relaxed) as usize
    }
    pub(crate) fn set_filling(&self, on: bool) {
        self.filling.store(on, Ordering::Relaxed);
    }
    pub fn filling(&self) -> bool {
        self.filling.load(Ordering::Relaxed)
    }
    /// Forgets the picture: the pattern got another length.
    pub fn request_clear(&self) {
        self.clear.store(true, Ordering::Relaxed);
    }
    /// Changes whenever there is something new to draw.
    pub fn frame(&self) -> u32 {
        self.frame.load(Ordering::Acquire)
    }
    pub fn phase(&self) -> Option<f32> {
        let p = f32::from_bits(self.phase.load(Ordering::Relaxed));
        (p >= 0.0).then_some(p)
    }
    pub fn peaks(&self, bin: usize) -> Peaks {
        let at = |k: usize| f32::from_bits(self.bins[bin][k].load(Ordering::Relaxed));
        Peaks {
            input: Range {
                lo: at(0),
                hi: at(1),
            },
            output: Range {
                lo: at(2),
                hi: at(3),
            },
        }
    }
}
