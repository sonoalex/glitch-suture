//! The logo: steps on a grid, falling to pieces.

use nih_plug_vizia::vizia::prelude::*;
use nih_plug_vizia::vizia::vg;

use super::theme;

pub struct Logo;

impl Logo {
    pub fn new(cx: &mut Context) -> Handle<'_, Self> {
        Self.build(cx, |_| {})
    }
}

impl View for Logo {
    fn element(&self) -> Option<&'static str> {
        Some("glitch-logo")
    }

    fn draw(&self, cx: &mut DrawContext, canvas: &mut Canvas) {
        let b = cx.bounds();
        if b.w == 0.0 || b.h == 0.0 {
            return;
        }
        // Drawn on a 32x32 grid.
        let u = b.w.min(b.h) / 32.0;
        let p = |x: f32, y: f32| (b.x + x * u, b.y + y * u);

        let mut disc = vg::Path::new();
        let (x, y) = p(16.0, 16.0);
        disc.circle(x, y, 15.0 * u);
        canvas.fill_path(&disc, &vg::Paint::color(theme::vg(theme::RAISED)));

        // Steps of a grid; the last ones break up.
        for (x, y, w, color) in [
            (7.0, 9.5, 8.0, theme::AMBER),
            (17.0, 14.5, 3.4, theme::CORAL),
            (21.6, 14.5, 3.4, theme::CORAL),
            (11.0, 19.5, 5.0, theme::LANES[6]),
            (18.0, 19.5, 2.0, theme::LANES[6]),
        ] {
            let mut step = vg::Path::new();
            let (x, y) = p(x, y);
            step.rounded_rect(x, y, w * u, 3.4 * u, u);
            canvas.fill_path(&step, &vg::Paint::color(theme::vg(color)));
        }
    }
}
