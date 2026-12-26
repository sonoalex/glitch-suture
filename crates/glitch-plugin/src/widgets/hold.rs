//! A button that is on for as long as it is held down.

use nih_plug::prelude::ParamPtr;
use nih_plug_vizia::vizia::prelude::*;
use nih_plug_vizia::widgets::RawParamEvent;

pub struct Hold {
    param: ParamPtr,
    down: bool,
}

impl Hold {
    pub fn new<'a>(cx: &'a mut Context, text: &str, param: ParamPtr) -> Handle<'a, Self> {
        Self { param, down: false }.build(cx, |cx| {
            Label::new(cx, text).hoverable(false);
        })
    }

    /// The whole press is one gesture, so hosts record when it was let go too.
    fn set(&mut self, cx: &mut EventContext, down: bool) {
        self.down = down;
        if down {
            cx.capture();
            cx.emit(RawParamEvent::BeginSetParameter(self.param));
        }
        let value = if down { 1.0 } else { 0.0 };
        cx.emit(RawParamEvent::SetParameterNormalized(self.param, value));
        if !down {
            cx.emit(RawParamEvent::EndSetParameter(self.param));
            cx.release();
        }
    }
}

impl View for Hold {
    fn element(&self) -> Option<&'static str> {
        Some("glitch-hold")
    }

    fn event(&mut self, cx: &mut EventContext, event: &mut Event) {
        event.map(|e, meta| match e {
            WindowEvent::MouseDown(MouseButton::Left)
            | WindowEvent::MouseDoubleClick(MouseButton::Left)
            | WindowEvent::MouseTripleClick(MouseButton::Left) => {
                if !self.down {
                    self.set(cx, true);
                }
                meta.consume();
            }
            WindowEvent::MouseUp(MouseButton::Left) if self.down => {
                self.set(cx, false);
                meta.consume();
            }
            _ => {}
        });
    }
}
