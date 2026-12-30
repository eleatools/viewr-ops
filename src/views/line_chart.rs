//! Lines of values, along time or positions.

use super::Overrides;
use crate::shared::{
    Axis, DataColors, Fold, Levels, Ruler, Scale, Span,
    draw::{HAIRLINE, ROUNDEST, one_line, ring, row_height, scaled, small_font, text_at, usable},
    number,
    zoom::{self, Shown},
};
use std::sync::Arc;
use viewr::{
    Status, Theme,
    egui::{Color32, Id, PointerButton, Rect, Role, Sense, Shape, Stroke, Ui, UiBuilder, WidgetInfo, pos2, vec2},
};

/// The height without the axis and the names.
const HEIGHT: f32 = 160.0;
const NARROWEST: f32 = 60.0;
/// The thickness of lines, and the size of the dot of a value on its own and of the one beside the pointer.
const LINE: f32 = 1.6;
const DOT: f32 = 2.0;
const POINT: f32 = 3.5;
/// The space between the values at the side and the chart, and between the names above it.
const BESIDE: f32 = 8.0;
const BETWEEN: f32 = 16.0;
const SWATCH: f32 = 9.0;
/// The height that each mark at the side takes, at least.
const APART: f32 = 34.0;
/// The space above the highest value and below the lowest, as a part of what lies between them.
const AROUND: f64 = 0.06;
/// The dashes of a threshold.
const DASH: f32 = 5.0;
const DASH_GAP: f32 = 4.0;
/// How strong the line at the pointer is.
const POINTER: f32 = 0.6;

/// The lowest and the highest values in every part of a long [`Line`], worked out once. With them, a line of millions of values is as quick
/// to draw as a short one. Your app keeps this beside the values, and makes it anew when they change; it can [`push`](Self::push) those
/// that are added at the end.
#[derive(Debug, Clone, Default)]
pub struct Extremes(Levels<Range>);

impl Extremes {
    /// The extremes of this many values, given by their place from 0.
    pub fn new(count: usize, value: impl Fn(usize) -> f64) -> Self {
        let mut out = Self::default();
        (0..count).for_each(|i| out.push(value(i)));
        out
    }
    /// Adds a value at the end.
    pub fn push(&mut self, value: f64) {
        self.0.push(Range::of(value));
    }
    /// How many values there are.
    pub fn len(&self) -> usize {
        self.0.len()
    }
    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// From the lowest to the highest of some values, and whether one of them is missing.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Range {
    low: f64,
    high: f64,
    broken: bool,
}

impl Fold for Range {
    const NONE: Self = Self { low: f64::INFINITY, high: f64::NEG_INFINITY, broken: false };
    fn with(self, other: Self) -> Self {
        Self { low: self.low.min(other.low), high: self.high.max(other.high), broken: self.broken || other.broken }
    }
}

impl Range {
    fn of(v: f64) -> Self {
        if v.is_finite() { Self { low: v, high: v, broken: false } } else { Self { broken: true, ..Self::NONE } }
    }
    fn some(self) -> Option<Self> {
        (self.low <= self.high).then_some(self)
    }
}

/// A line of a [`LineChart`].
#[must_use = "a line is drawn by a `LineChart`"]
pub struct Line<'a> {
    name: String,
    count: usize,
    point: Box<dyn Fn(usize) -> (i128, f64) + 'a>,
    color: Option<Color32>,
    gap: Option<u128>,
    extremes: Option<&'a Extremes>,
}

impl<'a> Line<'a> {
    /// A line through this many values. `point` gives where one is, such as when it was measured, and the value itself, by its place from 0.
    /// They are in order, from the first to the last. A value that is not a number is missing, and breaks the line.
    pub fn new(name: impl Into<String>, count: usize, point: impl Fn(usize) -> (i128, f64) + 'a) -> Self {
        Self { name: name.into(), count, point: Box::new(point), color: None, gap: None, extremes: None }
    }
    /// Its colour. Without it, each line has one of [`DataColors`], by its place.
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }
    /// Breaks the line where two values are further apart than this, so that it does not look as if something was measured between them.
    pub fn gap(mut self, longest: u128) -> Self {
        self.gap = Some(longest);
        self
    }
    /// What makes a very long line quick to draw. Values that were added since are looked at one by one.
    pub fn extremes(mut self, extremes: &'a Extremes) -> Self {
        self.extremes = Some(extremes);
        self
    }

    fn at(&self, i: usize) -> i128 {
        (self.point)(i).0
    }
    fn value(&self, i: usize) -> f64 {
        (self.point)(i).1
    }

    /// The first value from one place up to another for which this no longer holds.
    fn first(&self, from: usize, to: usize, holds: impl Fn(i128) -> bool) -> usize {
        let (mut low, mut high) = (from, to);
        while low < high {
            let middle = low + (high - low) / 2;
            if holds(self.at(middle)) { low = middle + 1 } else { high = middle }
        }
        low
    }

    /// The lowest and the highest from one place up to another.
    fn range(&self, from: usize, to: usize) -> Range {
        let known = self.extremes.map_or(0, |e| e.len().min(self.count)).clamp(from, to);
        let folded = self.extremes.map_or(Range::NONE, |e| e.0.fold(from, known, |i| Range::of(self.value(i))));
        (known..to).fold(folded, |all, i| all.with(Range::of(self.value(i))))
    }

    /// The places of the values in a span, with one more at either side, where the line comes from and goes to.
    fn seen(&self, span: Span) -> (usize, usize) {
        let from = self.first(0, self.count, |at| at < span.start());
        let to = self.first(from, self.count, |at| at <= span.end());
        (from.saturating_sub(1), (to + 1).min(self.count))
    }

    /// The value that was measured last at this moment, unless it is missing or too long ago.
    fn last(&self, moment: i128) -> Option<(i128, f64)> {
        let i = self.first(0, self.count, |at| at <= moment).checked_sub(1)?;
        let (at, value) = (self.point)(i);
        // Between two values too far apart, there is no line.
        let within = self.gap.is_none_or(|gap| at.abs_diff(moment) <= gap && (i + 1 == self.count || at.abs_diff(self.at(i + 1)) <= gap));
        (value.is_finite() && within).then_some((at, value))
    }
}

/// A level that a [`LineChart`] marks, such as one that should not be passed.
#[derive(Debug, Clone, PartialEq)]
#[must_use = "a threshold is drawn by a `LineChart`"]
pub struct Threshold {
    value: f64,
    name: String,
    status: Option<Status>,
}

impl Threshold {
    /// A level with this name.
    pub fn new(value: f64, name: impl Into<String>) -> Self {
        Self { value, name: name.into(), status: None }
    }
    /// Draws it in the colour of a status.
    pub fn status(mut self, status: Status) -> Self {
        self.status = Some(status);
        self
    }
}

/// What the user did in a [`LineChart`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct LineChartResponse {
    /// The user zoomed or moved, so that another range is shown.
    pub moved: bool,
    /// The user chose another moment, or none.
    pub selected: bool,
    /// The moment under the pointer, such as to mark it in other views.
    pub hovered: Option<i128>,
}

/// Values over time, such as how busy a system is, with the levels they should stay below.
///
/// ```
/// # struct App { cpu: Vec<(i128, f64)>, shown: Option<viewr_ops::Span> }
/// # fn draw(ui: &mut viewr::egui::Ui, app: &mut App) {
/// use viewr::Status;
/// use viewr_ops::{Axis, Line, LineChart, Threshold};
///
/// let cpu = &app.cpu;
/// let lines = [Line::new("CPU", cpu.len(), |i| cpu[i])];
/// let limits = [Threshold::new(90.0, "limit").status(Status::Error)];
/// LineChart::new(&lines).axis(Axis::clock()).thresholds(&limits).values(|v| format!("{v:.0} %")).range(&mut app.shown).show(ui);
/// # }
/// ```
///
/// Where several values share a pixel, the line covers all from the lowest to the highest, so that a short peak is seen however far out
/// you zoom. A chart has one scale: values of different kinds, such as percent and bytes, go in charts of their own, which can share a
/// range.
///
/// # Moving around
///
/// Dragging moves along, and Ctrl and the wheel, or two fingers, zoom. A click chooses a moment, and a double-click shows everything. With
/// the keyboard, the left and right arrows move, plus and minus zoom, and Home shows everything.
#[must_use = "nothing is drawn without `show`"]
pub struct LineChart<'a> {
    lines: &'a [Line<'a>],
    thresholds: &'a [Threshold],
    axis: Axis<'a>,
    whole: Option<Span>,
    range: Option<&'a mut Option<Span>>,
    selected: Option<&'a mut Option<i128>>,
    between: Option<(f64, f64)>,
    values: Option<Box<dyn Fn(f64) -> String + 'a>>,
    side: Option<f32>,
    height: Option<f32>,
    empty: String,
    name: String,
    over: Overrides,
}

view!(id ['a] LineChart<'a>);

impl<'a> LineChart<'a> {
    /// A chart of these lines.
    pub fn new(lines: &'a [Line<'a>]) -> Self {
        Self {
            lines,
            thresholds: &[],
            axis: Axis::default(),
            whole: None,
            range: None,
            selected: None,
            between: None,
            values: None,
            side: None,
            height: None,
            empty: String::new(),
            name: String::new(),
            over: Overrides::default(),
        }
    }
    /// What the places of the values are, such as [`Axis::clock`]. Without it, they are positions.
    pub fn axis(mut self, axis: Axis<'a>) -> Self {
        self.axis = axis;
        self
    }
    /// Levels to mark. They are always in view.
    pub fn thresholds(mut self, thresholds: &'a [Threshold]) -> Self {
        self.thresholds = thresholds;
        self
    }
    /// All there is to show. Without it, that is from the first value to the last. Give it to views that share a range, so that everything
    /// is the same in each.
    pub fn whole(mut self, whole: impl Into<Span>) -> Self {
        self.whole = Some(whole.into());
        self
    }
    /// The range that is shown, which your app keeps. `None` is everything. Without this, the chart keeps its own.
    pub fn range(mut self, range: &'a mut Option<Span>) -> Self {
        self.range = Some(range);
        self
    }
    /// Lets the user choose a moment, and marks the one chosen, or one that your app chose.
    pub fn select(mut self, selected: &'a mut Option<i128>) -> Self {
        self.selected = Some(selected);
        self
    }
    /// Shows the values from `low` to `high`, such as 0 to 100 for percent. Without it, that is what is needed for those in view.
    pub fn between(mut self, low: f64, high: f64) -> Self {
        self.between = Some((low, high));
        self
    }
    /// How values are written, such as with a unit.
    pub fn values(mut self, write: impl Fn(f64) -> String + 'a) -> Self {
        self.values = Some(Box::new(write));
        self
    }
    /// The width of the values at the left, so that views above each other line up. Without it, that is what the values need.
    pub fn side(mut self, width: f32) -> Self {
        self.side = usable(width);
        self
    }
    /// The height in points, without the names above it and the axis below.
    pub fn height(mut self, height: f32) -> Self {
        self.height = usable(height);
        self
    }
    /// What to say when there are no values.
    pub fn empty(mut self, text: impl Into<String>) -> Self {
        self.empty = text.into();
        self
    }
    /// What it shows, for screen readers.
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    /// Draws the chart over the width there is.
    pub fn show(mut self, ui: &mut Ui) -> LineChartResponse {
        std::mem::take(&mut self.over).section(ui, |ui, t, id| self.draw(ui, t, id))
    }

    fn draw(mut self, ui: &mut Ui, t: &Arc<Theme>, id: Id) -> LineChartResponse {
        let mut out = LineChartResponse { moved: false, selected: false, hovered: None };
        let (p, small) = (&t.palette, small_font(t));
        let height = self.height.unwrap_or_else(|| scaled(t, HEIGHT)).max(1.0);
        let above = row_height(ui, &small) + scaled(t, BESIDE);
        let below = Ruler::height(ui, t);
        let width = usable(ui.available_width()).unwrap_or(0.0).max(scaled(t, NARROWEST));
        let (_, outer) = ui.allocate_space(vec2(width, above + height + below));

        // How wide the values at the side are depends on what is in view, and that is known from the range before the user moves it.
        let whole = self.all();
        let mut shown = Shown::new(ui, id, self.range.take());
        let range = self.fitted(shown.range.unwrap_or(whole));
        let marks = marks(range, height / scaled(t, APART));
        let texts: Vec<_> =
            marks.iter().map(|(v, step)| (*v, one_line(ui, &self.write(*v, *step), small.clone(), p.muted, width / 2.0))).collect();
        let widest = texts.iter().map(|(_, text)| text.size().x).fold(0.0, f32::max);
        let side = self.side.unwrap_or((widest + scaled(t, BESIDE)).ceil()).min(width / 2.0);
        let plot = Rect::from_min_max(outer.min + vec2(side, above), pos2(outer.right(), outer.top() + above + height));

        let r = ui.interact(plot, id, Sense::click_and_drag());
        let scale = |range: Option<Span>| Scale { span: range.unwrap_or(whole), left: plot.left(), right: plot.right() };
        let to = zoom::navigate(ui, &r, scale(shown.range), shown.range, whole, false);
        out.moved |= shown.set(ui, to);
        let pointer = r.hover_pos().filter(|_| !r.dragged()).filter(|at| plot.contains(*at));
        if r.clicked() {
            r.request_focus();
        }
        let clicked = r.clicked_by(PointerButton::Primary).then(|| r.interact_pointer_pos()).flatten();
        if r.double_clicked() {
            out.moved |= shown.set(ui, None);
        } else if let (Some(at), Some(selected)) = (clicked, &mut self.selected) {
            let at = Some(scale(shown.range).value(at.x));
            out.selected = **selected != at;
            **selected = at;
        }
        let scale = scale(shown.range);
        out.hovered = pointer.map(|at| scale.value(at.x));
        let chosen = self.selected.as_ref().and_then(|s| **s);
        r.widget_info(|| WidgetInfo::labeled(Role::Canvas, ui.is_enabled(), format!("{} {}", self.name, self.axis.describe(scale.span))));
        if out.moved || out.selected {
            ui.ctx().request_repaint();
        }
        if !ui.is_rect_visible(outer) {
            return out;
        }

        let y = |v: f64| {
            let part = ((v - range.low) / (range.high - range.low)).clamp(-1.0, 2.0);
            (f64::from(plot.bottom()) - part * f64::from(plot.height())) as f32
        };
        let ruler = Ruler::new(ui, t, &self.axis, scale);
        ruler.grid(ui, t, plot.y_range());
        let half = row_height(ui, &small) / 2.0;
        for (v, text) in texts {
            let at = y(v);
            ui.painter().hline(plot.x_range(), at, Stroke::new(HAIRLINE, p.line));
            let top = (at - half).clamp(outer.top() + above - half, plot.bottom() - half);
            ui.painter().galley(pos2(plot.left() - scaled(t, BESIDE) - text.size().x, top), text, p.muted);
        }
        let colors = DataColors::new(t);
        let color = |i: usize| self.lines[i].color.unwrap_or_else(|| colors.series(i));
        {
            let mut inside = ui.new_child(UiBuilder::new().max_rect(plot));
            inside.shrink_clip_rect(plot.expand2(vec2(0.0, LINE)));
            for threshold in self.thresholds.iter().filter(|l| l.value.is_finite()) {
                let color = threshold.status.map_or(p.muted, |s| s.color(t));
                let at = y(threshold.value);
                let dashes = Shape::dashed_line(
                    &[pos2(plot.left(), at), pos2(plot.right(), at)],
                    Stroke::new(HAIRLINE, color),
                    scaled(t, DASH),
                    scaled(t, DASH_GAP),
                );
                inside.painter().extend(dashes);
                // Above it, or below when it is at the top.
                let label = if at - 2.0 * half > plot.top() { at - half } else { at + half };
                let text = one_line(&inside, &threshold.name, small.clone(), p.muted, plot.width() / 2.0);
                let left = plot.right() - text.size().x - scaled(t, BESIDE) / 2.0;
                inside.painter().galley(pos2(left, label - half), text, p.muted);
            }
            for (i, line) in self.lines.iter().enumerate() {
                draw_line(&inside, t, line, scale, &y, color(i));
            }
        }

        // The moment that is chosen, and the one under the pointer with the values there.
        let vertical = |x: f32, stroke| ui.painter().vline(x, plot.y_range(), stroke);
        if let Some(at) = chosen.filter(|at| scale.span.start() <= *at && *at <= scale.span.end()) {
            vertical(scale.x(at), Stroke::new(LINE, p.accent));
        }
        let told = out.hovered.or(chosen);
        if let Some(at) = out.hovered {
            vertical(scale.x(at), Stroke::new(HAIRLINE, p.text.gamma_multiply(POINTER)));
        }
        if let Some(at) = told {
            for (i, line) in self.lines.iter().enumerate() {
                if let Some((at, value)) = line.last(at)
                    && scale.span.start() <= at
                    && (range.low..=range.high).contains(&value)
                {
                    let radius = scaled(t, POINT);
                    ui.painter().circle(pos2(scale.x(at), y(value)), radius, color(i), Stroke::new(LINE, p.panel));
                }
            }
        }
        self.names(ui, t, outer.with_max_y(outer.top() + above), told, scale, &color);
        ruler.draw(ui, t, plot.bottom());
        if self.lines.iter().all(|l| l.count == 0) && !self.empty.is_empty() {
            let text = one_line(ui, &self.empty, t.text_font(), p.muted, plot.width());
            ui.painter().galley(plot.center() - text.size() / 2.0, text, p.muted);
        }
        if r.has_focus() {
            ui.painter().add(t.surface(plot, t.style.corner.min(ROUNDEST), Color32::TRANSPARENT, ring(t)));
        }
        out
    }

    /// The names of the lines with their values: those at a moment, or the last ones.
    fn names(&self, ui: &Ui, t: &Theme, row: Rect, at: Option<i128>, scale: Scale, color: &dyn Fn(usize) -> Color32) {
        let (p, small, middle) = (&t.palette, small_font(t), row.top() + row_height(ui, &small_font(t)) / 2.0);
        let mut right = row.right();
        // When it is belongs at the end, where it does not push the names around.
        if let Some(at) = at {
            let exact = i128::try_from(scale.span.len() / (scale.right - scale.left).max(1.0) as u128).unwrap_or(i128::MAX);
            let text = self.axis.moment(at, 10_i128.pow(exact.max(1).ilog10()));
            let text = one_line(ui, &text, small.clone(), p.muted, row.width() / 2.0);
            right -= text.size().x;
            ui.painter().galley(pos2(right, row.top()), text, p.muted);
            right -= scaled(t, BETWEEN);
        }
        let step = self.exact(scale.span);
        let mut left = scale.left;
        for (i, line) in self.lines.iter().enumerate() {
            let swatch = scaled(t, SWATCH);
            let room = right - left - swatch - scaled(t, BESIDE);
            if room <= scaled(t, BETWEEN) {
                break;
            }
            ui.painter().line_segment([pos2(left, middle), pos2(left + swatch, middle)], Stroke::new(2.0 * LINE, color(i)));
            left += swatch + scaled(t, BESIDE) / 2.0;
            left += text_at(ui, pos2(left, middle), &line.name, small.clone(), p.muted, room) + scaled(t, BESIDE) / 2.0;
            let value = match at {
                Some(at) => line.last(at).map(|(_, v)| v),
                None => line.count.checked_sub(1).map(|i| line.value(i)).filter(|v| v.is_finite()),
            };
            let value = value.map_or_else(|| "–".to_owned(), |v| self.write(v, step));
            left += text_at(ui, pos2(left, middle), &value, small.clone(), p.text, (right - left).max(0.0)) + scaled(t, BETWEEN);
        }
    }

    /// All there is.
    fn all(&self) -> Span {
        if let Some(whole) = self.whole.filter(|w| !w.is_empty()) {
            return whole;
        }
        let ends = self.lines.iter().filter(|l| l.count > 0).map(|l| Span::new(l.at(0), l.at(l.count - 1)));
        let all = ends.reduce(|a, b| Span::new(a.start().min(b.start()), a.end().max(b.end()))).unwrap_or(Span::moment(0));
        if !all.is_empty() {
            return all;
        }
        let around = self.axis.around();
        Span::new(all.start().saturating_sub_unsigned(around), all.end().saturating_add_unsigned(around))
    }

    /// The lowest and highest value to show, never the same.
    fn fitted(&self, span: Span) -> Range {
        if let Some((a, b)) = self.between
            && a.is_finite()
            && b.is_finite()
            && a != b
        {
            return Range { low: a.min(b), high: a.max(b), broken: false };
        }
        let seen = |line: &Line<'_>| {
            let (from, to) = line.seen(span);
            line.range(from, to)
        };
        let lines = self.lines.iter().map(seen);
        let all = lines.chain(self.thresholds.iter().map(|l| Range::of(l.value))).fold(Range::NONE, Fold::with);
        let Some(all) = all.some() else { return Range { low: 0.0, high: 1.0, broken: false } };
        // Halved first, as the difference between the largest numbers is no number.
        let half = all.high / 2.0 - all.low / 2.0;
        let around = if half > 0.0 { half * 2.0 * AROUND } else { (all.high.abs() * AROUND).max(1.0) };
        // What is never below 0 is not shown as if it could be.
        let low = if all.low >= 0.0 { (all.low - around).max(0.0) } else { all.low - around };
        let high = if all.high <= 0.0 && half > 0.0 { (all.high + around).min(0.0) } else { all.high + around };
        let limit = f64::MAX / 4.0;
        Range {
            low: low.clamp(-limit, limit),
            high: high.clamp(-limit, limit).max(low.clamp(-limit, limit) + f64::MIN_POSITIVE),
            broken: false,
        }
    }

    /// How exact values in a span are said: to a hundredth of what is in view.
    fn exact(&self, span: Span) -> f64 {
        let range = self.fitted(span);
        10_f64.powf(((range.high - range.low) / 100.0).log10().floor())
    }

    fn write(&self, value: f64, step: f64) -> String {
        self.values.as_ref().map_or_else(|| number(value, step), |write| write(value))
    }
}

/// Round values to mark, at most about this many, each with how far apart they are.
fn marks(range: Range, most: f32) -> Vec<(f64, f64)> {
    const FEWEST: f32 = 2.0;
    const MOST: f32 = 50.0;
    let least = (range.high - range.low) / f64::from(most.clamp(FEWEST, MOST));
    if !(least.is_normal() && least > 0.0) {
        return vec![(range.low, 0.0)];
    }
    let ten = 10_f64.powf(least.log10().floor());
    let step = [1.0, 2.0, 5.0, 10.0].map(|n| n * ten).into_iter().find(|s| *s >= least * 0.999).unwrap_or(10.0 * ten);
    let (first, last) = ((range.low / step - 1e-6).ceil(), (range.high / step + 1e-6).floor());
    // Far from 0, numbers may be too coarse to tell the marks apart.
    let count = (last - first).clamp(0.0, f64::from(MOST)) as usize;
    let mut out: Vec<_> = (0..=count).map(|i| ((first + i as f64) * step, step)).filter(|(v, _)| v.is_finite()).collect();
    out.dedup_by(|a, b| a.0 == b.0);
    out
}

/// Draws a line, through each value where they are far apart, and otherwise from the lowest to the highest in each column of pixels.
fn draw_line(ui: &Ui, t: &Theme, line: &Line<'_>, scale: Scale, y: &dyn Fn(f64) -> f32, color: Color32) {
    let (from, to) = line.seen(scale.span);
    let columns = ((scale.right - scale.left) * ui.pixels_per_point()).max(1.0) as usize;
    let stroke = Stroke::new(scaled(t, LINE), color);
    let mut part: Vec<viewr::egui::Pos2> = Vec::new();
    let end = |part: &mut Vec<viewr::egui::Pos2>| match part.len() {
        0 => {}
        1 => _ = ui.painter().circle_filled(part.remove(0), scaled(t, DOT), color),
        _ => _ = ui.painter().add(Shape::line(std::mem::take(part), stroke)),
    };
    let apart = |a: i128, b: i128| line.gap.is_some_and(|gap| a.abs_diff(b) > gap);
    if to - from <= 2 * columns {
        let mut last = None;
        for i in from..to {
            let (at, value) = (line.point)(i);
            if !value.is_finite() || last.is_some_and(|last| apart(last, at)) {
                end(&mut part);
            }
            if value.is_finite() {
                part.push(pos2(scale.x(at), y(value)));
            }
            last = Some(at);
        }
        return end(&mut part);
    }
    let (mut at, mut last) = (from, None);
    for column in 0..=columns {
        let edge = scale.span.part((column + 1) as f64 / columns as f64);
        let next = if column == columns { to } else { line.first(at, to, |v| v < edge) };
        if next == at {
            continue;
        }
        let (first, latest) = (line.at(at), line.at(next - 1));
        if last.is_some_and(|last| apart(last, first)) {
            end(&mut part);
        }
        let all = line.range(at, next);
        let x = scale.x(first.max(scale.span.start()));
        // In the order that makes the line shortest: from where it comes to where it leaves.
        if let Some(Range { low, high, broken }) = all.some() {
            let (first, final_) = (line.value(at), line.value(next - 1));
            if !first.is_finite() {
                end(&mut part);
            }
            let through = if final_ >= first { [first, low, high, final_] } else { [first, high, low, final_] };
            let mut before = None;
            for v in through.into_iter().filter(|v| v.is_finite()) {
                if before != Some(v) {
                    part.push(pos2(x, y(v)));
                }
                before = Some(v);
            }
            if broken && !final_.is_finite() {
                end(&mut part);
            }
        } else {
            end(&mut part);
        }
        (at, last) = (next, Some(latest));
    }
    end(&mut part);
}
