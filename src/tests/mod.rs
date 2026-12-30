//! Checks of the shared parts, and of the views across themes, drawn without a window. Here is what they share.

mod activity_bar;
mod axis;
mod colors;
mod robust;
mod span;

use crate::{shared::*, *};
use viewr::{
    Palette, Style, Theme,
    egui::{Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Response, Shape, Ui, epaint::ClippedShape, pos2, vec2},
    install,
};

/// The size of the window that things are drawn in, where a view starts at the left edge and takes the whole width.
const WIDTH: f32 = 1000.0;
const HEIGHT: f32 = 400.0;

/// Draws one frame, at this time in seconds.
fn frame(ctx: &Context, time: f64, events: Vec<Event>, draw: impl FnMut(&mut Ui)) -> Vec<ClippedShape> {
    let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(WIDTH, HEIGHT)));
    let mut out = ctx.run_ui(RawInput { screen_rect, time: Some(time), events, ..Default::default() }, draw);
    out.textures_delta.clear();
    out.shapes
}

fn with(theme: Theme) -> Context {
    let ctx = Context::default();
    install(&ctx, theme);
    ctx
}

fn button(at: Pos2, pressed: bool) -> Vec<Event> {
    vec![Event::PointerMoved(at), Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]
}

fn key(key: Key, modifiers: Modifiers) -> Vec<Event> {
    [true, false].map(|pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }).into()
}

/// All the text that was drawn.
fn texts(shapes: &[ClippedShape]) -> Vec<String> {
    fn walk(s: &Shape, out: &mut Vec<String>) {
        match s {
            Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            Shape::Text(t) => out.push(t.galley.text().to_owned()),
            _ => {}
        }
    }
    let mut out = Vec::new();
    shapes.iter().for_each(|s| walk(&s.shape, &mut out));
    out
}
