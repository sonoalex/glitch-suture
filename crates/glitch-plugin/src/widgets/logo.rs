//! The logo: a block cut in three, the middle slipped out of place.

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

        for (x, y, w, h, color) in [
            (3.0, 3.0, 22.0, 8.0, theme::CONCRETE),
            (9.0, 12.5, 22.0, 7.0, theme::LIVE),
            (3.0, 21.0, 22.0, 8.0, theme::CONCRETE),
        ] {
            let mut slice = vg::Path::new();
            let (x, y) = p(x, y);
            slice.rect(x, y, w * u, h * u);
            canvas.fill_path(&slice, &vg::Paint::color(theme::vg(color)));
        }
    }
}
