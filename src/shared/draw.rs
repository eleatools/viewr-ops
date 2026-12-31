//! Lengths, text and the marks of a status, drawn alike in every view.

use std::{borrow::Cow, sync::Arc};
use viewr::{
    Status, Theme,
    egui::{
        Color32, FontId, Galley, Pos2, Rect, Response, Shape, Stroke, Ui, UiKind, pos2,
        text::{LayoutJob, TextWrapping},
        vec2,
    },
    tooltip,
};

/// The thinnest line.
pub(crate) const HAIRLINE: f32 = 1.0;
/// The size of small text, as a part of ordinary text.
const SMALL: f32 = 0.85;
/// The most characters of a text that are drawn. No screen shows more on a line.
const LONGEST_TEXT: usize = 1000;
/// The most lines of a text under the pointer.
const MOST_LINES: usize = 30;
/// Stands for a character that would draw nothing, or move the text around it.
const HIDDEN: char = '·';

/// A length made for text of the usual size, beside text of this size.
pub(crate) fn scaled(t: &Theme, length: f32) -> f32 {
    /// The size of ordinary text in a theme that sets none.
    const USUAL: f32 = 13.5;
    length * t.text_size / USUAL
}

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

/// The line around what has the keyboard.
pub(crate) fn ring(t: &Theme) -> Stroke {
    Stroke::new(t.style.focus, t.palette.accent)
}

/// Draws that line around a view, when it has the keyboard.
pub(crate) fn focus(ui: &Ui, t: &Theme, view: &Response, rect: Rect) {
    if view.has_focus() {
        ui.painter().add(t.surface(rect, t.style.corner.min(ROUNDEST), Color32::TRANSPARENT, ring(t)));
    }
}

/// Says in the middle of a view that there is nothing in it.
pub(crate) fn nothing(ui: &Ui, t: &Theme, rect: Rect, text: &str) {
    if !text.is_empty() {
        let text = one_line(ui, text, t.text_font(), t.palette.muted, rect.width());
        ui.painter().galley(rect.center() - text.size() / 2.0, text, t.palette.muted);
    }
}

/// Text as it can be shown on one line. A mark stands in for line breaks, and for characters that could hide what outside text says.
pub(crate) fn plain(text: &str) -> Cow<'_, str> {
    let text = start(text);
    if text.contains(hidden) { text.chars().map(|c| if hidden(c) { HIDDEN } else { c }).collect::<String>().into() } else { text.into() }
}

fn hidden(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{61c}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
}

/// As much of a text as is drawn.
fn start(text: &str) -> &str {
    text.char_indices().nth(LONGEST_TEXT).map_or(text, |(at, _)| &text[..at])
}

/// Shows a tooltip of several lines. It is cut to a length, as laying out a very long text takes longer than a frame.
pub(crate) fn tell(ui: &Ui, here: &Response, text: &str) {
    let cut = start(text);
    let mut lines = cut.lines();
    let shown: Vec<_> = lines.by_ref().take(MOST_LINES).map(|line| plain(&line.replace('\t', "    ")).into_owned()).collect();
    let more = cut.len() < text.len() || lines.next().is_some();
    tooltip(ui, here, shown.join("\n") + if more { "…" } else { "" });
}

/// Text on one line, with an ellipsis when it is wider than this.
pub(crate) fn one_line(ui: &Ui, text: &str, font: FontId, color: Color32, width: f32) -> Arc<Galley> {
    let mut job = LayoutJob::simple_singleline(plain(text).into_owned(), font, color);
    job.wrap = TextWrapping::truncate_at_width(width.max(0.0));
    ui.painter().layout_job(job)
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

/// What is behind a row that is chosen, or has the pointer on it.
pub(crate) fn behind(ui: &Ui, t: &Theme, rect: Rect, chosen: bool, lit: bool) {
    /// How strongly a row lights up under the pointer.
    const LIT: f32 = 0.05;
    let color = if chosen {
        t.palette.accent.gamma_multiply(t.style.highlight.clamp(0.0, 1.0))
    } else if lit {
        t.palette.text.gamma_multiply(LIT * t.style.hover.max(0.0))
    } else {
        return;
    };
    ui.painter().add(t.surface(rect, t.style.corner.min(ROUNDEST), color, Stroke::NONE));
}
/// Small things are rounded no more than this.
pub(crate) const ROUNDEST: f32 = 4.0;
