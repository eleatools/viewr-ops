//! Moving and magnifying the range that views show, and the wheel, fingers and keys that do it.

use super::{Scale, Span};
use viewr::egui::{EventFilter, Id, Key, Modifiers, PointerButton, Response, Ui};

/// The shortest range that zooming goes to. The app can choose a shorter one.
const SHORTEST: u128 = 10;
/// How much a press of a key magnifies, and how much of the range it moves by.
const PRESS_ZOOM: f64 = 1.5;
const PRESS_MOVE: f64 = 0.1;

/// The range magnified by `factor` with `about` staying in place, or nothing when that shows everything.
pub(crate) fn zoomed(range: Span, about: i128, factor: f64, whole: Span) -> Option<Span> {
    let len = range.len();
    let wanted = len as f64 / factor;
    // At least one more or less, or a short range would never change.
    let to = if factor > 1.0 {
        (wanted.round() as u128).min(len.saturating_sub(1)).max(SHORTEST.min(len))
    } else {
        (wanted.round() as u128).max(len.saturating_add(1))
    };
    let about = about.clamp(range.start(), range.end());
    let before = about.abs_diff(range.start()) as f64 / len.max(1) as f64 * to as f64;
    held(about.saturating_sub_unsigned(before.round() as u128), to, whole)
}

/// The range from another start on.
pub(crate) fn moved(range: Span, start: i128, whole: Span) -> Option<Span> {
    held(start, range.len(), whole)
}

/// A range of this length inside the whole, as near to `start` as it goes.
fn held(start: i128, len: u128, whole: Span) -> Option<Span> {
    if len >= whole.len() {
        return None;
    }
    let start = start.clamp(whole.start(), whole.end().saturating_sub_unsigned(len));
    Some(Span::new(start, start.saturating_add_unsigned(len)))
}

/// How much Ctrl and the wheel, or two fingers, magnify over a view: 1 for not at all. The wheel alone is left to scroll the page.
pub(crate) fn pinch(ui: &Ui, view: &Response) -> f64 {
    let factor = if view.contains_pointer() { f64::from(ui.input(|i| i.zoom_delta())) } else { 1.0 };
    if factor.is_finite() && factor > 0.0 { factor } else { 1.0 }
}

/// The range after the keys pressed in a view that has the keyboard: the arrows move it, plus and minus zoom, and Home shows everything.
/// A view that has a use for the up and down arrows keeps those too.
pub(crate) fn keys(ui: &Ui, view: &Response, range: Option<Span>, whole: Span, vertical_arrows: bool) -> Option<Span> {
    if !view.has_focus() {
        return range;
    }
    ui.memory_mut(|m| m.set_focus_lock_filter(view.id, EventFilter { horizontal_arrows: true, vertical_arrows, ..Default::default() }));
    let mut range = range;
    ui.input_mut(|i| {
        let mut count = |key| i.count_and_consume_key(Modifiers::NONE, key) as i32;
        let steps = count(Key::ArrowRight) - count(Key::ArrowLeft);
        // A keyboard writes + with or without Shift, and = on the same key: both count, so that Shift does not matter.
        let zoom = count(Key::Plus) + count(Key::Equals) - count(Key::Minus);
        let everything = count(Key::Home) > 0;
        if let (Some(r), true) = (range, steps != 0) {
            let by = (r.len() as f64 * PRESS_MOVE * f64::from(steps.abs())).round().max(1.0) as u128;
            let start = if steps > 0 { r.start().saturating_add_unsigned(by) } else { r.start().saturating_sub_unsigned(by) };
            range = moved(r, start, whole);
        }
        if zoom != 0 {
            let shown = range.unwrap_or(whole);
            range = zoomed(shown, shown.part(0.5), PRESS_ZOOM.powi(zoom), whole);
        }
        if everything {
            range = None;
        }
    });
    range
}

/// The range after what the user did to a view that is dragged along: with the pointer, the wheel, fingers or keys. `scale` is the range
/// as it is drawn now.
pub(crate) fn navigate(ui: &Ui, view: &Response, scale: Scale, range: Option<Span>, whole: Span, vertical_arrows: bool) -> Option<Span> {
    let (mut range, id, width) = (range, view.id.with("dragged"), f64::from((scale.right - scale.left).max(1.0)));
    // Where the range starts once what is drawn has moved by so many points.
    let start = |span: Span, points: f32| {
        let by = f64::from(points) / width * span.len() as f64;
        let whole = by.abs().round() as u128;
        if by > 0.0 { span.start().saturating_sub_unsigned(whole) } else { span.start().saturating_add_unsigned(whole) }
    };
    if view.drag_started_by(PointerButton::Primary)
        && let Some(from) = ui.input(|i| i.pointer.press_origin())
    {
        ui.data_mut(|d| d.insert_temp(id, (scale.span, from.x)));
    }
    if view.dragged_by(PointerButton::Primary) {
        // From where it was taken, as moves of less than a value would add up to nothing.
        if let (Some((span, from)), Some(at)) = (ui.data(|d| d.get_temp::<(Span, f32)>(id)), view.interact_pointer_pos()) {
            range = moved(span, start(span, at.x - from), whole);
        }
    } else if view.contains_pointer() && scale.span.len() < whole.len() {
        let across = ui.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta.x));
        if across != 0.0 {
            range = moved(scale.span, start(scale.span, across), whole);
        }
    }
    let factor = pinch(ui, view);
    if factor != 1.0
        && let Some(at) = view.hover_pos()
    {
        range = zoomed(range.unwrap_or(whole), scale.value(at.x), factor, whole);
    }
    keys(ui, view, range, whole, vertical_arrows)
}

/// The range a view shows: that of the app, or one of its own when it was given none.
pub(crate) struct Shown<'a> {
    id: Id,
    given: Option<&'a mut Option<Span>>,
    pub range: Option<Span>,
}

impl<'a> Shown<'a> {
    pub fn new(ui: &Ui, id: Id, given: Option<&'a mut Option<Span>>) -> Self {
        let id = id.with("range");
        let range = given.as_ref().map_or_else(|| ui.data(|d| d.get_temp(id)).unwrap_or_default(), |range| **range);
        // One that is empty shows nothing.
        Self { id, given, range: range.filter(|r| !r.is_empty()) }
    }

    /// Shows another range. Returns whether it is another one.
    pub fn set(&mut self, ui: &Ui, range: Option<Span>) -> bool {
        if range == self.range {
            return false;
        }
        self.range = range;
        match &mut self.given {
            Some(given) => **given = range,
            None => {
                ui.data_mut(|d| d.insert_temp(self.id, range));
            }
        }
        true
    }
}
