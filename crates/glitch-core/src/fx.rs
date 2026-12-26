//! The nine effects. Each one runs in place, fades in and out at the edges of its blocks, and
//! leaves the sound untouched, to the bit, while it has nothing to do. None adds latency.

use std::f32::consts::{PI, TAU};

use crate::ring::{Frame, Head, Ring};

/// Fade at the edges of a block.
const EDGE_S: f32 = 0.002;

/// Where a lane is in its block during a chunk.
#[derive(Clone, Copy)]
pub struct Cue {
    /// How much of the effect should be heard; `None` outside blocks.
    pub on: Option<f32>,
    /// The chunk starts a new block.
    pub enter: bool,
    /// Steps since the start of the block, and its length.
    pub at: f64,
    pub len: f64,
    /// Steps per sample.
    pub rate: f64,
    /// Step of the pattern where the block starts: seeds what is random.
    pub seed: u32,
}

impl Cue {
    fn samples(&self, steps: f64) -> f64 {
        (steps / self.rate).max(16.0)
    }
    /// How far into the block sample `i` of the chunk is, 0..1.
    #[inline(always)]
    fn progress(&self, i: usize) -> f32 {
        ((self.at + i as f64 * self.rate) / self.len).clamp(0.0, 1.0) as f32
    }
}

/// The wet level, gliding.
#[derive(Default)]
struct Edge(f32);

impl Edge {
    fn idle(&self, cue: &Cue) -> bool {
        self.0 == 0.0 && cue.on.is_none()
    }
    #[inline(always)]
    fn next(&mut self, cue: &Cue, step: f32) -> f32 {
        self.0 += (cue.on.unwrap_or(0.0) - self.0).clamp(-step, step);
        self.0
    }
}

#[inline(always)]
fn blend(l: &mut f32, r: &mut f32, y: Frame, wet: f32) {
    *l += (y[0] - *l) * wet;
    *r += (y[1] - *r) * wet;
}

fn semitones(st: f32) -> f64 {
    2f64.powf(st as f64 / 12.0)
}

/// The same number for the same input: a pattern sounds the same every time round.
fn hash(a: u32, b: u32) -> f32 {
    let mut x = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77);
    x = (x ^ (x >> 15)).wrapping_mul(0x2C1B_3C6D);
    x = (x ^ (x >> 12)).wrapping_mul(0x297A_2D39);
    ((x ^ (x >> 15)) >> 8) as f32 / (1u32 << 24) as f32
}

/// What the effects that play from the past share.
struct Player {
    ring: Ring,
    head: Head,
    edge: Edge,
    edge_step: f32,
    fade_step: f32,
    /// Where the current slice began, and samples until the next jump.
    from: f64,
    left: f64,
    count: u32,
}

impl Player {
    fn new(sample_rate: f32) -> Self {
        Self {
            ring: Ring::new(sample_rate),
            head: Head::default(),
            edge: Edge::default(),
            edge_step: 1.0 / (EDGE_S * sample_rate),
            fade_step: Head::fade_step(sample_rate),
            from: 0.0,
            left: 0.0,
            count: 0,
        }
    }

    fn go(&mut self, pos: f64) {
        if self.edge.0 == 0.0 {
            self.head.set(pos);
        } else {
            self.head.jump(pos);
        }
    }

    /// Records while there is nothing to play. True when that was all.
    fn rest(&mut self, l: &[f32], r: &[f32], cue: &Cue) -> bool {
        if !self.edge.idle(cue) {
            return false;
        }
        for (&l, &r) in l.iter().zip(r) {
            self.ring.push([l, r]);
        }
        true
    }

    #[inline(always)]
    fn play(&mut self, l: &mut f32, r: &mut f32, speed: f64, gain: f32, cue: &Cue) {
        let wet = self.edge.next(cue, self.edge_step);
        let y = self.head.read(&self.ring, speed, self.fade_step);
        blend(l, r, y.map(|v| v * gain), wet);
    }

    fn reset(&mut self) {
        self.ring.clear();
        self.edge = Edge::default();
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SliceSet {
    /// Steps to look back.
    pub back: u32,
    /// Chance that a slice comes from somewhere else, 0..1.
    pub chaos: f32,
    /// Length of a slice in steps.
    pub size: f64,
}

/// Plays earlier steps instead of the current one.
pub struct Slice(Player);

impl Slice {
    pub fn new(sample_rate: f32) -> Self {
        Self(Player::new(sample_rate))
    }
    pub fn reset(&mut self) {
        self.0.reset();
    }

    pub fn run(&mut self, l: &mut [f32], r: &mut [f32], cue: &Cue, set: &SliceSet) {
        let p = &mut self.0;
        if p.rest(l, r, cue) {
            return;
        }
        if cue.enter {
            (p.left, p.count) = (0.0, 0);
        }
        for (l, r) in l.iter_mut().zip(r) {
            p.ring.push([*l, *r]);
            if p.left <= 0.0 && cue.on.is_some() {
                let wild = hash(cue.seed, p.count * 2) < set.chaos;
                let back = if wild {
                    1 + (hash(cue.seed, p.count * 2 + 1) * 16.0) as u32
                } else {
                    set.back
                };
                let lag = cue.samples(back as f64).min(p.ring.reach()).round();
                p.go(p.ring.now() - 1.0 - lag);
                p.left += cue.samples(set.size);
                p.count += 1;
            }
            p.left -= 1.0;
            p.play(l, r, 1.0, 1.0, cue);
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ReverseSet {
    /// Steps played backwards at a time; `None`: the whole block.
    pub chunk: Option<f64>,
    pub speed: f32,
}

/// Plays what just sounded, backwards.
pub struct Reverse(Player);

impl Reverse {
    pub fn new(sample_rate: f32) -> Self {
        Self(Player::new(sample_rate))
    }
    pub fn reset(&mut self) {
        self.0.reset();
    }

    pub fn run(&mut self, l: &mut [f32], r: &mut [f32], cue: &Cue, set: &ReverseSet) {
        let p = &mut self.0;
        if p.rest(l, r, cue) {
            return;
        }
        if cue.enter {
            p.left = 0.0;
        }
        let speed = set.speed as f64;
        // The head runs away from the present: turn round before the past runs out.
        let most = p.ring.reach() / (1.0 + speed) - 8.0;
        for (l, r) in l.iter_mut().zip(r) {
            p.ring.push([*l, *r]);
            if p.left <= 0.0 && cue.on.is_some() {
                p.go(p.ring.now() - 1.0);
                p.left += cue.samples(set.chunk.unwrap_or(cue.len)).min(most);
            }
            p.left -= 1.0;
            p.play(l, r, -speed, 1.0, cue);
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct StutterSet {
    /// Length of the repeated slice in steps.
    pub size: f64,
    /// Repeats get shorter through the block, 0..1.
    pub ramp: f32,
    /// Semitones reached at the end of the block.
    pub pitch: f32,
    /// Repeats get quieter through the block, 0..1.
    pub decay: f32,
}

/// Repeats the first moment of the block.
pub struct Stutter(Player);

impl Stutter {
    /// Full Ramp makes the last repeats this many times shorter.
    const RAMP: f32 = 8.0;

    pub fn new(sample_rate: f32) -> Self {
        Self(Player::new(sample_rate))
    }
    pub fn reset(&mut self) {
        self.0.reset();
    }

    pub fn run(&mut self, l: &mut [f32], r: &mut [f32], cue: &Cue, set: &StutterSet) {
        let p = &mut self.0;
        if p.rest(l, r, cue) {
            return;
        }
        let size = |at: f32| {
            let shorter = Self::RAMP.powf(set.ramp * at) as f64;
            cue.samples(set.size / shorter)
        };
        if cue.enter {
            // The first pass is the live sound, so the block starts right on time.
            p.from = p.ring.now();
            p.go(p.from);
            p.left = size(0.0);
            p.count = 0;
        }
        for (i, (l, r)) in l.iter_mut().zip(r).enumerate() {
            p.ring.push([*l, *r]);
            let at = cue.progress(i);
            if p.left <= 0.0 && cue.on.is_some() {
                p.head.jump(p.from);
                p.left += size(at);
                p.count += 1;
            }
            p.left -= 1.0;
            let speed = if p.count == 0 || set.pitch == 0.0 {
                1.0
            } else {
                semitones(set.pitch * at)
            };
            p.play(l, r, speed, 1.0 - set.decay * at, cue);
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct FreezeSet {
    pub size_ms: f32,
    /// Scatters the grains over the last moments, 0..1.
    pub spray: f32,
    /// Semitones.
    pub pitch: f32,
}

/// Catches the first moment of the block and holds it with overlapping grains.
pub struct Freeze {
    ring: Ring,
    edge: Edge,
    edge_step: f32,
    sample_rate: f32,
    /// End of the moment that is held, and samples until it has been heard.
    from: f64,
    wait: f64,
    /// Position and phase (0..1) of the two grains.
    grains: [(f64, f32); 2],
    count: u32,
}

impl Freeze {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            ring: Ring::new(sample_rate),
            edge: Edge::default(),
            edge_step: 1.0 / (EDGE_S * sample_rate),
            sample_rate,
            from: 0.0,
            wait: 0.0,
            grains: [(0.0, 0.0); 2],
            count: 0,
        }
    }
    pub fn reset(&mut self) {
        self.ring.clear();
        self.edge = Edge::default();
    }

    pub fn run(&mut self, l: &mut [f32], r: &mut [f32], cue: &Cue, set: &FreezeSet) {
        if self.edge.idle(cue) {
            for (&l, &r) in l.iter().zip(&*r) {
                self.ring.push([l, r]);
            }
            return;
        }
        let size = (set.size_ms * 0.001 * self.sample_rate).max(64.0);
        let speed = semitones(set.pitch);
        let span = size as f64 * speed.max(1.0);
        if cue.enter {
            // Live until there is something to hold. What was held before fades meanwhile.
            self.wait = span.min(cue.samples(1.0)).round();
        }
        for (l, r) in l.iter_mut().zip(r) {
            self.ring.push([*l, *r]);
            if self.wait > 0.0 {
                self.wait -= 1.0;
                if self.wait <= 0.0 {
                    self.from = self.ring.now();
                    self.count = 0;
                    // One grain starts halfway, at full level: no gap at the start.
                    self.grains = [(self.from - span / 2.0, 0.5), (self.from - span, 0.0)];
                }
            }
            let held = Cue {
                on: cue.on.filter(|_| self.wait <= 0.0),
                ..*cue
            };
            if self.edge.idle(&held) {
                continue;
            }
            let mut y = [0.0; 2];
            for (pos, phase) in &mut self.grains {
                if *phase >= 1.0 {
                    self.count += 1;
                    let away = hash(cue.seed, self.count) * set.spray * 1.5 * size;
                    *phase -= 1.0;
                    *pos = self.from - span - away as f64;
                }
                let window = 0.5 - 0.5 * (TAU * *phase).cos();
                let x = self.ring.read(*pos);
                y[0] += x[0] * window;
                y[1] += x[1] * window;
                *pos += speed;
                *phase += 1.0 / size;
            }
            blend(l, r, y, self.edge.next(&held, self.edge_step));
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TapeSet {
    /// Spins up instead of stopping.
    pub up: bool,
    /// Part of the block it takes, 0..1.
    pub time: f32,
}

/// A tape machine that stops, or starts.
pub struct Tape {
    player: Player,
    gain: f32,
}

impl Tape {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            player: Player::new(sample_rate),
            gain: 1.0,
        }
    }
    pub fn reset(&mut self) {
        self.player.reset();
    }

    pub fn run(&mut self, l: &mut [f32], r: &mut [f32], cue: &Cue, set: &TapeSet) {
        let p = &mut self.player;
        if p.rest(l, r, cue) {
            return;
        }
        if cue.enter {
            if p.edge.0 == 0.0 {
                self.gain = 1.0;
            }
            p.go(p.ring.now());
        }
        for (i, (l, r)) in l.iter_mut().zip(r).enumerate() {
            p.ring.push([*l, *r]);
            let at = (cue.progress(i) / set.time.max(0.01)).min(1.0);
            let speed = if set.up { at } else { 1.0 - at };
            // Below a tenth of the speed only a rumble is left: fade it out.
            // One stop right after another comes back as fast as the head jumps.
            let gain = (speed * 10.0).min(1.0);
            self.gain += (gain - self.gain).clamp(-p.fade_step, p.fade_step);
            p.play(l, r, speed as f64, self.gain, cue);
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct GateSet {
    /// Steps per pulse.
    pub size: f64,
    /// Open part of each pulse, 0..1.
    pub hold: f32,
    /// How much each pulse fades while open, 0..1.
    pub fade: f32,
}

/// Chops the sound into pulses.
pub struct Gate {
    edge: Edge,
    edge_step: f32,
    gain: f32,
    coef: f32,
}

impl Gate {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            edge: Edge::default(),
            edge_step: 1.0 / (EDGE_S * sample_rate),
            gain: 1.0,
            coef: 1.0 - (-1.0 / (0.0007 * sample_rate)).exp(),
        }
    }
    pub fn reset(&mut self) {
        self.edge = Edge::default();
    }

    pub fn run(&mut self, l: &mut [f32], r: &mut [f32], cue: &Cue, set: &GateSet) {
        if self.edge.idle(cue) {
            return;
        }
        if cue.enter && self.edge.0 == 0.0 {
            self.gain = 1.0;
        }
        for (i, (l, r)) in l.iter_mut().zip(r).enumerate() {
            let pulse = ((cue.at + i as f64 * cue.rate) / set.size).fract() as f32;
            let open = if pulse < set.hold {
                1.0 - set.fade * pulse / set.hold
            } else {
                0.0
            };
            self.gain += (open - self.gain) * self.coef;
            let y = [*l * self.gain, *r * self.gain];
            blend(l, r, y, self.edge.next(cue, self.edge_step));
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterKind {
    LowPass,
    BandPass,
    HighPass,
}

#[derive(Debug, Clone, Copy)]
pub struct FilterSet {
    pub kind: FilterKind,
    /// The cutoff goes from here to there over the block.
    pub from_hz: f32,
    pub to_hz: f32,
    /// 0..1
    pub reso: f32,
}

/// A resonant filter that sweeps over the block.
pub struct Filter {
    edge: Edge,
    edge_step: f32,
    sample_rate: f32,
    a: Frame,
    b: Frame,
    /// How much of the low, band and high output is heard: a change of type fades.
    kinds: [f32; 3],
    /// How far the sweep has come (0..1).
    swept: f32,
}

impl Filter {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            edge: Edge::default(),
            edge_step: 1.0 / (EDGE_S * sample_rate),
            sample_rate,
            a: [0.0; 2],
            b: [0.0; 2],
            kinds: [0.0; 3],
            swept: 0.0,
        }
    }
    pub fn reset(&mut self) {
        self.edge = Edge::default();
        (self.a, self.b) = ([0.0; 2], [0.0; 2]);
    }

    pub fn run(&mut self, l: &mut [f32], r: &mut [f32], cue: &Cue, set: &FilterSet) {
        if self.edge.idle(cue) {
            return;
        }
        let kinds = match set.kind {
            FilterKind::LowPass => [1.0, 0.0, 0.0],
            FilterKind::BandPass => [0.0, 1.0, 0.0],
            FilterKind::HighPass => [0.0, 0.0, 1.0],
        };
        if cue.enter && self.edge.0 == 0.0 {
            (self.a, self.b) = ([0.0; 2], [0.0; 2]);
            self.kinds = kinds;
        }
        let g = |at: f32| {
            let hz = set.from_hz * (set.to_hz / set.from_hz).powf(at);
            (PI * (hz / self.sample_rate).min(0.45)).tan()
        };
        // Exact at both ends of the chunk, a straight line between.
        // A block cut short fades out where the sweep was.
        let (from, to) = match cue.on {
            Some(_) => (cue.progress(0), cue.progress(l.len())),
            None => (self.swept, self.swept),
        };
        self.swept = to;
        let (g0, g1) = (g(from), g(to));
        let slope = (g1 - g0) / l.len() as f32;
        let k = 2.0 - 1.92 * set.reso;
        for (i, (l, r)) in l.iter_mut().zip(r).enumerate() {
            let g = g0 + slope * i as f32;
            let d = 1.0 / (1.0 + g * (g + k));
            for (now, to) in self.kinds.iter_mut().zip(kinds) {
                *now += (to - *now).clamp(-self.edge_step, self.edge_step);
            }
            let mut y = [0.0; 2];
            for (ch, x) in [*l, *r].into_iter().enumerate() {
                // The band goes through a soft limit: resonance sings instead of exploding.
                let high = (x - (g + k) * self.a[ch] - self.b[ch]) * d;
                let band = g * high + self.a[ch];
                let low = g * band + self.b[ch];
                self.a[ch] = 4.0 * ((g * high + band) / 4.0).tanh();
                self.b[ch] = g * band + low;
                y[ch] =
                    low * self.kinds[0] + band * k.max(0.5) * self.kinds[1] + high * self.kinds[2];
            }
            blend(l, r, y, self.edge.next(cue, self.edge_step));
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CrushSet {
    pub drive_db: f32,
    pub bits: f32,
    /// Sample rate to fall to.
    pub rate_hz: f32,
}

/// Overdrive, fewer bits and a lower sample rate.
pub struct Crush {
    edge: Edge,
    edge_step: f32,
    sample_rate: f32,
    held: Frame,
    phase: f32,
}

impl Crush {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            edge: Edge::default(),
            edge_step: 1.0 / (EDGE_S * sample_rate),
            sample_rate,
            held: [0.0; 2],
            phase: 1.0,
        }
    }
    pub fn reset(&mut self) {
        self.edge = Edge::default();
        self.phase = 1.0;
    }

    pub fn run(&mut self, l: &mut [f32], r: &mut [f32], cue: &Cue, set: &CrushSet) {
        if self.edge.idle(cue) {
            return;
        }
        let drive = 10f32.powf(set.drive_db / 20.0);
        // Keeps the level of a sound around -12 dB about the same.
        let trim = 0.25 / (0.25 * drive).tanh();
        let trim = if set.drive_db > 0.0 { trim } else { 1.0 };
        let levels = 2f32.powf(set.bits - 1.0);
        let step = (set.rate_hz / self.sample_rate).min(1.0);
        for (l, r) in l.iter_mut().zip(r) {
            self.phase += step;
            if self.phase >= 1.0 {
                self.phase -= 1.0;
                self.held = [*l, *r].map(|x| {
                    let x = if set.drive_db > 0.0 {
                        (x * drive).tanh()
                    } else {
                        x
                    };
                    (x * levels).round() / levels * trim
                });
            }
            blend(l, r, self.held, self.edge.next(cue, self.edge_step));
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct DubSet {
    /// Steps between echoes.
    pub time: f64,
    /// 0..1
    pub feedback: f32,
    /// Each echo loses the highs above this.
    pub tone_hz: f32,
}

/// Throws a moment into a tape echo. The echoes ring on after the block.
pub struct Dub {
    ring: Ring,
    head: Head,
    fade_step: f32,
    edge: Edge,
    edge_step: f32,
    sample_rate: f32,
    lag: f64,
    low: Frame,
    rumble: Frame,
    /// Samples since the last sound went round.
    quiet: u32,
}

impl Dub {
    const SILENCE: f32 = 1e-5;

    pub fn new(sample_rate: f32) -> Self {
        Self {
            ring: Ring::new(sample_rate),
            head: Head::default(),
            fade_step: Head::fade_step(sample_rate) / 20.0,
            edge: Edge::default(),
            edge_step: 1.0 / (EDGE_S * sample_rate),
            sample_rate,
            lag: 0.0,
            low: [0.0; 2],
            rumble: [0.0; 2],
            quiet: u32::MAX,
        }
    }
    pub fn reset(&mut self) {
        self.ring.clear();
        self.edge = Edge::default();
        (self.low, self.rumble) = ([0.0; 2], [0.0; 2]);
        self.quiet = u32::MAX;
    }

    pub fn run(&mut self, l: &mut [f32], r: &mut [f32], cue: &Cue, set: &DubSet) {
        let asleep = self.quiet as f64 > self.ring.reach();
        if asleep && self.edge.idle(cue) {
            return;
        }
        let lag = cue.samples(set.time).min(self.ring.reach()).round();
        if asleep {
            // Nothing in the loop: start clean.
            self.quiet = 0;
            self.head.set(self.ring.now() - lag);
            self.lag = lag;
        } else if (lag - self.lag).abs() > 1.0 {
            self.lag = lag;
            self.head.jump(self.ring.now() - lag);
        }
        let pole = |hz: f32| 1.0 - (-TAU * hz / self.sample_rate).exp();
        let (tone, cut) = (pole(set.tone_hz), pole(120.0));
        for (l, r) in l.iter_mut().zip(r) {
            let send = self.edge.next(cue, self.edge_step);
            let echo = self.head.read(&self.ring, 1.0, self.fade_step);
            let x = [*l, *r];
            let mut back = [0.0; 2];
            for ch in 0..2 {
                self.low[ch] += (echo[ch] - self.low[ch]) * tone;
                self.rumble[ch] += (self.low[ch] - self.rumble[ch]) * cut;
                back[ch] = self.low[ch] - self.rumble[ch];
            }
            // Crossed, so the echoes wander from side to side.
            self.ring.push([
                x[0] * send + (back[1] * set.feedback).tanh(),
                x[1] * send + (back[0] * set.feedback).tanh(),
            ]);
            let loud = back[0].abs().max(back[1].abs()) > Self::SILENCE || send > 0.0;
            self.quiet = if loud {
                0
            } else {
                self.quiet.saturating_add(1)
            };
            *l += back[0];
            *r += back[1];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f32 = 48_000.0;
    /// 6000 samples a step: 120 BPM.
    const STEP: usize = 6000;

    fn cue(at: usize, len: usize) -> Cue {
        Cue {
            on: Some(1.0),
            enter: at == 0,
            at: at as f64 / STEP as f64,
            len: len as f64,
            rate: 1.0 / STEP as f64,
            seed: 3,
        }
    }

    /// Ramp up to the block, then `len` steps with the effect on. The value is the time.
    fn over(len: usize, mut run: impl FnMut(&mut [f32], &mut [f32], &Cue)) -> Vec<f32> {
        let time = |i: usize| i as f32 / 1e6;
        let mut x: Vec<f32> = (0..STEP * 4 + STEP * len).map(time).collect();
        let mut y = x.clone();
        let off = Cue {
            on: None,
            ..cue(0, len)
        };
        let (a, b) = x.split_at_mut(STEP * 4);
        let (c, d) = y.split_at_mut(STEP * 4);
        run(a, c, &off);
        for k in (0..STEP * len).step_by(32) {
            let e = (k + 32).min(STEP * len);
            run(&mut b[k..e], &mut d[k..e], &cue(k, len));
        }
        assert_eq!(x, y);
        x[STEP * 4..].to_vec()
    }

    /// The time a sample was taken from, relative to the start of the block.
    fn origin(v: f32) -> f32 {
        v * 1e6 - (STEP * 4) as f32
    }

    #[test]
    fn stutter_repeats_the_first_moment() {
        let mut fx = Stutter::new(SR);
        let set = StutterSet {
            size: 0.5,
            ramp: 0.0,
            pitch: 0.0,
            decay: 0.0,
        };
        let out = over(2, |l, r, c| fx.run(l, r, c, &set));
        for i in [100, 2900, 3100, 5900, 6100, 9200, 11_900] {
            let want = (i % 3000) as f32;
            assert!(
                (origin(out[i]) - want).abs() < 2.0,
                "{} at {i}",
                origin(out[i])
            );
        }
    }

    #[test]
    fn reverse_runs_backwards_from_the_block() {
        let mut fx = Reverse::new(SR);
        let set = ReverseSet {
            chunk: None,
            speed: 1.0,
        };
        let out = over(2, |l, r, c| fx.run(l, r, c, &set));
        for i in [200, 5000, 11_000] {
            assert!(
                (origin(out[i]) + i as f32).abs() < 3.0,
                "{}",
                origin(out[i])
            );
        }
    }

    #[test]
    fn slice_looks_back_whole_steps() {
        let mut fx = Slice::new(SR);
        let set = SliceSet {
            back: 2,
            chaos: 0.0,
            size: 1.0,
        };
        let out = over(2, |l, r, c| fx.run(l, r, c, &set));
        for i in [200, 5000, 11_000] {
            let want = i as f32 - 2.0 * STEP as f32;
            assert!((origin(out[i]) - want).abs() < 2.0, "{}", origin(out[i]));
        }
    }

    #[test]
    fn tape_comes_to_a_stop() {
        let mut fx = Tape::new(SR);
        let set = TapeSet {
            up: false,
            time: 1.0,
        };
        let out = over(1, |l, r, c| fx.run(l, r, c, &set));
        // Speed falls in a line, so by half time it has played three eighths of the block.
        assert!((origin(out[3000]) - 2250.0).abs() < 5.0);
        assert!(out[5999].abs() < 1e-4);
    }

    #[test]
    fn freeze_holds_the_level() {
        let mut fx = Freeze::new(SR);
        let set = FreezeSet {
            size_ms: 40.0,
            spray: 0.0,
            pitch: 0.0,
        };
        let (mut l, mut r) = (vec![0.5; 48_000], vec![0.5; 48_000]);
        let off = Cue {
            on: None,
            ..cue(0, 4)
        };
        fx.run(&mut l[..24_000], &mut r[..24_000], &off, &set);
        // Silence comes in after the first moment, the frozen sound goes on.
        l[26_100..].fill(0.0);
        r[26_100..].fill(0.0);
        for k in (0..24_000).step_by(32) {
            let at = 24_000 + k..24_000 + k + 32;
            fx.run(&mut l[at.clone()], &mut r[at], &cue(k, 4), &set);
        }
        assert!(l[24_000..].iter().all(|v| (v - 0.5).abs() < 0.01));
    }

    #[test]
    fn dub_echoes_on_time_and_dies_out() {
        let mut fx = Dub::new(SR);
        let set = DubSet {
            time: 3.0,
            feedback: 0.5,
            tone_hz: 12_000.0,
        };
        let n = 48_000 * 20;
        let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
        l[0] = 1.0;
        r[0] = 1.0;
        for k in (0..n).step_by(32) {
            let mut c = cue(k, 1);
            c.on = (k < STEP).then_some(1.0);
            let e = (k + 32).min(n);
            // Wide open from the first sample.
            fx.edge.0 = if k == 0 { 1.0 } else { fx.edge.0 };
            fx.run(&mut l[k..e], &mut r[k..e], &c, &set);
        }
        let first = (1000..30_000)
            .max_by(|&a, &b| l[a].total_cmp(&l[b]))
            .unwrap();
        assert!(first.abs_diff(3 * STEP) < 3, "echo at {first}");
        assert!(l[n - 1000..].iter().all(|&v| v == 0.0), "asleep again");
    }

    #[test]
    fn full_resonance_stays_bounded() {
        for kind in [
            FilterKind::LowPass,
            FilterKind::BandPass,
            FilterKind::HighPass,
        ] {
            let mut fx = Filter::new(SR);
            let set = FilterSet {
                kind,
                from_hz: 40.0,
                to_hz: 18_000.0,
                reso: 1.0,
            };
            let mut x: Vec<f32> = (0..48_000).map(|i| hash(i, 9) * 2.0 - 1.0).collect();
            let mut y = x.clone();
            for k in (0..48_000).step_by(32) {
                fx.run(&mut x[k..k + 32], &mut y[k..k + 32], &cue(k, 8), &set);
            }
            assert!(x.iter().all(|v| v.abs() < 12.0), "{kind:?}");
        }
    }
}
