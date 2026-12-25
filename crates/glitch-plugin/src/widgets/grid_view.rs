//! The grid: a lane per effect, a column per sixteenth, and the waveform on top.
//!
//! Drag over empty steps to draw a block, click one to remove it, drag it to move it or its end
//! to resize it. Scroll over a block, or drag with Alt, for how much of the effect is heard.

use glitch_core::{Block, Pattern, Range, Scope, BINS, LANES};
use nih_plug_vizia::vizia::prelude::*;
use nih_plug_vizia::vizia::vg;
use std::sync::Arc;

use super::theme;
use crate::editor::{touch, UiEvent};
use crate::GlitchParams;

/// Logical pixels.
pub const WAVE_HEIGHT: f32 = 76.0;
pub const LANE_HEIGHT: f32 = 34.0;
const EDGE: f32 = 7.0;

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

    fn wave(&self, b: BoundingBox, s: f32, range: impl Fn(usize) -> Range) -> vg::Path {
        let steps = ((b.w / s) as usize).clamp(2, BINS);
        let points: Vec<Range> = (0..steps)
            .map(|i| {
                let bins = i * BINS / steps..(i + 1) * BINS / steps;
                bins.map(&range).fold(Range::default(), |a, b| Range {
                    lo: a.lo.min(b.lo),
                    hi: a.hi.max(b.hi),
                })
            })
            .collect();
        let h = (WAVE_HEIGHT - 16.0) * s;
        let at = |i: usize, v: f32| {
            (
                b.x + i as f32 / (steps - 1) as f32 * b.w,
                b.y + 8.0 * s + (1.0 - v.clamp(-1.0, 1.0)) * h / 2.0,
            )
        };
        let mut path = vg::Path::new();
        let (x, y) = at(0, 0.0);
        path.move_to(x, y);
        for (i, p) in points.iter().enumerate() {
            let (x, y) = at(i, p.hi);
            path.line_to(x, y);
        }
        for (i, p) in points.iter().enumerate().rev() {
            let (x, y) = at(i, p.lo);
            path.line_to(x, y);
        }
        path.close();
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
        fill(canvas, &beats, theme::vga(theme::TEXT, 7));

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
        for (path, alpha) in [(&thin, 12), (&bars, 34)] {
            let mut line = vg::Paint::color(theme::vga(theme::TEXT, alpha));
            line.set_line_width(s);
            canvas.stroke_path(path, &line);
        }

        // Your sound before (dim) and after.
        let playing_this = self.scope.pattern() == self.params.pattern_index();
        if playing_this {
            let input = self.wave(b, s, |i| self.scope.peaks(i).input);
            fill(canvas, &input, theme::vga(theme::SOUND, 55));
            let output = self.wave(b, s, |i| self.scope.peaks(i).output);
            fill(canvas, &output, theme::vga(theme::SOUND, 190));
        }
        let phase = self.scope.phase().filter(|_| playing_this);

        let switches = self.params.lane_switches();
        if let (Some((lane, step)), None) = (self.hover, &self.drag) {
            if pattern.at(lane, step).is_none() {
                let mut path = vg::Path::new();
                let (x, y) = (b.x + step as f32 * cell, top + lane as f32 * row);
                path.rounded_rect(x + s, y + 3.0 * s, cell - 2.0 * s, row - 6.0 * s, 5.0 * s);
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
            let on = switches[lane].value();
            let (x, y) = (
                b.x + start as f32 * cell + 1.5 * s,
                top + lane as f32 * row + 3.0 * s,
            );
            let (w, h) = ((end - start) as f32 * cell - 3.0 * s, row - 6.0 * s);
            let r = (5.0 * s).min(w / 2.0);
            let now = phase.map(|p| p * steps as f32);
            let live = on && now.is_some_and(|p| (start as f32..end as f32).contains(&p));
            let mut path = vg::Path::new();
            path.rounded_rect(x, y, w, h, r);
            fill(canvas, &path, theme::vga(color, if on { 60 } else { 26 }));
            // Filled up to the amount.
            let part = h * block.amount as f32 / 100.0;
            let mut path = vg::Path::new();
            path.rounded_rect(x, y + h - part, w, part, r.min(part / 2.0));
            let alpha = match (on, live) {
                (false, _) => 40,
                (true, false) => 205,
                (true, true) => 255,
            };
            fill(canvas, &path, theme::vga(color, alpha));
            if live {
                let mut edge = vg::Paint::color(theme::vg(theme::TEXT));
                edge.set_line_width(1.6 * s);
                let mut path = vg::Path::new();
                path.rounded_rect(x, y, w, h, r);
                canvas.stroke_path(&path, &edge);
            }
        }

        if let Some(phase) = phase {
            let x = b.x + phase * b.w;
            let mut head = vg::Path::new();
            head.move_to(x, b.y);
            head.line_to(x, bottom);
            let mut paint = vg::Paint::color(theme::vga(theme::TEXT, 150));
            paint.set_line_width(1.4 * s);
            canvas.stroke_path(&head, &paint);
        }
    }
}
