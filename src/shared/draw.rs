//! Small text in code, and the marks of a status, drawn alike in every view.

use viewr::{
    Palette, Status, Theme, contrast,
    egui::{Color32, FontId, Pos2, Rect, Shape, Stroke, Ui, pos2, vec2},
};
use viewr_kit::draw::HAIRLINE;

/// The font of small text in which all characters are as wide.
pub(crate) fn mono_font(t: &Theme) -> FontId {
    FontId::new(t.small_font().size, t.fonts.mono.clone())
}

/// Whichever of the text and the background of a theme is easier to read on a colour.
pub(crate) fn readable_on(palette: &Palette, color: Color32) -> Color32 {
    if contrast(palette.text, color) >= contrast(palette.bg, color) { palette.text } else { palette.bg }
}

/// How serious a status is, from 0 for none.
pub(crate) fn severity(status: Option<Status>) -> usize {
    match status {
        None => 0,
        Some(Status::Ok) => 1,
        Some(Status::Warn) => 3,
        Some(Status::Error) => 4,
        Some(_) => 2,
    }
}
/// From this severity on, a status has a shape of its own.
pub(crate) const SERIOUS: usize = 3;
/// The status of each severity.
pub(crate) const STATUSES: [Option<Status>; 5] = [None, Some(Status::Ok), Some(Status::Info), Some(Status::Warn), Some(Status::Error)];

/// The mark of something with a status, this far from its middle to its edge. What is serious differs in shape as well as in colour.
pub(crate) fn status_mark(status: Option<Status>, c: Pos2, r: f32, color: Color32) -> Shape {
    match status {
        Some(Status::Warn) => {
            Shape::convex_polygon(vec![c + vec2(0.0, -r), c + vec2(r, r * 0.8), c + vec2(-r, r * 0.8)], color, Stroke::NONE)
        }
        Some(Status::Error) => {
            Shape::convex_polygon(vec![c + vec2(0.0, -r), c + vec2(r, 0.0), c + vec2(0.0, r), c + vec2(-r, 0.0)], color, Stroke::NONE)
        }
        _ => Shape::circle_filled(c, r * 0.7, color),
    }
}

/// Thin slanted lines over a part where nothing is known.
pub(crate) fn hatch(ui: &Ui, rect: Rect, color: Color32) {
    /// How far apart the lines are.
    const APART: f32 = 7.0;
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let seen = painter.clip_rect();
    if !seen.is_positive() {
        return;
    }
    // Counted from the edge of the screen, so that they stay in place while the part moves.
    let (first, last) = (((seen.left() + seen.top()) / APART).floor() as i32, ((seen.right() + seen.bottom()) / APART).ceil() as i32);
    for i in first..=last {
        let sum = i as f32 * APART;
        painter.line_segment([pos2(sum - seen.top(), seen.top()), pos2(sum - seen.bottom(), seen.bottom())], Stroke::new(HAIRLINE, color));
    }
}
