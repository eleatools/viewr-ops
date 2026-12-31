//! Activity over time, in a strip to choose a range on.

use super::Overrides;
use crate::shared::{
    Axis, Controls, Ruler, Scale, Span,
    draw::{HAIRLINE, dense, free_width, tell, usable},
    grouped,
    menu::{Items, asked, menu},
    sizes::{Change, sizes},
    zoom,
};
use std::sync::Arc;
use viewr::{
    Theme,
    egui::{
        Color32, CursorIcon, Mesh, PointerButton, Pos2, Rect, Response, Role, Sense, Shape, Stroke, Ui, WidgetInfo, emath::Numeric, pos2,
        vec2,
    },
};

/// The height of the strip without its axis, comfortable and compact, and the narrowest it gets.
const HEIGHT: [f32; 2] = [40.0, 32.0];
const NARROWEST: f32 = 60.0;
/// The space between the strip and the line that shows it has the keyboard.
const FOCUS_ROOM: f32 = 3.0;
/// The least height of a bar that is not 0, and the least width of a bar to have a space beside it.
const LEAST_BAR: f32 = 1.0;
const GAP_FROM: f32 = 4.0;
/// Room above the highest bar, as a part of the height.
const ABOVE: f32 = 0.08;
/// How far bars outside the range fade into the background, and how much of the accent lies behind those inside.
const OUTSIDE: f32 = 0.6;
const BAND: f32 = 0.14;
/// The least width of the range.
const LEAST_BAND: f32 = 2.0;
/// The most of a narrow range in which the pointer takes hold of its end.
const GRAB_PART: f32 = 1.0 / 3.0;

/// An overview of activity over a whole recording, file or memory, as a thin strip of bars. Dragging on it chooses the range that other
/// views show.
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
/// Your app counts the events of each bar; one bar for every few points of width is plenty. Where bars share a pixel, the highest is
/// drawn, so a short burst never disappears. All bars are read in every frame, which takes a few milliseconds for a million.
///
/// # Choosing a range
///
/// Drag to choose a range, drag the range to move it or its ends to resize it, and double-click to show everything. A click beside the
/// range brings it there. Ctrl and the wheel, or two fingers, zoom.
///
/// Keys: left and right move the range, plus and minus zoom, Home shows everything.
///
/// # Data that keeps coming
///
/// Your app can set the range in every frame. The response is `changed` only when the user chose one, which is when to stop following:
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
    tooltip: Option<Box<dyn Fn(usize) -> String + 'a>>,
    menu: Option<Items<'a, Span>>,
    height: Option<f32>,
    controls: Controls,
    sizes: Change<'a, ActivityBarSizes>,
    over: Overrides,
}

view!(['a] ActivityBar<'a>, ActivityBarSizes);
controls!(['a] ActivityBar<'a>);

sizes! {
    /// The sizes of what an [`ActivityBar`] draws.
    ActivityBarSizes {
        /// The space between bars that are wide enough for one.
        gap: 1.0,
        /// The width of the lines at both ends of the range.
        edge: 2.0,
        /// How near the pointer must be to an end of the range to take hold of it.
        grab: 6.0,
    }
}

impl<'a> ActivityBar<'a> {
    /// A strip over `whole`, with this many bars of equal width. `amount` gives the amount of a bar by its index. One that is below 0 or
    /// not a number counts as 0.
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
            tooltip: None,
            menu: None,
            height: None,
            controls: Controls::default(),
            sizes: None,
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
    /// What the tooltip of a bar says below its time or position, by its index. By default, that is its amount.
    pub fn text(mut self, text: impl Fn(usize) -> String + 'a) -> Self {
        self.text = Some(Box::new(text));
        self
    }
    /// The whole tooltip of a bar, by its index, in place of its time or position and its amount. An empty one is not shown.
    pub fn tooltip<S: Into<String>>(mut self, tooltip: impl Fn(usize) -> S + 'a) -> Self {
        self.tooltip = Some(Box::new(move |i| tooltip(i).into()));
        self
    }
    /// A menu that opens when a bar is clicked with the secondary button. `items` is given what the bar covers.
    pub fn menu(mut self, items: impl FnMut(&mut Ui, &Span) + 'a) -> Self {
        self.menu = Some(Box::new(items));
        self
    }
    /// A name for screen readers.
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
        std::mem::take(&mut self.over).section(ui, |ui, t, _| self.draw(ui, t))
    }

    fn draw(mut self, ui: &mut Ui, t: &Arc<Theme>) -> Response {
        let below = Ruler::height(ui, t);
        let height = self.height.unwrap_or_else(|| dense(t, HEIGHT)).max(1.0);
        let width = free_width(ui, t.scaled(NARROWEST));
        let (s, c) = (ActivityBarSizes::of(t, self.sizes.take()), std::mem::take(&mut self.controls));
        let sense = match (&self.range, &self.menu) {
            (Some(_), _) => c.sense(true),
            (None, Some(_)) => Sense::CLICK,
            (None, None) => Sense::hover(),
        };
        let (outer, mut r) = ui.allocate_exact_size(vec2(width, height + below), sense);
        // On whole pixels, so that bars of the same width look alike.
        let snap = |x: f32| ui.painter().round_to_pixel_center(x) - 0.5 / ui.pixels_per_point();
        let strip = Rect::from_min_max(pos2(snap(outer.left()), snap(outer.top())), pos2(snap(outer.right()), snap(outer.top() + height)));
        let scale = Scale { span: self.whole, left: strip.left(), right: strip.right() };

        if let Some(range) = &mut self.range
            && !self.whole.is_empty()
        {
            let to = choose(ui, &c, &r, scale, **range, t.scaled(s.grab));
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
        self.bars(ui, t, &s, scale, strip, &columns, band(range, self.whole));
        Ruler::new(ui, t, &self.axis, scale).draw(ui, t, strip.bottom());
        if r.has_focus() {
            ui.painter().add(t.surface(strip.expand(FOCUS_ROOM), t.style.corner, Color32::TRANSPARENT, t.ring()));
        }
        let under = |at: Pos2| columns.get(((at.x - strip.left()) / strip.width() * columns.len() as f32) as usize);
        if let Some(at) = r.hover_pos().filter(|at| strip.contains(*at) && !r.dragged())
            && let Some(column) = under(at)
        {
            let said = self.tooltip.as_ref().map_or_else(
                || {
                    let what = self.text.as_ref().map_or_else(|| amount(column.amount), |text| text(column.bar));
                    format!("{}\n{what}", self.axis.describe(self.span(column.bar)))
                },
                |tooltip| tooltip(column.bar),
            );
            // It belongs to the bar rather than to the whole strip.
            let mut here = r.clone();
            here.interact_rect = Rect::from_x_y_ranges(at.x..=at.x, strip.y_range());
            tell(ui, &here, &said);
        }
        let bar = asked(&r, &self.menu).filter(|at| strip.contains(*at)).and_then(under).map(|column| self.span(column.bar));
        let mut items = self.menu.take();
        menu(ui, &r, bar, |bar| self.whole.covers(*bar), &mut items);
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

    #[expect(clippy::too_many_arguments)]
    fn bars(&self, ui: &Ui, t: &Theme, s: &ActivityBarSizes, scale: Scale, strip: Rect, columns: &[Column], band: Option<Span>) {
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
        let gap = if step >= GAP_FROM && s.gap > 0.0 { snap(s.gap).max(pixel) } else { 0.0 };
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
            // Never wider than the strip, where there would be no place for it.
            let half = (s.edge / 2.0).min(strip.width() / 2.0);
            painter.vline(x.max(strip.left() + half).min(strip.right() - half), strip.y_range(), Stroke::new(2.0 * half, p.accent));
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
fn choose(ui: &Ui, c: &Controls, r: &Response, scale: Scale, range: Option<Span>, grab: f32) -> Option<Span> {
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
        c.focus(r);
    }
    if c.double_clicked(r) {
        range = None;
    } else if let (Some(at), Some(chosen)) = (clicked, band(range, whole)) {
        let at = scale.value(at.x);
        if !chosen.contains(at) {
            range = zoom::moved(chosen, at.saturating_sub_unsigned(chosen.len() / 2), whole);
        }
    }

    let factor = zoom::pinch(ui, c, r);
    if factor != 1.0
        && let Some(at) = r.hover_pos()
    {
        range = zoom::zoomed(range.unwrap_or(whole), scale.value(at.x), factor, whole);
    }
    range = zoom::keys(ui, c, r, range, whole, false);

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
