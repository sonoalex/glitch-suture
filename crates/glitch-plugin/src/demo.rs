//! Built-in techno loop for the demo window: kick, hats, clap and a stab, synced to the transport.

use nih_plug::prelude::*;
use std::f32::consts::TAU;

#[derive(Default)]
pub struct Demo {
    sample: u64,
    noise: u32,
}

impl Demo {
    pub fn fill(&mut self, buffer: &mut Buffer, t: &Transport) {
        let sr = t.sample_rate as f64;
        let step = sr * 15.0 / t.tempo.unwrap_or(120.0);
        let start = t.pos_samples().map_or(self.sample, |p| p.max(0) as u64);
        for (i, frame) in buffer.iter_samples().enumerate() {
            let at = (start + i as u64) as f64;
            // Seconds since the last of these steps, out of `every`.
            let since =
                |first: f64, every: f64| ((at - first * step).rem_euclid(every * step) / sr) as f32;
            self.noise = self
                .noise
                .wrapping_mul(1_664_525)
                .wrapping_add(1_013_904_223);
            let noise = (self.noise >> 8) as f32 / (1 << 23) as f32 - 1.0;

            let k = since(0.0, 4.0);
            let kick = (TAU * (48.0 * k + 5.5 * (1.0 - (-k / 0.028).exp()))).sin();
            let kick = 0.75 * kick * (-k / 0.12).exp();
            let open = 0.16 * noise * (-since(2.0, 4.0) / 0.05).exp();
            let closed = 0.06 * noise * (-since(0.0, 1.0) / 0.012).exp();
            let clap = 0.2 * noise * (-since(4.0, 8.0) / 0.06).exp();
            let s = since(3.0, 16.0)
                .min(since(6.0, 16.0))
                .min(since(11.0, 16.0));
            let stab: f32 = [220.0, 261.6, 329.6, 392.0]
                .iter()
                .map(|hz| 1.0 - 2.0 * (hz * s).fract())
                .sum();
            let stab = 0.07 * stab * (-s / 0.11).exp();
            for v in frame {
                *v = kick + open + closed + clap + stab;
            }
        }
        self.sample = start + buffer.samples() as u64;
    }
}
