//! The recent past of a sound, and heads that play it from anywhere at any speed.

/// Seconds kept, at least.
const SECONDS: f32 = 5.0;

pub type Frame = [f32; 2];

pub struct Ring {
    data: Vec<Frame>,
    /// Frames written so far; the newest is at `now - 1`.
    now: u64,
}

impl Ring {
    pub fn new(sample_rate: f32) -> Self {
        let n = ((SECONDS * sample_rate.max(8000.0)) as usize).next_power_of_two();
        Self {
            data: vec![[0.0; 2]; n],
            // Far enough in that looking back never goes below zero.
            now: n as u64,
        }
    }

    pub fn clear(&mut self) {
        self.data.fill([0.0; 2]);
    }

    /// Position of the next frame to be written.
    pub fn now(&self) -> f64 {
        self.now as f64
    }

    /// How far back a head can be.
    pub fn reach(&self) -> f64 {
        (self.data.len() - 4) as f64
    }

    #[inline(always)]
    pub fn push(&mut self, x: Frame) {
        let i = self.now as usize & (self.data.len() - 1);
        self.data[i] = x;
        self.now += 1;
    }

    #[inline(always)]
    fn get(&self, i: i64) -> Frame {
        let newest = self.now as i64 - 1;
        self.data[i.clamp(newest - self.reach() as i64, newest) as usize & (self.data.len() - 1)]
    }

    /// Cubic interpolation; exact on whole positions.
    #[inline(always)]
    pub fn read(&self, pos: f64) -> Frame {
        let i = pos.floor();
        let f = (pos - i) as f32;
        let i = i as i64;
        if f == 0.0 {
            return self.get(i);
        }
        let [a, b, c, d] = [
            self.get(i - 1),
            self.get(i),
            self.get(i + 1),
            self.get(i + 2),
        ];
        std::array::from_fn(|k| {
            let (a, b, c, d) = (a[k], b[k], c[k], d[k]);
            let m0 = (c - a) * 0.5;
            let m1 = (d - b) * 0.5;
            let e = b - c;
            ((((2.0 * e + m0 + m1) * f - 3.0 * e - 2.0 * m0 - m1) * f) + m0) * f + b
        })
    }
}

/// Plays a [`Ring`]. Jumps are crossfaded, so they do not click.
#[derive(Default)]
pub struct Head {
    pos: f64,
    old: f64,
    old_speed: f64,
    speed: f64,
    /// 1 right after a jump, 0 when the old position is gone.
    fade: f32,
}

impl Head {
    /// Length of the crossfade: short, to keep the attack of a drum.
    const FADE_S: f32 = 0.001;

    pub fn fade_step(sample_rate: f32) -> f32 {
        1.0 / (Self::FADE_S * sample_rate)
    }

    /// Goes to `pos` at once: use when nothing is heard yet.
    pub fn set(&mut self, pos: f64) {
        self.pos = pos;
        self.fade = 0.0;
    }

    pub fn jump(&mut self, pos: f64) {
        (self.old, self.old_speed) = (self.pos, self.speed);
        self.pos = pos;
        self.fade = 1.0;
    }

    pub fn pos(&self) -> f64 {
        self.pos
    }

    #[inline(always)]
    pub fn read(&mut self, ring: &Ring, speed: f64, fade_step: f32) -> Frame {
        let mut y = ring.read(self.pos);
        self.pos += speed;
        self.speed = speed;
        if self.fade > 0.0 {
            let old = ring.read(self.old);
            self.old += self.old_speed;
            for k in 0..2 {
                y[k] += (old[k] - y[k]) * self.fade;
            }
            self.fade = (self.fade - fade_step).max(0.0);
        }
        y
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plays_back_what_was_recorded() {
        let mut r = Ring::new(48_000.0);
        let start = r.now();
        for i in 0..300_000 {
            r.push([i as f32, -(i as f32)]);
        }
        assert_eq!(r.read(start + 299_000.0), [299_000.0, -299_000.0]);
        assert!((r.read(start + 299_000.5)[0] - 299_000.5).abs() < 0.1);
        // Out of reach on either side gives the nearest there is.
        assert_eq!(r.read(start + 1e9), [299_999.0, -299_999.0]);
        assert!(r.read(-5.0)[0] > 0.0);
    }
}
