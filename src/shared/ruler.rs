//! The marks of an axis and their labels, under a view.

use super::{
    Axis, Scale,
    draw::{HAIRLINE, row_height, scaled, small_font},
};
use std::sync::Arc;
use viewr::{
    Theme,
    egui::{Galley, Rangef, Stroke, Ui, pos2},
};

/// The length of the marks, the space under them, and the least between two labels.
const MARK: f32 = 4.0;
const UNDER_MARK: f32 = 2.0;
const BETWEEN: f32 = 14.0;
/// The room of the narrowest label with the space beside it, which the first try goes by.
const NARROW: f32 = 40.0;

/// The marks of an axis that fit beside each other.
pub(crate) struct Ruler {
    scale: Scale,
    labels: Vec<Label>,
    /// The zone of a clock, and the date when no mark says it.
    caption: Option<Arc<Galley>>,
}

struct Label {
    x: f32,
    left: f32,
    /// None where it has no room.
    text: Option<Arc<Galley>>,
    dated: bool,
}

impl Ruler {
    /// The room it takes under a view.
    pub fn height(ui: &Ui, t: &Theme) -> f32 {
        (scaled(t, MARK + UNDER_MARK) + row_height(ui, &small_font(t))).ceil()
    }

    pub fn new(ui: &Ui, t: &Theme, axis: &Axis<'_>, scale: Scale) -> Self {
        let (font, between, width) = (small_font(t), scaled(t, BETWEEN), scale.right - scale.left);
        let lay = |text: String, color| ui.painter().layout_no_wrap(text, font.clone(), color);
        if scale.span.is_empty() || width <= 0.0 {
            return Self { scale, labels: Vec::new(), caption: None };
        }
        let mut most = ((width / scaled(t, NARROW)) as usize).max(1);
        // Fewer marks, further apart, until every label has room: all of them are shown, so they are evenly spaced.
        let labels = loop {
            let lay = |tick: super::axis::Tick| {
                let (x, text) = (scale.x(tick.at), lay(tick.label, t.palette.muted));
                // At the ends, a label stays inside.
                let left = (x - text.size().x / 2.0).clamp(scale.left, (scale.right - text.size().x).max(scale.left));
                (Label { x, left, text: None, dated: tick.dated }, text)
            };
            let labels: Vec<_> = axis.ticks(scale.span, most).into_iter().map(lay).collect();
            let fits = labels.windows(2).all(|l| l[0].0.left + l[0].1.size().x + between <= l[1].0.left);
            if fits || most == 1 {
                break labels;
            }
            let widest = labels.iter().map(|(_, text)| text.size().x).fold(0.0, f32::max);
            most = ((width / (widest + between)) as usize).clamp(1, most - 1);
        };
        let caption = |dated| axis.caption(scale.span, most, dated).map(|text| lay(text, t.palette.text));
        let after = |caption: &Option<Arc<Galley>>| caption.as_ref().map_or(scale.left, |c| scale.left + c.size().x + between);
        // The date is said once: by the mark of a day that starts, or before the marks when none has room.
        let zone = caption(true);
        let said = labels.iter().any(|(l, _)| l.dated && l.left >= after(&zone));
        let caption = if said { zone } else { caption(false) };
        // What the caption covers goes, and so does what still does not fit when there is hardly any room at all.
        let mut free = after(&caption);
        let mut shown = Vec::with_capacity(labels.len());
        for (mut label, text) in labels {
            if label.left >= free {
                free = label.left + text.size().x + between;
                label.text = Some(text);
            }
            shown.push(label);
        }
        Self { scale, labels: shown, caption }
    }

    /// Draws a faint line up from each mark.
    pub fn grid(&self, ui: &Ui, t: &Theme, y: impl Into<Rangef>) {
        /// How strong the lines are, as a part of other lines.
        const FAINT: f32 = 0.6;
        let y = y.into();
        for label in &self.labels {
            ui.painter().vline(label.x, y, Stroke::new(HAIRLINE, t.palette.line.gamma_multiply(FAINT)));
        }
    }

    /// Draws the marks and labels below this height.
    pub fn draw(self, ui: &Ui, t: &Theme, top: f32) {
        let (painter, mark, p) = (ui.painter(), scaled(t, MARK), &t.palette);
        let below = top + mark + scaled(t, UNDER_MARK);
        if let Some(caption) = self.caption {
            painter.galley(pos2(self.scale.left, below), caption, p.text);
        }
        for label in self.labels {
            painter.vline(label.x, top..=top + mark, Stroke::new(HAIRLINE, p.line));
            if let Some(text) = label.text {
                painter.galley(pos2(label.left, below), text, p.muted);
            }
        }
    }

    /// Where the labels are that are shown.
    #[cfg(test)]
    pub fn places(&self) -> Vec<f32> {
        self.labels.iter().filter(|l| l.text.is_some()).map(|l| l.x).collect()
    }
}
