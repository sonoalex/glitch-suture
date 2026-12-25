//! Engine cost for one second of audio in 128-sample blocks. `cargo bench -p glitch-core`
//! The time in microseconds / 10 000 is the share of one core in percent.

use criterion::{black_box, criterion_group, criterion_main, Criterion};
use glitch_core::{factory, Block, Engine, Grid, Pattern, Scope, Settings, Transport, LANES};

const BLOCK: usize = 128;
const SR: usize = 48_000;

fn engine(c: &mut Criterion) {
    let scope = Scope::default();
    let mut all = Pattern::default();
    for lane in 0..LANES as u8 {
        all.put(Block {
            lane,
            start: 0,
            len: 16,
            amount: 100,
        });
    }
    let base = Settings::default();
    let keep = Settings {
        keep_hz: Some(120.0),
        ..base
    };
    let cases = [
        ("empty grid", Pattern::default(), base, None),
        ("factory pattern + keep lows", factory(0), keep, None),
        (
            "nine effects at once + editor open",
            all,
            keep,
            Some(&scope),
        ),
    ];
    for (name, pattern, set, scope) in cases {
        let grid = Grid::new(&pattern);
        let x: Vec<f32> = (0..SR).map(|i| (i as f32 * 0.03).sin() * 0.5).collect();
        let mut e = Engine::new(SR as f32);
        let (mut l, mut r) = ([0.0; BLOCK], [0.0; BLOCK]);
        let mut beat = 0.0;
        c.bench_function(&format!("{name}, 1 s"), |b| {
            b.iter(|| {
                for k in 0..SR / BLOCK {
                    l.copy_from_slice(&x[k * BLOCK..(k + 1) * BLOCK]);
                    r.copy_from_slice(&x[k * BLOCK..(k + 1) * BLOCK]);
                    let t = Transport {
                        playing: true,
                        bpm: 128.0,
                        beat: Some(beat),
                    };
                    beat += BLOCK as f64 / SR as f64 * 128.0 / 60.0;
                    e.process(&mut l, &mut r, &set, t, &grid, scope);
                    black_box(&l);
                }
            })
        });
    }
}

criterion_group! {
    name = benches;
    config = Criterion::default()
        .warm_up_time(std::time::Duration::from_millis(500))
        .measurement_time(std::time::Duration::from_secs(1));
    targets = engine
}
criterion_main!(benches);
