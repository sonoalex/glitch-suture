//! Reads the grid along with the host and runs the effects.

use crate::fx::*;
use crate::pattern::{Grid, Hit, Lane, LANES};
use crate::scope::{Peaks, Scope, BINS};
use crate::split::Split;

const CHUNK: usize = 32;
/// Fade when Bypass or Keep lows is switched.
const FADE_S: f32 = 0.01;
pub const STEPS_PER_BEAT: f64 = 4.0;

#[derive(Debug, Clone, Copy)]
pub struct Settings {
    pub bypass: bool,
    /// 0..1
    pub mix: f32,
    /// Linear.
    pub output: f32,
    /// Everything below this frequency stays as it is.
    pub keep_hz: Option<f32>,
    /// Lanes that play.
    pub lanes: [bool; LANES],
    pub slice: SliceSet,
    pub reverse: ReverseSet,
    pub stutter: StutterSet,
    pub freeze: FreezeSet,
    pub tape: TapeSet,
    pub gate: GateSet,
    pub filter: FilterSet,
    pub crush: CrushSet,
    pub dub: DubSet,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            bypass: false,
            mix: 1.0,
            output: 1.0,
            keep_hz: None,
            lanes: [true; LANES],
            slice: SliceSet {
                back: 4,
                chaos: 0.0,
                size: 1.0,
            },
            reverse: ReverseSet {
                chunk: None,
                speed: 1.0,
            },
            stutter: StutterSet {
                size: 0.5,
                ramp: 0.0,
                pitch: 0.0,
                decay: 0.0,
            },
            freeze: FreezeSet {
                size_ms: 90.0,
                spray: 0.2,
                pitch: 0.0,
            },
            tape: TapeSet {
                up: false,
                time: 1.0,
            },
            gate: GateSet {
                size: 0.5,
                hold: 0.5,
                fade: 0.0,
            },
            filter: FilterSet {
                kind: FilterKind::LowPass,
                from_hz: 300.0,
                to_hz: 6000.0,
                reso: 0.6,
            },
            crush: CrushSet {
                drive_db: 12.0,
                bits: 8.0,
                rate_hz: 9000.0,
            },
            dub: DubSet {
                time: 3.0,
                feedback: 0.55,
                tone_hz: 3500.0,
            },
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Transport {
    pub playing: bool,
    pub bpm: f64,
    /// Position of the first sample in quarter notes, if the host tells.
    pub beat: Option<f64>,
}

/// The block a lane is in, and the step it began on, counted from the start of the song.
type Active = Option<(i64, Hit)>;

pub struct Engine {
    sample_rate: f32,
    slice: Slice,
    reverse: Reverse,
    stutter: Stutter,
    freeze: Freeze,
    tape: Tape,
    gate: Gate,
    filter: Filter,
    crush: Crush,
    dub: Dub,
    split: Split,
    /// How much of the sound goes through the split (0..1).
    split_mix: f32,
    /// 1 while on, 0 in bypass.
    on: f32,
    active: [Active; LANES],
    /// The step the lanes were last read for.
    step: Option<i64>,
    /// Song position for hosts that do not tell theirs, in steps.
    free: f64,
    last_bin: usize,
    peaks: Peaks,
}

impl Engine {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            slice: Slice::new(sample_rate),
            reverse: Reverse::new(sample_rate),
            stutter: Stutter::new(sample_rate),
            freeze: Freeze::new(sample_rate),
            tape: Tape::new(sample_rate),
            gate: Gate::new(sample_rate),
            filter: Filter::new(sample_rate),
            crush: Crush::new(sample_rate),
            dub: Dub::new(sample_rate),
            split: Split::new(sample_rate),
            split_mix: 0.0,
            on: 1.0,
            active: [None; LANES],
            step: None,
            free: 0.0,
            last_bin: usize::MAX,
            peaks: Peaks::default(),
        }
    }

    pub fn reset(&mut self) {
        self.slice.reset();
        self.reverse.reset();
        self.stutter.reset();
        self.freeze.reset();
        self.tape.reset();
        self.gate.reset();
        self.filter.reset();
        self.crush.reset();
        self.dub.reset();
        self.split.reset();
        self.split_mix = 0.0;
        self.active = [None; LANES];
        self.step = None;
        self.free = 0.0;
    }

    /// Runs `left` / `right` in place. Give `scope` only while somebody looks at it.
    pub fn process(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        set: &Settings,
        transport: Transport,
        grid: &Grid,
        scope: Option<&Scope>,
    ) {
        let n = left.len();
        assert_eq!(n, right.len());
        let bpm = if transport.bpm.is_finite() && transport.bpm > 0.0 {
            transport.bpm.clamp(10.0, 1000.0)
        } else {
            120.0
        };
        let rate = bpm / 60.0 * STEPS_PER_BEAT / self.sample_rate as f64;
        let start = match (transport.playing, transport.beat) {
            (false, _) => {
                self.free = 0.0;
                None
            }
            (true, Some(beat)) if beat.is_finite() && beat.abs() < 1e9 => {
                Some(beat * STEPS_PER_BEAT)
            }
            (true, _) => Some(self.free),
        };

        let mut at = 0;
        while at < n {
            let mut end = (at + CHUNK).min(n);
            // A hair early beats a sample late when the host's position is rounded.
            let pos = start.map(|s| s + at as f64 * rate + rate * 1e-3);
            if let Some(pos) = pos {
                let to_next = ((pos.floor() + 1.0 - pos) / rate).ceil().max(1.0);
                end = end.min(at + to_next.min(CHUNK as f64) as usize);
            }
            let entered = self.read_grid(pos, set, grid);
            let (l, r) = (&mut left[at..end], &mut right[at..end]);
            self.chunk(l, r, pos, rate, entered, set, grid, scope);
            at = end;
        }
        if let Some(start) = start {
            self.free = start + n as f64 * rate;
        }
        if let Some(scope) = scope {
            let steps = grid.steps() as f64;
            scope.publish(start.map_or(-1.0, |s| {
                ((s + n as f64 * rate).rem_euclid(steps) / steps) as f32
            }));
        }
    }

    /// Looks up the blocks at each new step. Tells which lanes start one.
    fn read_grid(&mut self, pos: Option<f64>, set: &Settings, grid: &Grid) -> [bool; LANES] {
        let step = pos.map(|p| p.floor() as i64);
        let mut entered = [false; LANES];
        if step == self.step {
            return entered;
        }
        self.step = step;
        let steps = grid.steps() as i64;
        for lane in 0..LANES {
            let next: Active = step.filter(|_| set.lanes[lane]).and_then(|step| {
                let here = step.rem_euclid(steps);
                let hit = grid.hit(lane, here as usize)?;
                Some((step - here + hit.start as i64, hit))
            });
            entered[lane] = match (next, self.active[lane]) {
                (Some((a, _)), Some((b, _))) => a != b,
                (Some(_), None) => true,
                _ => false,
            };
            self.active[lane] = next;
        }
        entered
    }

    #[allow(clippy::too_many_arguments)]
    fn chunk(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        pos: Option<f64>,
        rate: f64,
        entered: [bool; LANES],
        set: &Settings,
        grid: &Grid,
        scope: Option<&Scope>,
    ) {
        let n = left.len();
        let fade = 1.0 / (FADE_S * self.sample_rate);
        let mut raw = [[0f32; CHUNK]; 2];
        raw[0][..n].copy_from_slice(left);
        raw[1][..n].copy_from_slice(right);

        // The lows step aside; `dry` is what the effects get.
        let mut low = [[0f32; CHUNK]; 2];
        let target = if set.keep_hz.is_some() { 1.0 } else { 0.0 };
        if self.split_mix > 0.0 || target > 0.0 {
            if let Some(hz) = set.keep_hz {
                self.split.tune(hz);
            }
            for i in 0..n {
                let (lo, hi) = self.split.run(left[i], right[i]);
                self.split_mix += (target - self.split_mix).clamp(-fade, fade);
                let m = self.split_mix;
                left[i] += (hi[0] - left[i]) * m;
                right[i] += (hi[1] - right[i]) * m;
                (low[0][i], low[1][i]) = (lo[0] * m, lo[1] * m);
            }
            if self.split_mix == 0.0 {
                self.split.reset();
            }
        }
        let mut dry = [[0f32; CHUNK]; 2];
        dry[0][..n].copy_from_slice(left);
        dry[1][..n].copy_from_slice(right);

        let cue = |lane: Lane| {
            let i = lane as usize;
            match (self.active[i], pos) {
                (Some((start, hit)), Some(pos)) => Cue {
                    on: Some(hit.amount),
                    enter: entered[i],
                    at: (pos - start as f64).max(0.0),
                    len: hit.len as f64,
                    rate,
                    seed: hit.start as u32 + 1,
                },
                _ => Cue {
                    on: None,
                    enter: false,
                    at: 1.0,
                    len: 1.0,
                    rate,
                    seed: 0,
                },
            }
        };
        let (l, r) = (&mut *left, &mut *right);
        self.slice.run(l, r, &cue(Lane::Slice), &set.slice);
        self.reverse.run(l, r, &cue(Lane::Reverse), &set.reverse);
        self.stutter.run(l, r, &cue(Lane::Stutter), &set.stutter);
        self.freeze.run(l, r, &cue(Lane::Freeze), &set.freeze);
        self.tape.run(l, r, &cue(Lane::Tape), &set.tape);
        self.gate.run(l, r, &cue(Lane::Gate), &set.gate);
        self.filter.run(l, r, &cue(Lane::Filter), &set.filter);
        self.crush.run(l, r, &cue(Lane::Crush), &set.crush);
        self.dub.run(l, r, &cue(Lane::Dub), &set.dub);

        let on = if set.bypass { 0.0 } else { 1.0 };
        for (ch, x) in [left, right].into_iter().enumerate() {
            let mut m = self.on;
            for i in 0..n {
                m += (on - m).clamp(-fade, fade);
                let wet = dry[ch][i] + (x[i] - dry[ch][i]) * set.mix;
                let out = (low[ch][i] + wet) * set.output;
                x[i] = if m == 1.0 {
                    out
                } else {
                    raw[ch][i] + (out - raw[ch][i]) * m
                };
                if let Some(scope) = scope {
                    // Both channels share a bin; it is filed with the second.
                    self.peaks.input.add(raw[ch][i]);
                    self.peaks.output.add(x[i]);
                    if ch == 1 {
                        self.draw(pos.map(|p| p + i as f64 * rate), grid, scope);
                    }
                }
            }
            if ch == 1 {
                self.on = m;
            }
        }
    }

    /// Files what was collected so far under the bins passed on the way to `pos`.
    #[inline]
    fn draw(&mut self, pos: Option<f64>, grid: &Grid, scope: &Scope) {
        let Some(pos) = pos else {
            self.last_bin = usize::MAX;
            self.peaks = Peaks::default();
            return;
        };
        let steps = grid.steps() as f64;
        let bin = ((pos.rem_euclid(steps) / steps * BINS as f64) as usize).min(BINS - 1);
        if bin == self.last_bin {
            return;
        }
        let passed = match self.last_bin {
            usize::MAX => 1,
            last => (bin + BINS - last) % BINS,
        };
        // A long way is a jump of the host, not samples that went by.
        for k in 0..if passed > BINS / 8 { 1 } else { passed } {
            scope.write((bin + BINS - k) % BINS, self.peaks);
        }
        self.last_bin = bin;
        self.peaks = Peaks::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::{factory, Pattern, PATTERNS};

    const SR: f32 = 48_000.0;
    /// Samples per step at 120 BPM.
    const STEP: usize = 6000;

    /// A drum loop of sorts: a decaying tone on each beat and noise on the offbeats.
    fn loop_of(n: usize) -> Vec<f32> {
        let mut seed = 1u32;
        (0..n)
            .map(|i| {
                let t = (i % 24_000) as f32 / SR;
                let kick = (std::f32::consts::TAU * 55.0 * t).sin() * (-t * 12.0).exp();
                let h = ((i + 12_000) % 24_000) as f32 / SR;
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let noise = seed as f32 / u32::MAX as f32 - 0.5;
                0.7 * kick + 0.5 * noise * (-h * 60.0).exp()
            })
            .collect()
    }

    fn run(set: &Settings, p: &Pattern, x: &[f32], block: usize, playing: bool) -> Vec<f32> {
        let grid = Grid::new(p);
        let mut e = Engine::new(SR);
        let (mut l, mut r) = (x.to_vec(), x.to_vec());
        for (k, (l, r)) in l.chunks_mut(block).zip(r.chunks_mut(block)).enumerate() {
            let t = Transport {
                playing,
                bpm: 120.0,
                beat: Some((k * block) as f64 / 24_000.0),
            };
            e.process(l, r, set, t, &grid, None);
        }
        l
    }

    #[test]
    fn untouched_when_it_should_be() {
        let x = loop_of(96_000);
        let set = Settings::default();
        assert_eq!(run(&set, &Pattern::default(), &x, 512, true), x, "empty");
        for i in 0..PATTERNS {
            let p = factory(i);
            assert_eq!(run(&set, &p, &x, 512, false), x, "stopped, {i}");
            let off = Settings {
                lanes: [false; LANES],
                ..set
            };
            assert_eq!(run(&off, &p, &x, 512, true), x, "lanes off, {i}");
        }
    }

    #[test]
    fn only_the_drawn_steps_change() {
        let x = loop_of(STEP * 16);
        for lane in [Lane::Slice, Lane::Stutter, Lane::Tape, Lane::Crush] {
            let p = Pattern::of(16, &[(lane, 5, 2, 100)]);
            let y = run(&Settings::default(), &p, &x, 480, true);
            assert_eq!(y[..5 * STEP], x[..5 * STEP], "{lane:?} starts early");
            let after = 7 * STEP + 200;
            assert_eq!(y[after..], x[after..], "{lane:?} ends late");
            assert_ne!(y[5 * STEP..7 * STEP], x[5 * STEP..7 * STEP], "{lane:?}");
        }
    }

    #[test]
    fn a_stutter_lands_on_the_sample() {
        let x = loop_of(STEP * 16);
        let p = Pattern::of(16, &[(Lane::Stutter, 4, 2, 100)]);
        // Blocks that never line up with a step.
        let y = run(&Settings::default(), &p, &x, 441, true);
        let slice = 4 * STEP..4 * STEP + 2900;
        for k in 1..4 {
            for i in slice.clone().skip(60) {
                assert!((y[i + k * 3000] - x[i]).abs() < 1e-3, "repeat {k} at {i}");
            }
        }
    }

    #[test]
    fn block_size_does_not_change_the_sound() {
        let x = loop_of(STEP * 32);
        let set = Settings {
            keep_hz: Some(120.0),
            ..Settings::default()
        };
        for i in 0..PATTERNS {
            let a = run(&set, &factory(i), &x, 480, true);
            for block in [96, 4800] {
                let b = run(&set, &factory(i), &x, block, true);
                let worst = a
                    .iter()
                    .zip(&b)
                    .fold(0f32, |m, (a, b)| m.max((a - b).abs()));
                assert!(worst < 0.02, "{worst} in pattern {i}, blocks of {block}");
            }
        }
    }

    #[test]
    fn keep_lows_keeps_the_kick() {
        let sine: Vec<f32> = (0..STEP * 16)
            .map(|i| (std::f32::consts::TAU * 40.0 * i as f32 / SR).sin())
            .collect();
        let p = Pattern::of(16, &[(Lane::Tape, 4, 8, 100), (Lane::Gate, 4, 8, 100)]);
        let level = |hz| {
            let set = Settings {
                keep_hz: hz,
                tape: TapeSet {
                    up: false,
                    time: 0.5,
                },
                ..Settings::default()
            };
            let y = run(&set, &p, &sine, 512, true);
            y[11 * STEP..12 * STEP]
                .iter()
                .fold(0f32, |m, v| m.max(v.abs()))
        };
        assert!(level(None) < 0.2);
        assert!((level(Some(150.0)) - 1.0).abs() < 0.05);
    }

    #[test]
    fn no_clicks_on_a_steady_tone() {
        // 200 Hz moves by 0.013 a sample at this level: a click would stand out.
        let x: Vec<f32> = (0..STEP * 32)
            .map(|i| 0.5 * (std::f32::consts::TAU * 200.0 * i as f32 / SR).sin())
            .collect();
        for lane in [
            Lane::Slice,
            Lane::Reverse,
            Lane::Stutter,
            Lane::Freeze,
            Lane::Tape,
            Lane::Gate,
            Lane::Filter,
            Lane::Dub,
        ] {
            let p = Pattern::of(
                16,
                &[(lane, 2, 3, 100), (lane, 5, 2, 100), (lane, 9, 1, 50)],
            );
            let y = run(&Settings::default(), &p, &x, 512, true);
            let jump = y.windows(2).fold(0f32, |m, w| m.max((w[1] - w[0]).abs()));
            assert!(jump < 0.06, "{lane:?}: {jump} in one sample");
        }
    }

    #[test]
    fn the_same_every_time_round() {
        let x = loop_of(STEP * 64);
        let set = Settings {
            slice: SliceSet {
                chaos: 1.0,
                back: 1,
                size: 1.0,
            },
            ..Settings::default()
        };
        // Noise differs from bar to bar; play the same bar over and over.
        let x: Vec<f32> = (0..x.len()).map(|i| x[i % (STEP * 16)]).collect();
        let y = run(&set, &factory(2), &x, 512, true);
        let (a, b) = (STEP * 32, STEP * 64);
        let again = &run(&set, &factory(2), &x, 512, true)[a..b];
        assert_eq!(&y[a..b], again);
    }

    #[test]
    fn hostile_input_stays_finite() {
        let x = loop_of(9000);
        for (bpm, beat) in [
            (f64::NAN, f64::NAN),
            (0.0, -3.7),
            (1e9, 1e300),
            (-5.0, 0.0),
            (1e6, 7.0),
        ] {
            for i in 0..PATTERNS {
                let grid = Grid::new(&factory(i));
                let mut e = Engine::new(SR);
                let (mut l, mut r) = (x.clone(), x.clone());
                for (l, r) in l.chunks_mut(777).zip(r.chunks_mut(777)) {
                    let t = Transport {
                        playing: true,
                        bpm,
                        beat: Some(beat),
                    };
                    e.process(l, r, &Settings::default(), t, &grid, None);
                }
                assert!(l.iter().all(|v| v.is_finite()), "{bpm} {beat} {i}");
            }
        }
    }

    #[test]
    fn the_picture_follows_the_pattern() {
        let scope = Scope::default();
        let grid = Grid::new(&Pattern::of(16, &[(Lane::Gate, 8, 8, 100)]));
        let (mut l, mut r) = (vec![0.5; STEP * 18], vec![0.5; STEP * 18]);
        let t = Transport {
            playing: true,
            bpm: 120.0,
            beat: Some(0.0),
        };
        let set = Settings::default();
        Engine::new(SR).process(&mut l, &mut r, &set, t, &grid, Some(&scope));
        assert!((0..BINS).all(|b| scope.peaks(b).input.hi == 0.5));
        // The first bins hold the end of the last pulse.
        assert!((8..BINS / 2 - 1).all(|b| scope.peaks(b).output.hi == 0.5));
        assert!((BINS / 2..BINS).any(|b| scope.peaks(b).output.hi < 0.01));
        assert!((scope.phase().unwrap() - 2.0 / 16.0).abs() < 1e-3);
    }
}
