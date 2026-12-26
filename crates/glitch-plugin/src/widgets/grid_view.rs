//! The grid: a lane per effect, a column per sixteenth, and the waveform on top.
//!
//! Drag over empty steps to draw a block, click one to remove it, drag it to move it or its end
//! to resize it. Scroll over a block, or drag with Alt, for how much of the effect is heard.

use glitch_core::{Block, Pattern, Range, Scope, BINS, LANES};
use nih_plug_vizia::vizia::prelude::*;
use nih_plug_vizia::vizia::vg;
use std::sync::Arc;

use super::theme;
use crate::editor::{filling, touch, UiEvent};
use crate::GlitchParams;

/// Logical pixels.
pub const WAVE_HEIGHT: f32 = 76.0;
pub const LANE_HEIGHT: f32 = 34.0;
const EDGE: f32 = 7.0;
/// Width of a bar of the waveform and the gap after it.
const BAR: f32 = 3.0;

#[derive(Clone, Copy, PartialEq)]
enum Action {
    Draw,
    Move,
    Resize,
    Amount,
}

struct Drag {
    action: Action,
    /// The pattern without the block being dragged, and as it was.
    rest: Pattern,
    before: Pattern,
    block: Block,
    /// Step under the mouse, and its height, when the drag started.
    step: usize,
    y: f32,
    moved: bool,
}

pub struct GridView {
    params: Arc<GlitchParams>,
    scope: Arc<Scope>,
    hover: Option<(usize, usize)>,
    drag: Option<Drag>,
    /// The pattern of the current drag: a pattern change must not move the edit elsewhere.
    editing: usize,
}

impl GridView {
    pub fn new(cx: &mut Context, params: Arc<GlitchParams>, scope: Arc<Scope>) -> Handle<'_, Self> {
        Self {
            params,
            scope,
            hover: None,
            drag: None,
            editing: 0,
        }
        .build(cx, |_| {})
    }

    fn pattern(&self) -> Pattern {
        self.params.patterns.get(self.params.pattern_index())
    }

    /// Lane and step under the mouse.
    fn cell(&self, b: BoundingBox, s: f32, steps: u8, x: f32, y: f32) -> Option<(usize, usize)> {
        let lane = (y - b.y - WAVE_HEIGHT * s) / (LANE_HEIGHT * s);
        let step = (x - b.x) / b.w * steps as f32;
        ((0.0..LANES as f32).contains(&lane) && (0.0..steps as f32).contains(&step))
            .then_some((lane as usize, step as usize))
    }

    /// Whether `x` is on the right end of a block.
    fn on_end(b: BoundingBox, s: f32, steps: u8, block: &Block, x: f32) -> bool {
        let cell = b.w / steps as f32;
        let end = b.x + block.end() as f32 * cell;
        (end - x).abs() < (EDGE * s).min(cell / 3.0)
    }

    fn press(&mut self, cx: &mut EventContext, x: f32, y: f32) {
        let (b, s) = (cx.bounds(), cx.scale_factor());
        let before = self.pattern();
        let Some((lane, step)) = self.cell(b, s, before.steps, x, y) else {
            return;
        };
        cx.emit(UiEvent::Lane(lane));
        self.editing = self.params.pattern_index();
        let mut rest = before.clone();
        let (action, block) = match before.at(lane, step) {
            Some(i) => {
                let block = rest.blocks.remove(i);
                let action = if cx.modifiers().contains(Modifiers::ALT) {
                    Action::Amount
                } else if Self::on_end(b, s, before.steps, &block, x) {
                    Action::Resize
                } else {
                    Action::Move
                };
                (action, block)
            }
            None => (
                Action::Draw,
                Block {
                    lane: lane as u8,
                    start: step as u8,
                    len: 1,
                    amount: 100,
                },
            ),
        };
        self.drag = Some(Drag {
            action,
            rest,
            before,
            block,
            step,
            y,
            moved: action == Action::Draw,
        });
        if action == Action::Draw {
            self.apply(block);
        }
        cx.capture();
        cx.needs_redraw();
    }

    /// Shows the dragged block as it would land.
    fn apply(&self, block: Block) {
        if let Some(drag) = &self.drag {
            let mut p = drag.rest.clone();
            p.put(block);
            self.params.patterns.set_pattern(self.editing, p);
        }
    }

    fn drag_to(&mut self, cx: &mut EventContext, x: f32, y: f32) {
        let (b, s) = (cx.bounds(), cx.scale_factor());
        let Some(drag) = &mut self.drag else {
            return;
        };
        let steps = drag.rest.steps as i32;
        let step = (((x - b.x) / b.w * steps as f32).floor() as i32).clamp(0, steps - 1);
        let from = drag.step as i32;
        let mut block = drag.block;
        match drag.action {
            Action::Draw => {
                block.start = step.min(from) as u8;
                block.len = (step.max(from) + 1 - block.start as i32) as u8;
            }
            Action::Move => {
                let last = (steps - block.len as i32).max(0);
                block.start = (block.start as i32 + step - from).clamp(0, last) as u8;
            }
            Action::Resize => {
                block.len = (step + 1 - block.start as i32).max(1) as u8;
            }
            Action::Amount => {
                let up = (drag.y - y) / (LANE_HEIGHT * s) * 100.0;
                block.amount = (block.amount as f32 + up).clamp(5.0, 100.0) as u8;
            }
        }
        if block != drag.block {
            drag.moved = true;
        }
        if drag.moved {
            self.apply(block);
            cx.needs_redraw();
        }
    }

    fn release(&mut self, cx: &mut EventContext) {
        let Some(drag) = self.drag.take() else {
            return;
        };
        cx.release();
        if !drag.moved {
            // A click on a block takes it away.
            if drag.action != Action::Amount {
                self.params.patterns.set_pattern(self.editing, drag.rest);
            }
        }
        self.commit(cx, self.editing, drag.before);
        cx.needs_redraw();
    }

    fn commit(&self, cx: &mut EventContext, i: usize, before: Pattern) {
        if self.params.patterns.get(i) != before {
            cx.emit(UiEvent::Edited(i, before));
            touch(cx, &self.params);
        }
    }

    fn scroll(&mut self, cx: &mut EventContext, dy: f32) {
        let mouse = (cx.mouse().cursorx, cx.mouse().cursory);
        let mut p = self.pattern();
        let cell = self.cell(cx.bounds(), cx.scale_factor(), p.steps, mouse.0, mouse.1);
        let Some(i) = cell.and_then(|(lane, step)| p.at(lane, step)) else {
            return;
        };
        let before = p.clone();
        let a = &mut p.blocks[i].amount;
        *a = (*a as f32 + dy.signum() * 5.0).clamp(5.0, 100.0) as u8;
        let edit = self.params.pattern_index();
        self.params.patterns.set_pattern(edit, p);
        self.commit(cx, edit, before);
        cx.needs_redraw();
    }

    /// The waveform as hard bars. `part` picks the bars that go into the path.
    fn wave(
        b: BoundingBox,
        s: f32,
        range: impl Fn(usize) -> Range,
        part: impl Fn(f32) -> bool,
    ) -> vg::Path {
        let bars = ((b.w / s / BAR) as usize).clamp(2, BINS);
        let pitch = b.w / bars as f32;
        let half = (WAVE_HEIGHT - 12.0) * s / 2.0;
        let middle = b.y + WAVE_HEIGHT * s / 2.0;
        let mut path = vg::Path::new();
        for i in (0..bars).filter(|i| part((*i as f32 + 0.5) / bars as f32)) {
            let bins = i * BINS / bars..(i + 1) * BINS / bars;
            let r = bins.map(&range).fold(Range::default(), |a, b| Range {
                lo: a.lo.min(b.lo),
                hi: a.hi.max(b.hi),
            });
            let top = middle - r.hi.clamp(0.0, 1.0) * half - s / 2.0;
            let bottom = middle - r.lo.clamp(-1.0, 0.0) * half + s / 2.0;
            path.rect(b.x + i as f32 * pitch, top, pitch * 0.67, bottom - top);
        }
        path
    }
}

impl View for GridView {
    fn element(&self) -> Option<&'static str> {
        Some("glitch-grid")
    }

    fn event(&mut self, cx: &mut EventContext, event: &mut Event) {
        event.map(|e, meta| match e {
            WindowEvent::MouseDown(MouseButton::Left)
            | WindowEvent::MouseDoubleClick(MouseButton::Left)
            | WindowEvent::MouseTripleClick(MouseButton::Left) => {
                self.press(cx, cx.mouse().cursorx, cx.mouse().cursory);
                meta.consume();
            }
            WindowEvent::MouseMove(x, y) => {
                if self.drag.is_some() {
                    self.drag_to(cx, *x, *y);
                    return;
                }
                let (b, s, p) = (cx.bounds(), cx.scale_factor(), self.pattern());
                let hover = self.cell(b, s, p.steps, *x, *y);
                let block = hover.and_then(|(lane, step)| p.at(lane, step));
                let end = block.is_some_and(|i| Self::on_end(b, s, p.steps, &p.blocks[i], *x));
                cx.emit(WindowEvent::SetCursor(match (hover, block) {
                    (Some(_), Some(_)) if end => CursorIcon::EwResize,
                    (Some(_), _) => CursorIcon::Hand,
                    _ => CursorIcon::Default,
                }));
                if hover != self.hover {
                    self.hover = hover;
                    cx.needs_redraw();
                }
            }
            WindowEvent::MouseLeave => {
                if self.hover.take().is_some() {
                    cx.emit(WindowEvent::SetCursor(CursorIcon::Default));
                    cx.needs_redraw();
                }
            }
            WindowEvent::MouseScroll(_, dy) if *dy != 0.0 => {
                self.scroll(cx, *dy);
                meta.consume();
            }
            WindowEvent::MouseUp(MouseButton::Left) => self.release(cx),
            _ => {}
        });
    }

    fn draw(&self, cx: &mut DrawContext, canvas: &mut Canvas) {
        let b = cx.bounds();
        if b.w == 0.0 || b.h == 0.0 {
            return;
        }
        let s = cx.scale_factor();
        let pattern = self.pattern();
        let steps = pattern.steps as usize;
        let cell = b.w / steps as f32;
        let top = b.y + WAVE_HEIGHT * s;
        let row = LANE_HEIGHT * s;
        let bottom = top + row * LANES as f32;
        let fill = |canvas: &mut Canvas, path: &vg::Path, color| {
            canvas.fill_path(path, &vg::Paint::color(color));
        };

        // Where the kick lands in four to the floor.
        let mut beats = vg::Path::new();
        for i in (0..steps).step_by(4) {
            beats.rect(b.x + i as f32 * cell, top, cell, bottom - top);
        }
        fill(canvas, &beats, theme::vga(theme::CONCRETE, 13));

        let (mut thin, mut bars) = (vg::Path::new(), vg::Path::new());
        for i in 1..steps {
            let x = b.x + i as f32 * cell;
            let path = if i % 4 == 0 { &mut bars } else { &mut thin };
            path.move_to(x, if i % 16 == 0 { b.y } else { top });
            path.line_to(x, bottom);
        }
        for i in 0..LANES {
            thin.move_to(b.x, top + i as f32 * row);
            thin.line_to(b.x + b.w, top + i as f32 * row);
        }
        for (path, alpha) in [(&thin, 20), (&bars, 70)] {
            let mut line = vg::Paint::color(theme::vga(theme::CONCRETE, alpha));
            line.set_line_width(s);
            canvas.stroke_path(path, &line);
        }

        // Your sound before (dim) and after: brighter where an effect is drawn.
        let switches = self.params.lane_switches();
        let mut touched = [false; 64];
        for block in &pattern.blocks {
            if switches[block.lane as usize].value() {
                let end = block.end().min(steps);
                touched[(block.start as usize).min(end)..end].fill(true);
            }
        }
        let filling = filling(&self.params, &self.scope);
        let playing_this = self.scope.pattern() == self.params.pattern_index();
        if playing_this {
            let touched =
                |at: f32| filling || touched[((at * steps as f32) as usize).min(steps - 1)];
            let input = Self::wave(b, s, |i| self.scope.peaks(i).input, |_| true);
            fill(canvas, &input, theme::vga(theme::STEEL, 70));
            let output = |i: usize| self.scope.peaks(i).output;
            let dry = Self::wave(b, s, output, |at| !touched(at));
            fill(canvas, &dry, theme::vga(theme::STEEL, 230));
            let wet = Self::wave(b, s, output, touched);
            fill(canvas, &wet, theme::vg(theme::CONCRETE));
        }
        let phase = self.scope.phase().filter(|_| playing_this);

        if let (Some((lane, step)), None) = (self.hover, &self.drag) {
            if pattern.at(lane, step).is_none() {
                let mut path = vg::Path::new();
                let (x, y) = (b.x + step as f32 * cell, top + lane as f32 * row);
                path.rect(x + s, y + 2.0 * s, cell - 2.0 * s, row - 4.0 * s);
                fill(canvas, &path, theme::vga(theme::LANES[lane], 40));
            }
        }
        for block in &pattern.blocks {
            let (start, end) = (block.start as usize, block.end().min(steps));
            if start >= steps {
                continue;
            }
            let lane = block.lane as usize;
            let color = theme::LANES[lane];
            // The fill plays instead: the blocks step back.
            let on = switches[lane].value() && !filling;
            let (x, y) = (
                b.x + start as f32 * cell + s,
                top + lane as f32 * row + 2.0 * s,
            );
            let (w, h) = ((end - start) as f32 * cell - 2.0 * s, row - 4.0 * s);
            let now = phase.map(|p| p * steps as f32);
            let live = on && now.is_some_and(|p| (start as f32..end as f32).contains(&p));
            // Filled up to the amount. What is sounding turns rust.
            let body = if live { theme::LIVE } else { color };
            let part = h * block.amount as f32 / 100.0;
            let (empty, full, edge) = match (on, live) {
                (false, _) => (0, 20, 70),
                (true, false) => (22, 90, 255),
                (true, true) => (70, 255, 255),
            };
            for (y, h, alpha) in [(y, h, empty), (y + h - part, part, full)] {
                let mut path = vg::Path::new();
                path.rect(x, y, w, h);
                fill(canvas, &path, theme::vga(body, alpha));
            }
            // The edge keeps the colour of the lane, drawn inside the block.
            let line = 2.0 * s;
            let mut path = vg::Path::new();
            path.rect(x + line / 2.0, y + line / 2.0, w - line, h - line);
            let mut paint = vg::Paint::color(theme::vga(color, edge));
            paint.set_line_width(line);
            canvas.stroke_path(&path, &paint);
        }

        if let Some(phase) = phase {
            let x = b.x + phase * b.w;
            let mut head = vg::Path::new();
            head.move_to(x, b.y);
            head.line_to(x, bottom);
            let mut paint = vg::Paint::color(theme::vg(theme::LIVE));
            paint.set_line_width(2.0 * s);
            canvas.stroke_path(&head, &paint);
        }
    }
}
