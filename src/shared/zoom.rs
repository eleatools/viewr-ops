//! Moving and magnifying the range that views show, and the wheel, fingers and keys that do it.

use super::Span;
use viewr::egui::{EventFilter, Key, Modifiers, Response, Ui};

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
pub(crate) fn keys(ui: &Ui, view: &Response, range: Option<Span>, whole: Span) -> Option<Span> {
    if !view.has_focus() {
        return range;
    }
    ui.memory_mut(|m| m.set_focus_lock_filter(view.id, EventFilter { horizontal_arrows: true, ..Default::default() }));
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
            range = zoomed(shown, shown.at(0.5), PRESS_ZOOM.powi(zoom), whole);
        }
        if everything {
            range = None;
        }
    });
    range
}
