//! How much happened when, in a strip to choose a range on.

use super::{Overrides, scaled, usable};
use crate::shared::{Axis, Scale, Span, grouped, zoom};
use std::sync::Arc;
use viewr::{
    Theme,
    egui::{
        Color32, CursorIcon, FontId, Galley, Mesh, PointerButton, Rect, Response, Role, Sense, Shape, Stroke, StrokeKind, Ui, WidgetInfo,
        emath::Numeric, pos2, vec2,
    },
    tooltip,
};

/// The height of the strip without its axis, and the narrowest it gets.
const HEIGHT: f32 = 40.0;
const NARROWEST: f32 = 60.0;
/// The size of the text of the axis, as a part of ordinary text.
const SMALL: f32 = 0.85;
/// The length of the marks of the axis, the space under them, and the least between two of their labels.
const MARK: f32 = 4.0;
const UNDER_MARK: f32 = 2.0;
const BETWEEN_LABELS: f32 = 10.0;
/// The room a mark and its label are given, about that of a date.
const LABEL_ROOM: f32 = 90.0;
/// The least height of a bar that stands for something, the space between two, and how wide they are at least to have it.
const LEAST_BAR: f32 = 1.0;
const GAP: f32 = 1.0;
const GAP_FROM: f32 = 4.0;
/// Room above the highest bar, as a part of the height.
const ABOVE: f32 = 0.08;
/// How far bars outside the range are from their colour to the background, and how much of the accent lies behind those inside.
const OUTSIDE: f32 = 0.6;
const BAND: f32 = 0.14;
/// The width of the lines at the ends of the range and of the line under the bars, and the least width of the range.
const EDGE: f32 = 2.0;
const HAIRLINE: f32 = 1.0;
const LEAST_BAND: f32 = 2.0;
/// How near the pointer must be to an end of the range to take hold of it. Inside a narrow range that is at most this part of it.
const GRAB: f32 = 6.0;
const GRAB_PART: f32 = 1.0 / 3.0;

/// How much happened when, as a thin strip of bars over all the time there is, or over all of a file or of memory. Dragging on it
/// chooses the range that other views show.
///
/// ```
/// # struct App { counts: Vec<u32>, recorded: viewr_ops::Span, shown: Option<viewr_ops::Span> }
/// # fn draw(ui: &mut viewr::egui::Ui, app: &mut App) {
/// use viewr_ops::{ActivityBar, Axis};
///
/// let bar = ActivityBar::new(app.recorded, app.counts.len(), |i| app.counts[i])
///     .axis(Axis::clock())
///     .range(&mut app.shown)
///     .show(ui);
/// if bar.changed() { /* the user chose another range */ }
/// # }
/// ```
///
/// Your app counts the events: the bars share the width equally, so one for each few points of the width is plenty. Where there are
/// more than pixels, the highest of those that share a pixel is drawn, so that a short burst never disappears.
///
/// # Choosing a range
///
/// Dragging chooses a range. The range itself can be dragged along, and its ends moved. A click beside it brings it there, and a
/// double-click shows everything again. Ctrl and the wheel, or two fingers, zoom. With the keyboard, the left and right arrows
/// move the range, plus and minus zoom, and Home shows everything.
///
/// # Data that keeps coming
///
/// The range belongs to your app, which can set it in every frame. The response is `changed` only when the user chose a range, so
/// that is when to stop following:
///
/// ```
/// # struct App { counts: Vec<u32>, recorded: viewr_ops::Span, shown: Option<viewr_ops::Span>, live: bool }
/// # fn draw(ui: &mut viewr::egui::Ui, app: &mut App, now: i128) {
/// # use viewr_ops::{ActivityBar, Axis, Span};
/// const FIVE_MINUTES: i128 = 5 * 60 * 1_000_000_000;
///
/// if app.live {
///     app.shown = Some(Span::new(now - FIVE_MINUTES, now));
/// }
/// let counts = &app.counts;
/// let bar = ActivityBar::new(app.recorded, counts.len(), |i| counts[i]).axis(Axis::clock()).range(&mut app.shown).show(ui);
/// if bar.changed() {
///     app.live = false;
/// }
/// # }
/// ```
#[must_use = "nothing is drawn without `show`"]
pub struct ActivityBar<'a> {
    whole: Span,
    count: usize,
    amount: Box<dyn Fn(usize) -> f64 + 'a>,
    axis: Axis<'a>,
    range: Option<&'a mut Option<Span>>,
    text: Option<Box<dyn Fn(usize) -> String + 'a>>,
    name: String,
    height: Option<f32>,
    over: Overrides,
}

view!(['a] ActivityBar<'a>);

impl<'a> ActivityBar<'a> {
    /// A strip over `whole`, with this many bars that share it equally. `amount` gives how much there is in each, by its place from 0.
    /// One that is below 0 or not a number counts as 0.
    pub fn new<N: Numeric>(whole: impl Into<Span>, count: usize, amount: impl Fn(usize) -> N + 'a) -> Self {
        Self {
            whole: whole.into(),
            count,
            amount: Box::new(move |i| {
                let amount = amount(i).to_f64();
                if amount > 0.0 { amount } else { 0.0 }
            }),
            axis: Axis::default(),
            range: None,
            text: None,
            name: String::new(),
            height: None,
            over: Overrides::default(),
        }
    }
    /// What the values are, such as [`Axis::clock`]. Without it, they are positions.
    pub fn axis(mut self, axis: Axis<'a>) -> Self {
        self.axis = axis;
        self
    }
    /// Lets the user choose a range, and shows the one chosen. `None` is everything. Without this, the strip only shows.
    pub fn range(mut self, range: &'a mut Option<Span>) -> Self {
        self.range = Some(range);
        self
    }
    /// What to say about a bar under the pointer, below its place, by its place from 0. Without it, that is its amount.
    pub fn text(mut self, text: impl Fn(usize) -> String + 'a) -> Self {
        self.text = Some(Box::new(text));
        self
    }
    /// What the strip shows, for screen readers.
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }
    /// The height in points, without the axis.
    pub fn height(mut self, height: f32) -> Self {
        self.height = usable(height);
        self
    }

    /// Draws the strip over the width there is. The response is `changed` when the user chose another range.
    pub fn show(mut self, ui: &mut Ui) -> Response {
        std::mem::take(&mut self.over).section(ui, |ui, t| self.draw(ui, t))
    }

    fn draw(mut self, ui: &mut Ui, t: &Arc<Theme>) -> Response {
        let font = FontId::new(t.text_size * SMALL, t.fonts.text.clone());
        let line = ui.fonts_mut(|f| f.row_height(&font));
        let below = (scaled(t, MARK + UNDER_MARK) + line).ceil();
        let height = self.height.unwrap_or_else(|| scaled(t, HEIGHT)).max(1.0);
        let width = usable(ui.available_width()).unwrap_or(0.0).max(scaled(t, NARROWEST));
        let sense = if self.range.is_some() { Sense::click_and_drag() } else { Sense::hover() };
        let (outer, mut r) = ui.allocate_exact_size(vec2(width, height + below), sense);
        // On whole pixels, so that bars of the same width look alike.
        let snap = |x: f32| ui.painter().round_to_pixel_center(x) - 0.5 / ui.pixels_per_point();
        let strip = Rect::from_min_max(pos2(snap(outer.left()), snap(outer.top())), pos2(snap(outer.right()), snap(outer.top() + height)));
        let scale = Scale { span: self.whole, left: strip.left(), right: strip.right() };

        if let Some(range) = &mut self.range
            && !self.whole.is_empty()
        {
            let to = choose(ui, &r, scale, **range, scaled(t, GRAB));
            if to != **range {
                **range = to;
                r.mark_changed();
            }
        }
        let range = self.range.as_ref().and_then(|range| **range);
        r.widget_info(|| {
            let shown = self.axis.describe(range.unwrap_or(self.whole));
            let said = if self.name.is_empty() { shown } else { format!("{}, {shown}", self.name) };
            WidgetInfo::labeled(Role::Slider, ui.is_enabled(), said)
        });
        if !ui.is_rect_visible(outer) {
            return r;
        }

        let columns = self.columns(strip, ui.pixels_per_point());
        self.bars(ui, t, scale, strip, &columns, band(range, self.whole));
        self.marks(ui, t, scale, strip, &font);
        if r.has_focus() {
            ui.painter().rect_stroke(strip, 0.0, Stroke::new(t.style.focus, t.palette.accent), StrokeKind::Outside);
        }
        if let Some(at) = r.hover_pos().filter(|at| strip.contains(*at) && !r.dragged())
            && let Some(column) = columns.get(((at.x - strip.left()) / strip.width() * columns.len() as f32) as usize)
        {
            let what = self.text.as_ref().map_or_else(|| amount(column.amount), |text| text(column.bar));
            let place = self.axis.describe(self.span(column.bar));
            // It belongs to the bar rather than to the whole strip.
            let mut here = r.clone();
            here.interact_rect = Rect::from_x_y_ranges(at.x..=at.x, strip.y_range());
            tooltip(ui, &here, format!("{place}\n{what}"));
        }
        r
    }

    /// The highest bar in each column: one column for each bar, or for each pixel when there are more bars than pixels.
    fn columns(&self, strip: Rect, pixels: f32) -> Vec<Column> {
        let count = self.count.min((strip.width() * pixels).round().max(1.0) as usize);
        let first = |column: usize| (column as u128 * self.count as u128 / count as u128) as usize;
        let highest = |column| {
            let bars = first(column)..first(column + 1);
            let all = bars.map(|bar| Column { bar, amount: (self.amount)(bar) });
            all.reduce(|a, b| if b.amount > a.amount { b } else { a }).unwrap_or_default()
        };
        (0..count).map(highest).collect()
    }

    /// Where a bar starts and ends.
    fn span(&self, bar: usize) -> Span {
        let (len, count) = (self.whole.len(), self.count.max(1) as u128);
        let at = |bar: usize| {
            let bar = bar as u128;
            self.whole.start().saturating_add_unsigned(len / count * bar + len % count * bar / count)
        };
        Span::new(at(bar), at(bar + 1))
    }

    fn bars(&self, ui: &Ui, t: &Theme, scale: Scale, strip: Rect, columns: &[Column], band: Option<Span>) {
        let (p, painter) = (&t.palette, ui.painter());
        let ends = band.map(|band| {
            let (from, to) = (scale.x(band.start()), scale.x(band.end()));
            (from, to.max(from + LEAST_BAND))
        });
        let within = |x: f32| x.clamp(strip.left(), strip.right());
        let behind = ends.map(|(from, to)| Rect::from_x_y_ranges(within(from)..=within(to), strip.y_range()));
        if let Some(behind) = behind {
            painter.rect_filled(behind, 0.0, p.accent.gamma_multiply(BAND));
        }

        let highest = columns.iter().map(|c| c.amount).filter(|a| a.is_finite()).fold(0.0, f64::max);
        let pixel = 1.0 / ui.pixels_per_point();
        let snap = |x: f32| (x / pixel).round() * pixel;
        let step = strip.width() / columns.len().max(1) as f32;
        let gap = if step >= GAP_FROM { snap(GAP).max(pixel) } else { 0.0 };
        let outside = p.accent.lerp_to_gamma(p.panel, OUTSIDE);
        let mut mesh = Mesh::default();
        let mut bar = |from: f32, to: f32, top: f32, color: Color32| {
            if to > from {
                mesh.add_colored_rect(Rect::from_min_max(pos2(from, top), pos2(to, strip.bottom())), color);
            }
        };
        for (i, column) in columns.iter().enumerate() {
            if column.amount == 0.0 {
                continue;
            }
            let part = if highest > 0.0 { (column.amount / highest).min(1.0) } else { 1.0 } as f32;
            let top = strip.bottom() - (part * strip.height() * (1.0 - ABOVE)).max(LEAST_BAR);
            let from = snap(strip.left() + i as f32 * step);
            let to = (snap(strip.left() + (i + 1) as f32 * step) - gap).max(from + pixel);
            // A bar that the range ends in is lit only as far as it goes.
            match behind {
                None => bar(from, to, snap(top), p.accent),
                Some(lit) => {
                    bar(from, to.min(lit.left()), snap(top), outside);
                    bar(from.max(lit.left()), to.min(lit.right()), snap(top), p.accent);
                    bar(from.max(lit.right()), to, snap(top), outside);
                }
            }
        }
        painter.add(Shape::mesh(mesh));
        painter.hline(strip.x_range(), strip.bottom(), Stroke::new(HAIRLINE, p.line));
        for x in ends.into_iter().flat_map(|(from, to)| [from, to]).filter(|x| strip.x_range().contains(*x)) {
            painter.vline(x.clamp(strip.left() + EDGE / 2.0, strip.right() - EDGE / 2.0), strip.y_range(), Stroke::new(EDGE, p.accent));
        }
    }

    /// The marks under the strip and their labels, with the date and zone of a clock before them.
    fn marks(&self, ui: &Ui, t: &Theme, scale: Scale, strip: Rect, font: &FontId) {
        if self.whole.is_empty() {
            return;
        }
        let (p, painter) = (&t.palette, ui.painter());
        let between = scaled(t, BETWEEN_LABELS);
        let most = (strip.width() / scaled(t, LABEL_ROOM)) as usize;
        let mark = scaled(t, MARK);
        let top = strip.bottom() + mark + scaled(t, UNDER_MARK);
        let lay = |text: String, color| painter.layout_no_wrap(text, font.clone(), color);
        let labels: Vec<_> = self
            .axis
            .ticks(self.whole, most)
            .into_iter()
            .map(|tick| {
                let (x, label) = (scale.x(tick.at), lay(tick.label, p.muted));
                let left = (x - label.size().x / 2.0).clamp(strip.left(), (strip.right() - label.size().x).max(strip.left()));
                (x, left, label, tick.dated)
            })
            .collect();
        let caption = |dated| self.axis.caption(self.whole, most, dated).map(|text| lay(text, p.text));
        let after = |caption: &Option<Arc<Galley>>| caption.as_ref().map_or(strip.left(), |c| strip.left() + c.size().x + between);
        // The date is said once: by the mark of a day that starts, or before the marks when none has room.
        let mut before = caption(true);
        if !labels.iter().any(|(_, left, _, dated)| *dated && *left >= after(&before)) {
            before = caption(false);
        }
        let mut free = after(&before);
        if let Some(caption) = before {
            painter.galley(pos2(strip.left(), top), caption, p.text);
        }
        for (x, left, label, _) in labels {
            painter.vline(x, strip.bottom()..=strip.bottom() + mark, Stroke::new(HAIRLINE, p.line));
            if left >= free {
                free = left + label.size().x + between;
                painter.galley(pos2(left, top), label, p.muted);
            }
        }
    }
}

/// What is drawn in one place: a bar, and how much it stands for.
#[derive(Debug, Clone, Copy, Default)]
struct Column {
    bar: usize,
    amount: f64,
}

/// The range as it is drawn. One that covers everything is not told from none.
fn band(range: Option<Span>, whole: Span) -> Option<Span> {
    range.filter(|range| !range.covers(whole))
}

/// An amount as it is said: whole, or with two digits after the point.
fn amount(v: f64) -> String {
    /// From here on, whole numbers are no longer exact.
    const EXACT: f64 = 9_007_199_254_740_992.0;
    if v == 0.0 {
        "0".to_owned()
    } else if v.fract() == 0.0 && v < EXACT {
        grouped(v as u128)
    } else if v < EXACT {
        format!("{v:.2}")
    } else {
        format!("{v:e}")
    }
}

/// What the pointer has taken hold of.
#[derive(Debug, Clone, Copy)]
enum Held {
    /// One end, with the other staying at this value.
    End(i128),
    /// The whole range, by a place this far from its start.
    Range(u128),
}

/// What lies under the pointer.
fn under(scale: Scale, band: Option<Span>, x: f32, grab: f32) -> Option<Held> {
    let band = band?;
    let (from, to) = (scale.x(band.start()), scale.x(band.end()));
    let inside = grab.min((to - from) * GRAB_PART);
    if (from - grab..from + inside).contains(&x) {
        Some(Held::End(band.end()))
    } else if (to - inside..to + grab).contains(&x) {
        Some(Held::End(band.start()))
    } else if (from..to).contains(&x) {
        Some(Held::Range(band.start().abs_diff(scale.value(x).max(band.start()))))
    } else {
        None
    }
}

/// The range after what the user did.
fn choose(ui: &Ui, r: &Response, scale: Scale, range: Option<Span>, grab: f32) -> Option<Span> {
    let (whole, id) = (scale.span, r.id.with("held"));
    let mut range = range;
    if r.drag_started_by(PointerButton::Primary)
        && let Some(from) = ui.input(|i| i.pointer.press_origin())
    {
        // Kept as values, so that data that moves on under the pointer changes nothing.
        let held = under(scale, band(range, whole), from.x, grab).unwrap_or(Held::End(scale.value(from.x)));
        ui.data_mut(|d| d.insert_temp(id, held));
    }
    let held: Option<Held> = ui.data(|d| d.get_temp(id));
    if let (Some(held), Some(at), true) = (held, r.interact_pointer_pos(), r.dragged_by(PointerButton::Primary)) {
        let at = scale.value(at.x);
        range = match (held, range) {
            // Never empty, also when the pointer comes back to where it started.
            (Held::End(other), _) => Some(Span::new(other, if at == other { at.saturating_add(1) } else { at })),
            (Held::Range(from), Some(range)) => zoom::moved(range, at.saturating_sub_unsigned(from), whole),
            (Held::Range(_), None) => None,
        };
    }
    if r.drag_stopped() {
        ui.data_mut(|d| d.remove::<Held>(id));
    }

    let clicked = r.clicked().then(|| r.interact_pointer_pos()).flatten();
    if clicked.is_some() {
        r.request_focus();
    }
    if r.double_clicked() {
        range = None;
    } else if let (Some(at), Some(chosen)) = (clicked, band(range, whole)) {
        let at = scale.value(at.x);
        if !chosen.contains(at) {
            range = zoom::moved(chosen, at.saturating_sub_unsigned(chosen.len() / 2), whole);
        }
    }

    let factor = zoom::pinch(ui, r);
    if factor != 1.0
        && let Some(at) = r.hover_pos()
    {
        range = zoom::zoomed(range.unwrap_or(whole), scale.value(at.x), factor, whole);
    }
    range = zoom::keys(ui, r, range, whole);

    let over = r.hover_pos().and_then(|at| under(scale, band(range, whole), at.x, grab));
    let cursor = match (held.filter(|_| r.dragged()), over) {
        (Some(Held::Range(_)), _) => CursorIcon::Grabbing,
        (Some(Held::End(_)), _) | (None, Some(Held::End(_))) => CursorIcon::ResizeHorizontal,
        (None, Some(Held::Range(_))) => CursorIcon::Grab,
        (None, None) => CursorIcon::Crosshair,
    };
    if r.hovered() || r.dragged() {
        ui.ctx().set_cursor_icon(cursor);
    }
    range
}
