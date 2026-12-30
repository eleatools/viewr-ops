//! Amounts in rows and columns, as colours.

use super::{Overrides, ViewResponse};
use crate::shared::{
    DataColors,
    draw::{HAIRLINE, ROUNDEST, one_line, ring, row_height, scaled, small_font, text_at, usable},
    number, readable_on,
    scroll::{self, Extent},
};
use std::sync::Arc;
use viewr::{
    Theme,
    egui::{
        Color32, EventFilter, Id, Key, Mesh, Modifiers, Rect, Role, Sense, Shape, Stroke, Ui, UiBuilder, UiKind, WidgetInfo,
        emath::Numeric, epaint::TextShape, pos2, vec2,
    },
    tooltip,
};

/// The size of a cell: as wide as there is room for, between these, and this high.
const NARROWEST: f32 = 16.0;
const WIDEST: f32 = 72.0;
const HIGH: f32 = 24.0;
/// The space between cells, and beside the names.
const GAP: f32 = 2.0;
const BESIDE: f32 = 8.0;
/// The most of the width that the names of rows take, and the most height of the names of columns when they are turned.
const NAMES: f32 = 0.3;
const TURNED: f32 = 96.0;
/// The size of the scale of colours below, and in how many steps it is drawn.
const SCALE: viewr::egui::Vec2 = vec2(120.0, 8.0);
const STEPS: usize = 24;
/// The most height without anything that says otherwise, in rows.
const ROWS: f32 = 16.0;
const CHOSEN: f32 = 2.0;

type Name<'a> = Box<dyn Fn(usize) -> String + 'a>;

/// How much there is of something for each row and column, such as failed logins by day and hour, or traffic between hosts.
///
/// ```
/// # struct App { failed: Vec<[u32; 24]>, days: Vec<String>, chosen: Option<(usize, usize)> }
/// # fn draw(ui: &mut viewr::egui::Ui, app: &mut App) {
/// use viewr_ops::Matrix;
///
/// let (failed, days) = (&app.failed, &app.days);
/// Matrix::new(days.len(), 24, |day, hour| failed[day][hour])
///     .rows(|day| &days[day])
///     .columns(|hour| format!("{hour:02}"))
///     .select(&mut app.chosen)
///     .show(ui);
/// # }
/// ```
///
/// The more there is, the more a cell stands out. The amounts are written in the cells where they fit, and always shown under the pointer.
/// An amount that is not a number leaves its cell empty: nothing is known there, which is not the same as 0.
///
/// # Keys
///
/// The arrows choose the next cell, and Enter opens it.
#[must_use = "nothing is drawn without `show`"]
pub struct Matrix<'a> {
    count: (usize, usize),
    amount: Box<dyn Fn(usize, usize) -> f64 + 'a>,
    rows: Name<'a>,
    columns: Name<'a>,
    between: Option<(f64, f64)>,
    values: Option<Box<dyn Fn(f64) -> String + 'a>>,
    selected: Option<&'a mut Option<(usize, usize)>>,
    height: Option<f32>,
    empty: String,
    name: String,
    over: Overrides,
}

view!(id ['a] Matrix<'a>);

/// Where the cells are.
struct Layout {
    body: Rect,
    cell: viewr::egui::Vec2,
    /// How far it is scrolled, in rows and columns.
    top: f64,
    left: f64,
}

impl Layout {
    fn rect(&self, (row, column): (usize, usize)) -> Rect {
        let x = self.body.left() + ((column as f64 - self.left) * f64::from(self.cell.x)) as f32;
        let y = self.body.top() + ((row as f64 - self.top) * f64::from(self.cell.y)) as f32;
        Rect::from_min_size(pos2(x, y), self.cell)
    }
    /// The first and the last row or column that can be seen, of so many.
    fn seen(from: f64, room: f32, one: f32, count: usize) -> std::ops::Range<usize> {
        from as usize..count.min((from + f64::from(room / one)).ceil() as usize)
    }
}

impl<'a> Matrix<'a> {
    /// So many rows and columns. `amount` gives how much there is, by the place of the row and that of the column, both from 0.
    pub fn new<N: Numeric>(rows: usize, columns: usize, amount: impl Fn(usize, usize) -> N + 'a) -> Self {
        Self {
            count: (rows, columns),
            amount: Box::new(move |row, column| amount(row, column).to_f64()),
            rows: Box::new(|_| String::new()),
            columns: Box::new(|_| String::new()),
            between: None,
            values: None,
            selected: None,
            height: None,
            empty: String::new(),
            name: String::new(),
            over: Overrides::default(),
        }
    }
    /// The names of the rows.
    pub fn rows<S: Into<String>>(mut self, name: impl Fn(usize) -> S + 'a) -> Self {
        self.rows = Box::new(move |row| name(row).into());
        self
    }
    /// The names of the columns. When one is wider than its column, they are turned.
    pub fn columns<S: Into<String>>(mut self, name: impl Fn(usize) -> S + 'a) -> Self {
        self.columns = Box::new(move |column| name(column).into());
        self
    }
    /// The amounts with the faintest and the strongest colour. Without it, those are 0, or the least when that is below 0, and the most. To
    /// know these, every cell is looked at in every frame, so give them for one with a million cells.
    pub fn between(mut self, low: f64, high: f64) -> Self {
        self.between = Some((low, high));
        self
    }
    /// How amounts are written, such as with a unit.
    pub fn values(mut self, write: impl Fn(f64) -> String + 'a) -> Self {
        self.values = Some(Box::new(write));
        self
    }
    /// Lets the user choose a cell. Your app keeps the places of its row and its column.
    pub fn select(mut self, selected: &'a mut Option<(usize, usize)>) -> Self {
        self.selected = Some(selected);
        self
    }
    /// The most height it takes, with its names. Without it, that is the height there is, or sixteen rows inside something that scrolls
    /// already.
    pub fn height(mut self, height: f32) -> Self {
        self.height = usable(height);
        self
    }
    /// What to say when there are no cells.
    pub fn empty(mut self, text: impl Into<String>) -> Self {
        self.empty = text.into();
        self
    }
    /// What it shows, for screen readers.
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    /// Draws the matrix over the width there is.
    pub fn show(mut self, ui: &mut Ui) -> ViewResponse<(usize, usize)> {
        std::mem::take(&mut self.over).section(ui, |ui, t, id| self.draw(ui, t, id))
    }

    /// The least and the most, never the same.
    fn ends(&self) -> (f64, f64) {
        let (rows, columns) = self.count;
        let ends = self.between.filter(|(a, b)| a.is_finite() && b.is_finite()).unwrap_or_else(|| {
            let all = (0..rows).flat_map(|row| (0..columns).map(move |column| (row, column)));
            let amounts = all.map(|(row, column)| (self.amount)(row, column)).filter(|v| v.is_finite());
            amounts.fold((0.0, 0.0), |(low, high), v| (low.min(v), high.max(v)))
        });
        if ends.0 == ends.1 { (ends.0, ends.0 + 1.0) } else { (ends.0.min(ends.1), ends.0.max(ends.1)) }
    }

    /// How far an amount is from the least to the most.
    fn part(amount: f64, (low, high): (f64, f64)) -> f32 {
        // Halved, as the difference between the largest numbers is no number.
        ((amount / 2.0 - low / 2.0) / (high / 2.0 - low / 2.0)).clamp(0.0, 1.0) as f32
    }

    fn write(&self, amount: f64, ends: (f64, f64)) -> String {
        /// Amounts that are not whole are written to a hundredth of the difference between the least and the most.
        const EXACT: f64 = 100.0;
        self.values.as_ref().map_or_else(
            || {
                let step = if amount.fract() == 0.0 { 1.0 } else { 10_f64.powf(((ends.1 / EXACT - ends.0 / EXACT).log10()).floor()) };
                number(amount, step)
            },
            |write| write(amount),
        )
    }

    fn draw(mut self, ui: &mut Ui, t: &Arc<Theme>, id: Id) -> ViewResponse<(usize, usize)> {
        let mut out = ViewResponse { selected: false, opened: None };
        let (p, small, line) = (&t.palette, small_font(t), row_height(ui, &small_font(t)));
        let (rows, columns) = self.count;
        let none = rows == 0 || columns == 0;
        let high = scaled(t, HIGH).max(line + GAP).round();
        let width = usable(ui.available_width()).unwrap_or(0.0).max(scaled(t, NARROWEST));
        let scrolls = ui.stack().iter().any(|s| s.kind() == Some(UiKind::ScrollArea));
        let room = if scrolls { None } else { usable(ui.available_height()) };
        let beside = scaled(t, BESIDE);

        // The names that can be seen are measured, and those of a million rows are not.
        const MEASURED: usize = 200;
        let widest = |names: &Name<'_>, count: usize, most: f32| {
            let one = |i| one_line(ui, &names(i), small.clone(), p.muted, most).size().x;
            (0..count.min(MEASURED)).map(one).fold(0.0, f32::max)
        };
        let names = widest(&self.rows, rows, width * NAMES);
        let names = if names > 0.0 { (names + beside).ceil() } else { 0.0 };
        let free = width - names;
        let wide = |free: f32| (free / columns.max(1) as f32).clamp(scaled(t, NARROWEST), scaled(t, WIDEST));
        let long = widest(&self.columns, columns, scaled(t, TURNED));
        let turned = long + 2.0 * GAP > wide(free);
        let head = if long == 0.0 { 0.0 } else { (if turned { long } else { line } + beside / 2.0).ceil() };
        let foot = line + beside;

        let bar = scroll::room(t);
        let across = wide(free) * columns as f32 > free + 0.5;
        let below = if across { bar } else { 0.0 };
        let around = head + below + foot;
        let most = self.height.or(room).unwrap_or(ROWS * high + around).max(high + around);
        let height = (rows.max(1) as f64 * f64::from(high)).min(f64::from(most - around)) as f32;
        let down = rows as f64 * f64::from(high) > f64::from(height) + 0.5;
        let beyond = if down { bar } else { 0.0 };
        let cell = vec2(wide(free - beyond), high);
        let (_, outer) = ui.allocate_space(vec2(width, height + around));
        let cells = vec2((cell.x * columns as f32).min(free - beyond), height);
        let mut l = Layout { body: Rect::from_min_size(outer.min + vec2(names, head), cells), cell, top: 0.0, left: 0.0 };
        let r = ui.interact(l.body, id, Sense::click());

        (l.top, l.left) = ui.data(|d| d.get_temp(id.with("at"))).unwrap_or_default();
        let vertical = Extent { all: rows as f64, seen: f64::from(height / high), unit: high };
        let horizontal = Extent { all: columns as f64, seen: f64::from(l.body.width() / cell.x), unit: cell.x };
        let view = outer.with_max_y(l.body.bottom());
        if down {
            let bar = Rect::from_min_size(l.body.right_top(), vec2(bar, height));
            scroll::scroll(ui, t, id, (view, bar), vertical, &mut l.top);
        } else {
            l.top = 0.0;
        }
        if across {
            let bar = Rect::from_min_size(l.body.left_bottom(), vec2(l.body.width(), bar));
            scroll::scroll(ui, t, id, (view, bar), horizontal, &mut l.left);
        } else {
            l.left = 0.0;
        }

        let mut chosen = self.selected.as_ref().and_then(|s| **s).filter(|(row, column)| *row < rows && *column < columns);
        let known = id.with("known");
        let mut show = chosen != ui.data(|d| d.get_temp(known)).unwrap_or_default();
        if r.has_focus() && !none {
            let filter = EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() };
            ui.memory_mut(|m| m.set_focus_lock_filter(id, filter));
            let (x, y, enter) = ui.input_mut(|i| {
                let mut count = |key| i.count_and_consume_key(Modifiers::NONE, key) as isize;
                let steps = (count(Key::ArrowRight) - count(Key::ArrowLeft), count(Key::ArrowDown) - count(Key::ArrowUp));
                (steps.0, steps.1, count(Key::Enter) > 0)
            });
            if (x, y) != (0, 0) && self.selected.is_some() {
                let step = |at: usize, by: isize, count: usize| at.saturating_add_signed(by).min(count - 1);
                chosen = Some(chosen.map_or((l.top.ceil() as usize, l.left.ceil() as usize), |(row, column)| {
                    (step(row, y, rows), step(column, x, columns))
                }));
                out.selected |= self.choose(chosen);
                show = true;
            }
            if enter {
                out.opened = chosen;
            }
        }
        if let (Some((row, column)), true) = (chosen, show) {
            scroll::reveal(&mut l.top, vertical, row as f64, row as f64 + 1.0);
            scroll::reveal(&mut l.left, horizontal, column as f64, column as f64 + 1.0);
        }

        let under = |at: viewr::egui::Pos2| {
            let row = l.top + f64::from((at.y - l.body.top()) / cell.y);
            let column = l.left + f64::from((at.x - l.body.left()) / cell.x);
            let inside = row >= 0.0 && column >= 0.0 && row < rows as f64 && column < columns as f64;
            inside.then_some((row as usize, column as usize))
        };
        // egui also takes Enter for a click, but that has no place.
        if let Some(at) = r.interact_pointer_pos().filter(|_| r.clicked()) {
            r.request_focus();
            let at = under(at);
            if self.selected.is_some() {
                chosen = at;
                out.selected |= self.choose(at);
            }
            if r.double_clicked() {
                out.opened = at;
            }
        }
        ui.data_mut(|d| {
            d.insert_temp(known, chosen);
            d.insert_temp(id.with("at"), (l.top, l.left));
        });
        let ends = self.ends();
        let say = |(row, column): (usize, usize)| {
            let amount = (self.amount)(row, column);
            let amount = if amount.is_finite() { self.write(amount, ends) } else { "–".to_owned() };
            let names = [(self.rows)(row), (self.columns)(column)];
            let names: Vec<_> = names.into_iter().filter(|name| !name.is_empty()).collect();
            format!("{}\n{amount}", names.join(", "))
        };
        r.widget_info(|| {
            let said = chosen.map(say).unwrap_or_default();
            WidgetInfo::labeled(Role::Table, ui.is_enabled(), format!("{} {said}", self.name))
        });
        if !ui.is_rect_visible(outer) {
            return out;
        }
        if none {
            let text = one_line(ui, &self.empty, t.text_font(), p.muted, width);
            ui.painter().galley(outer.center() - text.size() / 2.0, text, p.muted);
            return out;
        }

        let hovered = r.hover_pos().and_then(under);
        let lit = hovered.or(chosen);
        self.names(ui, t, &l, outer, lit, turned);
        self.cells(ui, t, &l, ends, chosen);
        self.scale(ui, t, pos2(l.body.right(), outer.bottom() - line / 2.0), ends, l.body.width());
        if r.has_focus() && chosen.is_none() {
            ui.painter().add(t.surface(l.body, t.style.corner.min(ROUNDEST), Color32::TRANSPARENT, ring(t)));
        }
        if let Some(at) = hovered {
            let mut here = r.clone();
            here.interact_rect = l.rect(at).intersect(l.body);
            tooltip(ui, &here, say(at));
        }
        out
    }

    fn choose(&mut self, at: Option<(usize, usize)>) -> bool {
        let Some(selected) = &mut self.selected else { return false };
        let other = **selected != at;
        **selected = at;
        other
    }

    fn names(&self, ui: &mut Ui, t: &Theme, l: &Layout, outer: Rect, lit: Option<(usize, usize)>, turned: bool) {
        let (p, small, line) = (&t.palette, small_font(t), row_height(ui, &small_font(t)));
        let color = |lit: bool| if lit { p.text } else { p.muted };
        let beside = scaled(t, BESIDE);
        let mut side = ui.new_child(UiBuilder::new().max_rect(outer));
        side.shrink_clip_rect(Rect::from_x_y_ranges(outer.left()..=l.body.left(), l.body.y_range()));
        for row in Layout::seen(l.top, l.body.height(), l.cell.y, self.count.0) {
            let at = pos2(outer.left(), l.rect((row, 0)).center().y);
            let width = l.body.left() - outer.left() - beside;
            text_at(&side, at, &(self.rows)(row), small.clone(), color(lit.is_some_and(|l| l.0 == row)), width);
        }
        let mut above = ui.new_child(UiBuilder::new().max_rect(outer));
        above.shrink_clip_rect(Rect::from_x_y_ranges(l.body.x_range(), outer.top()..=l.body.top()));
        // When even turned names are wider than their columns, only some are shown.
        let every = if turned { (line / l.cell.x).ceil().max(1.0) as usize } else { 1 };
        let bottom = l.body.top() - beside / 2.0;
        for column in Layout::seen(l.left, l.body.width(), l.cell.x, self.count.1) {
            let is_lit = lit.is_some_and(|l| l.1 == column);
            if column % every != 0 {
                continue;
            }
            let (middle, color) = (l.rect((0, column)).center().x, color(is_lit));
            let most = if turned { scaled(t, TURNED) } else { l.cell.x };
            let text = one_line(&above, &(self.columns)(column), small.clone(), color, most);
            if turned {
                let shape = TextShape::new(pos2(middle - text.size().y / 2.0, bottom), text, color);
                above.painter().add(shape.with_angle(-std::f32::consts::FRAC_PI_2));
            } else {
                above.painter().galley(pos2(middle - text.size().x / 2.0, bottom - text.size().y), text, color);
            }
        }
    }

    fn cells(&self, ui: &mut Ui, t: &Theme, l: &Layout, ends: (f64, f64), chosen: Option<(usize, usize)>) {
        let (p, small, colors) = (&t.palette, small_font(t), DataColors::new(t));
        let mut inside = ui.new_child(UiBuilder::new().max_rect(l.body));
        inside.shrink_clip_rect(l.body);
        let painter = inside.painter();
        let mut texts = Vec::new();
        let mut mesh = Mesh::default();
        let columns = Layout::seen(l.left, l.body.width(), l.cell.x, self.count.1);
        for row in Layout::seen(l.top, l.body.height(), l.cell.y, self.count.0) {
            for column in columns.clone() {
                let rect = l.rect((row, column)).shrink(GAP / 2.0);
                let amount = (self.amount)(row, column);
                if !amount.is_finite() {
                    // Only its outline: nothing is known.
                    painter.rect_stroke(rect, 0.0, Stroke::new(HAIRLINE, p.line), viewr::egui::StrokeKind::Inside);
                    continue;
                }
                let color = colors.heat(Self::part(amount, ends));
                mesh.add_colored_rect(rect, color);
                let on = readable_on(p, color);
                texts.push((rect, painter.layout_no_wrap(self.write(amount, ends), small.clone(), on), on));
            }
        }
        painter.add(Shape::mesh(mesh));
        // Written in all of them or in none, as a cell without an amount would look as if there was none.
        if texts.iter().all(|(rect, text, _)| text.size().x + 2.0 * GAP <= rect.width()) {
            for (rect, text, color) in texts {
                painter.galley(rect.center() - text.size() / 2.0, text, color);
            }
        }
        if let Some(at) = chosen {
            let rect = l.rect(at).shrink(CHOSEN / 2.0);
            painter.rect_stroke(rect, 0.0, Stroke::new(CHOSEN, p.text), viewr::egui::StrokeKind::Middle);
        }
    }

    /// The colours from the least to the most, which end here.
    fn scale(&self, ui: &Ui, t: &Theme, right: viewr::egui::Pos2, ends: (f64, f64), room: f32) {
        let (p, small, colors) = (&t.palette, small_font(t), DataColors::new(t));
        let size = SCALE * scaled(t, 1.0);
        let beside = scaled(t, BESIDE) / 2.0;
        let [low, high] = [ends.0, ends.1].map(|v| one_line(ui, &self.write(v, ends), small.clone(), p.muted, room / 3.0));
        if low.size().x + high.size().x + size.x + 2.0 * beside > room {
            return;
        }
        let at = pos2(right.x - high.size().x, right.y - high.size().y / 2.0);
        ui.painter().galley(at, high, p.muted);
        let bar = Rect::from_min_size(pos2(at.x - beside - size.x, right.y - size.y / 2.0), size);
        let mut mesh = Mesh::default();
        for i in 0..STEPS {
            let x = |i: usize| bar.left() + bar.width() * i as f32 / STEPS as f32;
            mesh.add_colored_rect(Rect::from_x_y_ranges(x(i)..=x(i + 1), bar.y_range()), colors.heat(i as f32 / (STEPS - 1) as f32));
        }
        ui.painter().add(Shape::mesh(mesh));
        ui.painter().galley(pos2(bar.left() - beside - low.size().x, at.y), low, p.muted);
    }
}
