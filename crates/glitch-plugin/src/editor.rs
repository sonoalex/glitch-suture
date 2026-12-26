//! Glitch Suture editor (vizia): one page. The grid in the middle, the patterns above it, and
//! the controls of the chosen lane below.

use glitch_core::{mutate, random, Pattern, Scope, LANES, LANE_NAMES, LENGTHS, PATTERNS, STYLES};
use nih_plug::prelude::*;
use nih_plug_vizia::vizia::prelude::*;
use nih_plug_vizia::widgets::{RawParamEvent, ResizeHandle};
use nih_plug_vizia::{assets, create_vizia_editor, ViziaState, ViziaTheming};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::params::letter;
use crate::widgets::grid_view::{LANE_HEIGHT, WAVE_HEIGHT};
use crate::widgets::{theme, GridView, Hold, Knob, Logo};
use crate::GlitchParams;

const FONTS: [&[u8]; 3] = [
    include_bytes!("../assets/fonts/BarlowCondensed-Medium.ttf"),
    include_bytes!("../assets/fonts/BarlowCondensed-SemiBold.ttf"),
    include_bytes!("../assets/fonts/BarlowCondensed-Black.ttf"),
];

/// vizia only finds fonts of normal width, so a condensed one has to say it is normal: the
/// width class is the fourth 16-bit field of the font's `OS/2` table.
fn as_normal_width(font: &[u8]) -> Vec<u8> {
    let mut font = font.to_vec();
    let tables = u16::from_be_bytes([font[4], font[5]]) as usize;
    let record = (0..tables)
        .map(|i| 12 + 16 * i)
        .find(|&r| &font[r..r + 4] == b"OS/2");
    if let Some(r) = record {
        let at = u32::from_be_bytes([font[r + 8], font[r + 9], font[r + 10], font[r + 11]]);
        let at = at as usize + 6;
        font[at..at + 2].copy_from_slice(&5u16.to_be_bytes());
    }
    font
}

/// Undo steps kept while the window is open.
const UNDO_STEPS: usize = 100;

const HINT: &str =
    "Drag to draw a block, click to remove it, drag it to move it or its end to resize it. \
                    Scroll over it for how much you hear.";

/// What each lane does, in a few words.
const ABOUT: [&str; LANES] = [
    "Plays earlier steps",
    "Plays backwards",
    "Repeats the first slice",
    "Holds the first moment",
    "Stops the tape",
    "Chops into pulses",
    "Sweeps a filter",
    "Drive, bits, rate",
    "Throws an echo",
];

pub fn default_state() -> Arc<ViziaState> {
    ViziaState::new(|| (1100, 680))
}

/// Limits how often the playhead repaints the window. Every repaint draws all of it, so this is
/// most of what an open window costs. Edits and knobs still repaint at once.
#[derive(Default)]
struct Pace(Mutex<(Option<Instant>, u32)>);

impl Pace {
    /// Just under two ticks of the window's 15 ms timer: about 33 frames a second.
    const EVERY: Duration = Duration::from_millis(26);

    /// The scope's frame, held back until it is time for a new one.
    fn frame(&self, scope: &Scope) -> u32 {
        let mut last = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let new = scope.frame();
        if new != last.1 && last.0.is_none_or(|t| t.elapsed() >= Self::EVERY) {
            *last = (Some(Instant::now()), new);
        }
        last.1
    }
}

#[derive(Lens)]
struct UiData {
    pace: Pace,
    params: Arc<GlitchParams>,
    scope: Arc<Scope>,
    undo: Vec<Before>,
    /// A whole pattern, as Copy took it.
    copied: Option<(Pattern, Vec<f32>)>,
    /// The pattern whose knob is being turned: its controls stay on show until it is let go,
    /// even if the host changes the pattern meanwhile.
    turning: Option<usize>,
    /// The lane whose controls are shown.
    lane: usize,
    /// Index in [`STYLES`].
    style: usize,
}

/// What an edit changed, to take it back.
struct Before {
    pattern: usize,
    blocks: Pattern,
    /// The controls (normalized), when they changed too.
    controls: Option<Vec<f32>>,
}

pub enum UiEvent {
    /// A pattern was edited; this is what it was before.
    Edited(usize, Pattern),
    Undo,
    Copy,
    Paste,
    /// A knob was grabbed or let go.
    Turning(bool),
    Lane(usize),
    Style(usize),
    Random,
    Mutate,
    Clear,
    Length(u8),
}

/// Sets a parameter in one gesture, so hosts record it.
pub fn set_param(cx: &mut EventContext, param: ParamPtr, normalized: f32) {
    cx.emit(RawParamEvent::BeginSetParameter(param));
    cx.emit(RawParamEvent::SetParameterNormalized(param, normalized));
    cx.emit(RawParamEvent::EndSetParameter(param));
}

/// Patterns are not parameters, so the host does not see an edit. Setting a parameter to the
/// value it has marks the project as changed.
pub fn touch(cx: &mut EventContext, params: &GlitchParams) {
    let p = &params.pattern;
    set_param(cx, p.as_ptr(), p.unmodulated_normalized_value());
}

impl UiData {
    fn push_undo(&mut self, pattern: usize, blocks: Pattern, controls: Option<Vec<f32>>) {
        if self.undo.len() == UNDO_STEPS {
            self.undo.remove(0);
        }
        self.undo.push(Before {
            pattern,
            blocks,
            controls,
        });
    }

    /// The pattern whose controls are on show.
    fn dock_pattern(&self) -> usize {
        self.turning.unwrap_or_else(|| self.params.pattern_index())
    }

    fn set_controls(&self, cx: &mut EventContext, pattern: usize, values: &[f32]) {
        let fx = &self.params.fx[pattern];
        for ((param, new), old) in fx.all().into_iter().zip(values).zip(fx.values()) {
            if *new != old {
                set_param(cx, param, *new);
            }
        }
    }

    /// Changes the pattern on show, with a way back.
    fn change(&mut self, cx: &mut EventContext, edit: impl FnOnce(&Pattern) -> Pattern) {
        let i = self.params.pattern_index();
        let before = self.params.patterns.get(i);
        let after = edit(&before);
        if after != before {
            if after.steps != before.steps {
                self.scope.request_clear();
            }
            self.params.patterns.set_pattern(i, after);
            self.push_undo(i, before, None);
            touch(cx, &self.params);
        }
    }
}

fn seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(1, |d| d.as_nanos() as u64)
}

impl Model for UiData {
    fn event(&mut self, cx: &mut EventContext, event: &mut Event) {
        event.map(|e, _| match e {
            UiEvent::Edited(i, before) => self.push_undo(*i, before.clone(), None),
            UiEvent::Undo => {
                if let Some(before) = self.undo.pop() {
                    let i = before.pattern;
                    self.params.patterns.set_pattern(i, before.blocks);
                    if let Some(values) = before.controls {
                        self.set_controls(cx, i, &values);
                    }
                    self.scope.request_clear();
                    let p = self.params.clone();
                    set_param(
                        cx,
                        p.pattern.as_ptr(),
                        p.pattern.preview_normalized(i as i32 + 1),
                    );
                }
            }
            UiEvent::Copy => {
                let i = self.params.pattern_index();
                self.copied = Some((self.params.patterns.get(i), self.params.fx[i].values()));
            }
            UiEvent::Paste => {
                let Some((blocks, values)) = self.copied.clone() else {
                    return;
                };
                let i = self.params.pattern_index();
                let before = (self.params.patterns.get(i), self.params.fx[i].values());
                if before == (blocks.clone(), values.clone()) {
                    return;
                }
                self.scope.request_clear();
                self.params.patterns.set_pattern(i, blocks);
                self.set_controls(cx, i, &values);
                self.push_undo(i, before.0, Some(before.1));
                touch(cx, &self.params);
            }
            UiEvent::Turning(on) => {
                self.turning = on.then(|| self.params.pattern_index());
            }
            UiEvent::Lane(i) => self.lane = *i,
            UiEvent::Style(i) => self.style = *i,
            UiEvent::Random => {
                let style = STYLES[self.style].0;
                self.change(cx, |p| random(style, p.steps, seed()));
            }
            UiEvent::Mutate => self.change(cx, |p| mutate(p, seed())),
            UiEvent::Clear => self.change(cx, |p| Pattern {
                steps: p.steps,
                blocks: Vec::new(),
            }),
            UiEvent::Length(steps) => self.change(cx, |p| Pattern {
                steps: *steps,
                blocks: p.blocks.clone(),
            }),
        });
    }
}

pub fn create(params: Arc<GlitchParams>, scope: Arc<Scope>) -> Option<Box<dyn Editor>> {
    let state = params.editor_state.clone();
    create_vizia_editor(state, ViziaTheming::Custom, move |cx, _| {
        assets::register_noto_sans_light(cx);
        assets::register_noto_sans_thin(cx);
        for font in FONTS {
            cx.add_font_mem(as_normal_width(font));
        }
        if let Err(err) = cx.add_stylesheet(include_style!("src/editor.css")) {
            nih_error!("Failed to load stylesheet: {err:?}");
        }
        UiData {
            pace: Pace::default(),
            params: params.clone(),
            scope: scope.clone(),
            undo: Vec::new(),
            copied: None,
            turning: None,
            lane: glitch_core::Lane::Stutter as usize,
            style: 0,
        }
        .build(cx);

        let (params, scope) = (params.clone(), scope.clone());
        #[cfg(feature = "demo")]
        let demo_params = params.clone();
        VStack::new(cx, move |cx| {
            header(cx, &params);
            caption(cx);
            HStack::new(cx, |cx| {
                lane_names(cx, &params);
                GridView::new(cx, params.clone(), scope.clone())
                    .width(Stretch(1.0))
                    .bind(UiData::root.map(|d| d.pace.frame(&d.scope)), |mut h, _| {
                        h.needs_redraw()
                    })
                    .bind(UiData::params.map(|p| look(p)), |mut h, _| h.needs_redraw());
            })
            .class("display")
            .child_left(Pixels(12.0))
            .child_right(Pixels(24.0))
            .child_top(Pixels(4.0))
            .height(Pixels(WAVE_HEIGHT + LANE_HEIGHT * LANES as f32 + 12.0));
            HStack::new(cx, |cx| {
                lane_section(cx, &params);
                divider(cx);
                keep_section(cx, &params);
                divider(cx);
                HStack::new(cx, |cx| {
                    knob(cx, "Mix", theme::CONCRETE, |p| &p.mix);
                    knob(cx, "Output", theme::CONCRETE, |p| &p.output);
                })
                .class("centered")
                .width(Pixels(208.0));
            })
            .class("dock")
            .height(Stretch(1.0));
            footer(cx, &params);
        })
        .class("root");

        ResizeHandle::new(cx);
        #[cfg(feature = "demo")]
        crate::widgets::snapshot::Snapshot::install(
            cx,
            &demo_params,
            UiData::scope.map(|s| s.frame()),
        );
    })
}

/// Everything that changes how the grid is drawn.
fn look(p: &GlitchParams) -> (i32, u32, u32, bool) {
    let on = p
        .lane_switches()
        .iter()
        .enumerate()
        .fold(0, |m, (i, s)| m | (s.value() as u32) << i);
    (p.pattern.value(), p.patterns.version(), on, p.fill.value())
}

/// A button that sets a parameter to one value and lights up while it has it.
fn pick(cx: &mut Context, class: &str, text: &str, param: ParamPtr, value: f32) {
    let is_on = move |_: &Arc<GlitchParams>| {
        // SAFETY: the pointer belongs to the parameters the editor keeps alive.
        (unsafe { param.unmodulated_normalized_value() } - value).abs() < 1e-3
    };
    Label::new(cx, text)
        .class(class)
        .toggle_class("on", UiData::params.map(is_on))
        .on_press(move |cx| set_param(cx, param, value));
}

fn segments<T: Enum + PartialEq + Copy + 'static>(cx: &mut Context, param: &EnumParam<T>) {
    let ptr = param.as_ptr();
    let last = (T::variants().len() - 1) as f32;
    HStack::new(cx, |cx| {
        for (i, name) in T::variants().iter().enumerate() {
            pick(cx, "pick", &name.to_uppercase(), ptr, i as f32 / last);
        }
    })
    .class("segments");
}

fn toggle(cx: &mut Context, text: &str, param: &BoolParam) {
    let ptr = param.as_ptr();
    // SAFETY: as in `pick`.
    let is_on = move || unsafe { ptr.unmodulated_normalized_value() } > 0.5;
    Label::new(cx, &text.to_uppercase())
        .class("chip")
        .toggle_class("on", UiData::params.map(move |_| is_on()))
        .on_press(move |cx| set_param(cx, ptr, if is_on() { 0.0 } else { 1.0 }));
}

/// A knob with its value inside the ring.
fn dial<P: Param + 'static>(
    cx: &mut Context,
    size: f32,
    class: &str,
    color: theme::Rgb,
    get: impl Fn(&Arc<GlitchParams>) -> &P + Copy + 'static,
) {
    ZStack::new(cx, |cx| {
        Knob::new(cx, UiData::params, get, theme::vg(color)).size(Pixels(size));
        Label::new(cx, UiData::params.map(move |p| get(p).to_string()))
            .class(class)
            .hoverable(false)
            .position_type(PositionType::SelfDirected)
            .space(Stretch(1.0));
    })
    .size(Pixels(size));
}

fn knob<P: Param + 'static>(
    cx: &mut Context,
    name: &str,
    color: theme::Rgb,
    get: impl Fn(&Arc<GlitchParams>) -> &P + Copy + 'static,
) {
    VStack::new(cx, |cx| {
        dial(cx, 70.0, "value", color, get);
        Label::new(cx, &name.to_uppercase()).class("meta");
    })
    .class("centered")
    .width(Pixels(84.0))
    // The label tucks into the gap of the ring.
    .row_between(Pixels(-4.0));
}

fn divider(cx: &mut Context) {
    Element::new(cx).class("divider");
}

/// The name, cut across and slipped sideways.
fn wordmark(cx: &mut Context) {
    const CUT: f32 = 21.0;
    ZStack::new(cx, |cx| {
        for (top, height, shift) in [(0.0, CUT, 0.0), (CUT, 40.0 - CUT, 3.0)] {
            HStack::new(cx, |cx| {
                Label::new(cx, "GLITCH SUTURE")
                    .class("brand")
                    .position_type(PositionType::SelfDirected)
                    .left(Pixels(shift))
                    .top(Pixels(-top))
                    .height(Pixels(40.0));
            })
            .class("cut")
            .position_type(PositionType::SelfDirected)
            .left(Pixels(0.0))
            .top(Pixels(top))
            .size(Pixels(height))
            .width(Pixels(190.0));
        }
    })
    .width(Pixels(190.0))
    .height(Pixels(40.0));
}

fn header(cx: &mut Context, params: &GlitchParams) {
    let ptr = params.pattern.as_ptr();
    let fill = params.fill.as_ptr();
    HStack::new(cx, |cx| {
        HStack::new(cx, |cx| {
            Logo::new(cx)
                .size(Pixels(32.0))
                .top(Stretch(1.0))
                .bottom(Stretch(1.0));
            wordmark(cx);
        })
        .col_between(Pixels(10.0))
        .child_top(Stretch(1.0))
        .child_bottom(Stretch(1.0));
        HStack::new(cx, |cx| {
            for i in 0..PATTERNS {
                let value = i as f32 / (PATTERNS - 1) as f32;
                Label::new(cx, &letter(i))
                    .class("pick")
                    .toggle_class("on", UiData::params.map(move |p| p.pattern_index() == i))
                    // Played from the keyboard while another one is on show.
                    .toggle_class("playing", UiData::scope.map(move |s| s.pattern() == i))
                    .on_press(move |cx| set_param(cx, ptr, value));
            }
        })
        .class("segments")
        .class("patterns");
        Hold::new(cx, "FILL", fill)
            .class("chip")
            .class("fill")
            // Held here, automated, or played from the keyboard.
            .toggle_class("on", UiData::root.map(|d| filling(&d.params, &d.scope)));
        HStack::new(cx, |cx| {
            Element::new(cx).width(Stretch(1.0));
            Label::new(cx, "COPY")
                .class("chip")
                .on_press(|cx| cx.emit(UiEvent::Copy));
            Label::new(cx, "PASTE")
                .class("chip")
                .toggle_class("off", UiData::copied.map(|c| c.is_none()))
                .on_press(|cx| cx.emit(UiEvent::Paste));
            Label::new(cx, "UNDO")
                .class("chip")
                .toggle_class("off", UiData::undo.map(|u| u.is_empty()))
                .on_press(|cx| cx.emit(UiEvent::Undo));
            toggle(cx, "Bypass", &params.bypass);
        })
        .col_between(Pixels(8.0))
        .child_top(Stretch(1.0))
        .child_bottom(Stretch(1.0));
    })
    .class("header")
    .height(Pixels(60.0));
}

/// Whether a fill plays, or will from the next step on.
pub fn filling(params: &GlitchParams, scope: &Scope) -> bool {
    params.fill.value() || scope.filling()
}

/// How to edit, and what Fill does.
fn footer(cx: &mut Context, params: &GlitchParams) {
    HStack::new(cx, |cx| {
        Label::new(cx, HINT).class("meta");
        Element::new(cx).width(Stretch(1.0)).height(Pixels(1.0));
        Label::new(cx, "FILL").class("meta");
        segments(cx, &params.fill_kind);
    })
    .class("footer")
    .height(Pixels(40.0))
    .col_between(Pixels(10.0));
}

/// The line over the grid: the pattern's name and length, and the dice.
fn caption(cx: &mut Context) {
    HStack::new(cx, |cx| {
        let name = |p: &Arc<GlitchParams>| p.pattern_name(p.pattern_index()).to_uppercase();
        Label::new(cx, UiData::params.map(name)).class("title");
        HStack::new(cx, |cx| {
            for (steps, name) in LENGTHS.into_iter().zip(["1 BAR", "2 BARS", "4 BARS"]) {
                let is_on = move |p: &Arc<GlitchParams>| {
                    p.patterns.grid(p.pattern_index()).steps() == steps as usize
                };
                Label::new(cx, name)
                    .class("pick")
                    .toggle_class("on", UiData::params.map(is_on))
                    .on_press(move |cx| cx.emit(UiEvent::Length(steps)));
            }
        })
        .class("segments");
        Element::new(cx).width(Stretch(1.0)).height(Pixels(1.0));
        HStack::new(cx, |cx| {
            for (i, (_, name)) in STYLES.into_iter().enumerate() {
                Label::new(cx, &name.to_uppercase())
                    .class("pick")
                    .toggle_class("on", UiData::style.map(move |s| *s == i))
                    .on_press(move |cx| cx.emit(UiEvent::Style(i)));
            }
        })
        .class("segments");
        Label::new(cx, "RANDOM")
            .class("chip")
            .class("fit")
            .on_press(|cx| cx.emit(UiEvent::Random));
        Label::new(cx, "MUTATE")
            .class("chip")
            .on_press(|cx| cx.emit(UiEvent::Mutate));
        Label::new(cx, "CLEAR")
            .class("chip")
            .on_press(|cx| cx.emit(UiEvent::Clear));
    })
    .class("caption")
    .height(Pixels(52.0))
    .col_between(Pixels(10.0));
}

/// The names next to the grid: the dot switches a lane on and off, the name shows its controls.
fn lane_names(cx: &mut Context, params: &GlitchParams) {
    let switches = params.lane_switches().map(|p| p.as_ptr());
    VStack::new(cx, move |cx| {
        Element::new(cx).height(Pixels(WAVE_HEIGHT));
        for (i, ptr) in switches.into_iter().enumerate() {
            // SAFETY: as in `pick`.
            let is_on = move || unsafe { ptr.unmodulated_normalized_value() } > 0.5;
            HStack::new(cx, move |cx| {
                HStack::new(cx, move |cx| {
                    let (r, g, b) = theme::LANES[i];
                    // Black on the light background of the chosen lane.
                    let color = move |d: &UiData| match d.lane == i {
                        true => Color::rgb(0x0a, 0x0a, 0x0a),
                        false => Color::rgb(r, g, b),
                    };
                    // Filled while it is on, an empty frame while it is off.
                    let filled = move |d: &UiData| match is_on() {
                        true => color(d),
                        false => Color::transparent(),
                    };
                    Element::new(cx)
                        .class("dot")
                        .hoverable(false)
                        .background_color(UiData::root.map(filled))
                        .border_color(UiData::root.map(color));
                })
                .class("switch")
                .on_press(move |cx| set_param(cx, ptr, if is_on() { 0.0 } else { 1.0 }));
                Label::new(cx, &LANE_NAMES[i].to_uppercase()).hoverable(false);
            })
            .class("lane")
            .toggle_class("on", UiData::lane.map(move |l| *l == i))
            .on_press(move |cx| cx.emit(UiEvent::Lane(i)));
        }
    })
    .width(Pixels(112.0));
}

/// The controls of the chosen lane in the pattern on show.
fn lane_section(cx: &mut Context, params: &Arc<GlitchParams>) {
    let params = params.clone();
    let shown = UiData::root.map(|d| (d.lane, d.dock_pattern()));
    Binding::new(cx, shown, move |cx, shown| {
        let (lane, i) = shown.get(cx);
        let c = theme::CONCRETE;
        let params = params.clone();
        HStack::new(cx, move |cx| {
            VStack::new(cx, |cx| {
                HStack::new(cx, |cx| {
                    Label::new(cx, &LANE_NAMES[lane].to_uppercase()).class("title");
                    Label::new(cx, &letter(i)).class("title").class("whose");
                })
                .size(Auto)
                .col_between(Pixels(8.0));
                Label::new(cx, ABOUT[lane]).class("meta");
            })
            .width(Pixels(170.0))
            .child_left(Pixels(24.0))
            .child_top(Stretch(1.0))
            .child_bottom(Stretch(1.0))
            .row_between(Pixels(2.0));
            match lane {
                0 => {
                    knob(cx, "Back", c, move |p| &p.fx[i].slice_back);
                    knob(cx, "Chaos", c, move |p| &p.fx[i].slice_chaos);
                    knob(cx, "Size", c, move |p| &p.fx[i].slice_size);
                }
                1 => {
                    choice(cx, "Turn round every", |cx| {
                        segments(cx, &params.fx[i].reverse_chunk)
                    });
                    knob(cx, "Speed", c, move |p| &p.fx[i].reverse_speed);
                }
                2 => {
                    knob(cx, "Rate", c, move |p| &p.fx[i].stutter_rate);
                    knob(cx, "Ramp", c, move |p| &p.fx[i].stutter_ramp);
                    knob(cx, "Pitch", c, move |p| &p.fx[i].stutter_pitch);
                    knob(cx, "Decay", c, move |p| &p.fx[i].stutter_decay);
                }
                3 => {
                    knob(cx, "Grain", c, move |p| &p.fx[i].freeze_size);
                    knob(cx, "Spray", c, move |p| &p.fx[i].freeze_spray);
                    knob(cx, "Pitch", c, move |p| &p.fx[i].freeze_pitch);
                }
                4 => {
                    choice(cx, "The tape", |cx| segments(cx, &params.fx[i].tape_mode));
                    knob(cx, "Time", c, move |p| &p.fx[i].tape_time);
                }
                5 => {
                    knob(cx, "Rate", c, move |p| &p.fx[i].gate_rate);
                    knob(cx, "Hold", c, move |p| &p.fx[i].gate_hold);
                    knob(cx, "Fade", c, move |p| &p.fx[i].gate_fade);
                }
                6 => {
                    choice(cx, "Type", |cx| segments(cx, &params.fx[i].filter_mode));
                    knob(cx, "From", c, move |p| &p.fx[i].filter_from);
                    knob(cx, "To", c, move |p| &p.fx[i].filter_to);
                    knob(cx, "Resonance", c, move |p| &p.fx[i].filter_reso);
                }
                7 => {
                    knob(cx, "Drive", c, move |p| &p.fx[i].crush_drive);
                    knob(cx, "Bits", c, move |p| &p.fx[i].crush_bits);
                    knob(cx, "Rate", c, move |p| &p.fx[i].crush_rate);
                }
                _ => {
                    knob(cx, "Time", c, move |p| &p.fx[i].dub_time);
                    knob(cx, "Feedback", c, move |p| &p.fx[i].dub_feedback);
                    knob(cx, "Tone", c, move |p| &p.fx[i].dub_tone);
                }
            }
        })
        .class("picks")
        .width(Stretch(1.0))
        .col_between(Pixels(4.0));
    });
}

/// A row of buttons with a name over it.
fn choice(cx: &mut Context, name: &str, buttons: impl FnOnce(&mut Context)) {
    VStack::new(cx, |cx| {
        Label::new(cx, &name.to_uppercase()).class("meta");
        buttons(cx);
    })
    .width(Auto)
    .child_top(Stretch(1.0))
    .child_bottom(Stretch(1.0))
    .child_right(Pixels(10.0))
    .row_between(Pixels(8.0));
}

fn keep_section(cx: &mut Context, params: &GlitchParams) {
    HStack::new(cx, |cx| {
        VStack::new(cx, |cx| {
            toggle(cx, "Keep lows", &params.keep);
            Label::new(cx, "Kick stays whole").class("meta");
        })
        .width(Auto)
        .child_top(Stretch(1.0))
        .child_bottom(Stretch(1.0))
        .row_between(Pixels(6.0));
        knob(cx, "Below", theme::CONCRETE, |p| &p.keep_hz);
    })
    .class("centered")
    .width(Pixels(236.0))
    .col_between(Pixels(12.0));
}
