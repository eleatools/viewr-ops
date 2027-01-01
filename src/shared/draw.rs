//! Lengths, text and the marks of a status, drawn alike in every view.

use std::sync::Arc;
use viewr::{
    Density, Highlight, Status, Theme,
    egui::{Color32, EventFilter, FontId, Galley, Id, Pos2, Rect, Response, RichText, Shape, Stroke, Ui, UiBuilder, UiKind, pos2, vec2},
    tooltip, visible_text,
};

/// The thinnest line.
pub(crate) const HAIRLINE: f32 = 1.0;
/// The size of small text, as a part of ordinary text.
const SMALL: f32 = 0.85;
/// The most characters of a text that are drawn. No screen shows more on a line.
const LONGEST_TEXT: usize = 1000;
/// The most lines of a text under the pointer.
const MOST_LINES: usize = 30;

/// A length that can be drawn with, no longer than any screen.
pub(crate) fn usable(length: f32) -> Option<f32> {
    const LONGEST: f32 = 10_000.0;
    (length >= 0.0).then(|| length.min(LONGEST))
}

pub(crate) fn small_font(t: &Theme) -> FontId {
    FontId::new(t.text_size * SMALL, t.fonts.text.clone())
}

pub(crate) fn mono_font(t: &Theme) -> FontId {
    FontId::new(t.text_size * SMALL, t.fonts.mono.clone())
}

pub(crate) fn row_height(ui: &Ui, font: &FontId) -> f32 {
    ui.fonts_mut(|f| f.row_height(font))
}

/// The height there is, or none inside something that scrolls, where that has no end.
pub(crate) fn free_height(ui: &Ui) -> Option<f32> {
    let scrolls = ui.stack().iter().any(|s| s.kind() == Some(UiKind::ScrollArea));
    if scrolls { None } else { usable(ui.available_height()) }
}

/// The width there is, or this one when there is less.
pub(crate) fn free_width(ui: &Ui, least: f32) -> f32 {
    usable(ui.available_width()).unwrap_or(0.0).max(least)
}

/// A length beside text of the usual size, given for a comfortable and for a compact theme.
pub(crate) fn dense(t: &Theme, [comfortable, compact]: [f32; 2]) -> f32 {
    t.scaled(if t.density == Density::Compact { compact } else { comfortable })
}

/// A part of a view, outside of which nothing is drawn.
pub(crate) fn inside(ui: &mut Ui, rect: Rect) -> Ui {
    let mut inside = ui.new_child(UiBuilder::new().max_rect(rect));
    inside.shrink_clip_rect(rect);
    inside
}

/// Keeps these arrows for a view that has the keyboard, rather than letting them go to the next component.
pub(crate) fn keep_arrows(ui: &Ui, id: Id, horizontal_arrows: bool, vertical_arrows: bool) {
    let filter = EventFilter { horizontal_arrows, vertical_arrows, ..Default::default() };
    ui.memory_mut(|m| m.set_focus_lock_filter(id, filter));
}

/// Draws a line around a view that has the keyboard.
pub(crate) fn focus(ui: &Ui, t: &Theme, view: &Response, rect: Rect) {
    if view.has_focus() {
        ui.painter().add(t.surface(rect, t.style.corner.min(ROUNDEST), Color32::TRANSPARENT, t.ring()));
    }
}

/// Says in the middle of a view that there is nothing in it.
pub(crate) fn nothing(ui: &Ui, t: &Theme, rect: Rect, text: &str) {
    if !text.is_empty() {
        let text = one_line(ui, text, t.text_font(), t.palette.muted, rect.width());
        ui.painter().galley(rect.center() - text.size() / 2.0, text, t.palette.muted);
    }
}

/// As much of a text as is drawn.
fn start(text: &str) -> &str {
    text.char_indices().nth(LONGEST_TEXT).map_or(text, |(at, _)| &text[..at])
}

/// Shows a tooltip of several lines, unless it is empty. It is cut to a length, as laying out a very long text takes longer than a frame.
pub(crate) fn tell(ui: &Ui, here: &Response, text: &str) {
    if text.is_empty() {
        return;
    }
    let cut = start(text);
    let mut lines = cut.lines();
    let shown: Vec<_> = lines.by_ref().take(MOST_LINES).map(|line| visible_text(&line.replace('\t', "    ")).into_owned()).collect();
    let more = cut.len() < text.len() || lines.next().is_some();
    tooltip(ui, here, shown.join("\n") + if more { "…" } else { "" });
}

/// Text on one line in this font and colour, as viewr lays it out.
pub(crate) fn one_line(ui: &Ui, text: &str, font: FontId, color: Color32, width: f32) -> Arc<Galley> {
    Highlight::new(RichText::new(text).font(font).color(color), []).layout(ui, width)
}

/// Draws text with the middle of its left edge here. Returns how wide it is.
pub(crate) fn text_at(ui: &Ui, at: Pos2, text: &str, font: FontId, color: Color32, width: f32) -> f32 {
    let text = one_line(ui, text, font, color, width);
    let size = text.size();
    ui.painter().galley(pos2(at.x, at.y - size.y / 2.0), text, color);
    size.x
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

/// Small things are rounded no more than this.
pub(crate) const ROUNDEST: f32 = 4.0;
