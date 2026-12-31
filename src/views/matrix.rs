//! A heat map.

use super::{Overrides, ViewResponse};
use crate::shared::{
    DataColors, choose,
    controls::{Controls, pressed, steps},
    draw::{self, HAIRLINE, free_height, free_width, inside, one_line, row_height, small_font, tell, text_at, usable},
    menu::{Items, asked, menu},
    number, readable_on,
    scroll::{self, Extent},
    sizes::{Change, sizes},
};
use std::sync::Arc;
use viewr::{
    Theme,
    egui::{Color32, Id, Mesh, Rect, Role, Shape, Stroke, Ui, WidgetInfo, emath::Numeric, epaint::TextShape, pos2, vec2},
};

/// No cell is narrower than this, or there would be more of them on a screen than can be drawn in time.
const LEAST: f32 = 4.0;
/// In how many steps the scale of colours is drawn.
const STEPS: usize = 24;
/// The most height without anything that says otherwise, in rows.
const ROWS: f32 = 16.0;

type Name<'a> = Box<dyn Fn(usize) -> String + 'a>;

/// A heat map of amounts by row and column, such as failed logins by day and hour, or traffic between hosts.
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
/// The larger the amount, the more its cell stands out. Amounts are written in the cells where they fit, and always in the tooltip. One
/// that is not a number leaves its cell empty, for what is not known.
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
    color: Option<Box<dyn Fn(f64) -> Option<Color32> + 'a>>,
    tooltip: Option<Box<dyn Fn(usize, usize) -> String + 'a>>,
    menu: Option<Items<'a, (usize, usize)>>,
    height: Option<f32>,
    empty: String,
    name: String,
    controls: Controls,
    sizes: Change<'a, MatrixSizes>,
    over: Overrides,
}

view!(id ['a] Matrix<'a>, MatrixSizes);
controls!(['a] Matrix<'a>);

sizes! {
    /// The sizes of what a [`Matrix`] draws.
    MatrixSizes {
        /// The narrowest that a cell gets, 4 at least. The cells share the width there is.
        narrowest: 16.0,
        /// The widest that a cell gets.
        widest: 72.0,
        /// The height of a cell, which is at least that of its text.
        cell_height: 24.0 / 19.0,
        /// The space between cells.
        gap: 2.0,
        /// The space beside the names.
        beside: 8.0,
        /// The most that the names of the rows take, as a part of the width.
        names: 0.3,
        /// The most height that the names of the columns take when they are turned.
        turned: 96.0,
        /// The width of the scale of colours below.
        scale_width: 120.0,
        /// The height of the scale of colours below.
        scale_height: 8.0,
        /// The width of the line around the chosen cell.
        chosen: 2.0,
    }
}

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
    /// So many rows and columns. `amount` gives the amount of a cell by the indices of its row and column.
    pub fn new<N: Numeric>(rows: usize, columns: usize, amount: impl Fn(usize, usize) -> N + 'a) -> Self {
        Self {
            count: (rows, columns),
            amount: Box::new(move |row, column| amount(row, column).to_f64()),
            rows: Box::new(|_| String::new()),
            columns: Box::new(|_| String::new()),
            between: None,
            values: None,
            selected: None,
            color: None,
            tooltip: None,
            menu: None,
            height: None,
            empty: String::new(),
            name: String::new(),
            controls: Controls::default(),
            sizes: None,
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
    /// The amounts with the faintest and the strongest colour. By default, from 0, or the least when that is below 0, to the most. Finding
    /// those reads every cell in every frame, so set this for very large matrices.
    pub fn between(mut self, low: f64, high: f64) -> Self {
        self.between = Some((low, high));
        self
    }
    /// How amounts are written, such as with a unit.
    pub fn values(mut self, write: impl Fn(f64) -> String + 'a) -> Self {
        self.values = Some(Box::new(write));
        self
    }
    /// Lets the user choose a cell. Your app keeps the indices of its row and column.
    pub fn select(mut self, selected: &'a mut Option<(usize, usize)>) -> Self {
        self.selected = Some(selected);
        self
    }
    /// The colour of an amount. `None` is the one it has without this, which goes from the background to the accent of the theme.
    pub fn color(mut self, color: impl Fn(f64) -> Option<Color32> + 'a) -> Self {
        self.color = Some(Box::new(color));
        self
    }
    /// The whole tooltip of a cell, by the indices of its row and column, in place of its names and amount. An empty one is not shown.
    pub fn tooltip<S: Into<String>>(mut self, tooltip: impl Fn(usize, usize) -> S + 'a) -> Self {
        self.tooltip = Some(Box::new(move |row, column| tooltip(row, column).into()));
        self
    }
    /// A menu that opens when a cell is clicked with the secondary button, which chooses it too. `items` is given the indices of its row
    /// and column.
    pub fn menu(mut self, items: impl FnMut(&mut Ui, &(usize, usize)) + 'a) -> Self {
        self.menu = Some(Box::new(items));
        self
    }
    /// The most height, names included. By default, it fits what is there, or sixteen rows inside a scroll area.
    pub fn height(mut self, height: f32) -> Self {
        self.height = usable(height);
        self
    }
    /// What to say when there are no cells.
    pub fn empty(mut self, text: impl Into<String>) -> Self {
        self.empty = text.into();
        self
    }
    /// A name for screen readers.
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

    fn heat(&self, colors: &DataColors, amount: f64, ends: (f64, f64)) -> Color32 {
        self.color.as_ref().and_then(|color| color(amount)).unwrap_or_else(|| colors.heat(Self::part(amount, ends)))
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
        let (s, c) = (MatrixSizes::of(t, self.sizes.take()), std::mem::take(&mut self.controls));
        let (p, small, line) = (&t.palette, small_font(t), row_height(ui, &small_font(t)));
        let (rows, columns) = self.count;
        let none = rows == 0 || columns == 0;
        let high = t.scaled(s.cell_height).max(line + s.gap).round();
        let narrowest = t.scaled(s.narrowest.max(LEAST));
        let width = free_width(ui, narrowest);
        let beside = t.scaled(s.beside);

        // Only the first names and those in view are measured, as there can be a million.
        const MEASURED: usize = 300;
        let (top, left): (f64, f64) = ui.data(|d| d.get_temp(id.with("at"))).unwrap_or_default();
        let widest = |names: &Name<'_>, count: usize, from: f64, most: f32| {
            let one = |i| one_line(ui, &names(i), small.clone(), p.muted, most).size().x;
            let from = (from as usize).clamp(MEASURED.min(count), count);
            (0..MEASURED.min(count)).chain(from..count.min(from + MEASURED)).map(one).fold(0.0, f32::max)
        };
        let names = widest(&self.rows, rows, top, width * s.names.min(1.0));
        let names = if names > 0.0 { (names + beside).ceil() } else { 0.0 };
        let free = width - names;
        let wide = |free: f32| (free / columns.max(1) as f32).clamp(narrowest, t.scaled(s.widest).max(narrowest));
        let long = widest(&self.columns, columns, left, t.scaled(s.turned));
        let turned = long + 2.0 * s.gap > wide(free);
        let head = if long == 0.0 { 0.0 } else { (if turned { long } else { line } + beside / 2.0).ceil() };
        let foot = line + beside;

        let bar = scroll::room(ui);
        let across = wide(free) * columns as f32 > free + 0.5;
        let below = if across { bar } else { 0.0 };
        let around = head + below + foot;
        let most = self.height.or_else(|| free_height(ui)).unwrap_or(ROWS * high + around).max(high + around);
        let height = (rows.max(1) as f64 * f64::from(high)).min(f64::from(most - around)) as f32;
        let down = rows as f64 * f64::from(high) > f64::from(height) + 0.5;
        let beyond = if down { bar } else { 0.0 };
        let cell = vec2(wide(free - beyond), high);
        let (_, outer) = ui.allocate_space(vec2(width, height + around));
        let cells = vec2((cell.x * columns as f32).min(free - beyond), height);
        let mut l = Layout { body: Rect::from_min_size(outer.min + vec2(names, head), cells), cell, top, left };
        let r = ui.interact(l.body, id, c.sense(false));

        let vertical = Extent { all: rows as f64, seen: f64::from(height / high), unit: high };
        let horizontal = Extent { all: columns as f64, seen: f64::from(l.body.width() / cell.x), unit: cell.x };
        let view = outer.with_max_y(l.body.bottom());
        if down {
            let bar = Rect::from_min_size(l.body.right_top(), vec2(bar, height));
            scroll::scroll(ui, id, scroll::DOWN, (view, bar), vertical, &mut l.top);
        } else {
            l.top = 0.0;
        }
        if across {
            let bar = Rect::from_min_size(l.body.left_bottom(), vec2(l.body.width(), bar));
            scroll::scroll(ui, id, scroll::ACROSS, (view, bar), horizontal, &mut l.left);
        } else {
            l.left = 0.0;
        }

        let mut chosen = self.selected.as_ref().and_then(|s| **s).filter(|(row, column)| *row < rows && *column < columns);
        let known = id.with("known");
        let mut show = chosen != ui.data(|d| d.get_temp(known)).unwrap_or_default();
        if c.focused(ui, &r, true, true) && !none {
            let (x, y, enter) =
                ui.input_mut(|i| (steps(i, &c.right, &c.left) as isize, steps(i, &c.down, &c.up) as isize, pressed(i, &c.open) > 0));
            if (x, y) != (0, 0) && self.selected.is_some() {
                let step = |at: usize, by: isize, count: usize| at.saturating_add_signed(by).min(count - 1);
                chosen = Some(chosen.map_or((l.top.ceil() as usize, l.left.ceil() as usize), |(row, column)| {
                    (step(row, y, rows), step(column, x, columns))
                }));
                out.selected |= choose(chosen, &mut self.selected);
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
            c.focus(&r);
            let at = under(at);
            if self.selected.is_some() {
                chosen = at;
                out.selected |= choose(at, &mut self.selected);
            }
            if c.double_clicked(&r) {
                out.opened = at;
            }
        }
        let menu_at = asked(&r, &self.menu).and_then(under);
        if menu_at.is_some() {
            c.focus(&r);
            if self.selected.is_some() {
                chosen = menu_at;
                out.selected |= choose(menu_at, &mut self.selected);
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
            draw::nothing(ui, t, outer, &self.empty);
            return out;
        }

        let hovered = r.hover_pos().and_then(under);
        let lit = hovered.or(chosen);
        self.names(ui, t, &s, &l, outer, lit, turned);
        self.cells(ui, t, &s, &l, ends, chosen);
        self.scale(ui, t, &s, pos2(l.body.right(), outer.bottom() - line / 2.0), ends, l.body.width());
        draw::focus(ui, t, &r, l.body);
        if let Some(at) = hovered {
            let mut here = r.clone();
            here.interact_rect = l.rect(at).intersect(l.body);
            tell(ui, &here, &self.tooltip.as_ref().map_or_else(|| say(at), |tooltip| tooltip(at.0, at.1)));
        }
        menu(ui, &r, menu_at, |(row, column)| *row < rows && *column < columns, &mut self.menu);
        out
    }

    #[expect(clippy::too_many_arguments)]
    fn names(&self, ui: &mut Ui, t: &Theme, s: &MatrixSizes, l: &Layout, outer: Rect, lit: Option<(usize, usize)>, turned: bool) {
        let (p, small, line) = (&t.palette, small_font(t), row_height(ui, &small_font(t)));
        let color = |lit: bool| if lit { p.text } else { p.muted };
        let beside = t.scaled(s.beside);
        let side = inside(ui, Rect::from_x_y_ranges(outer.left()..=l.body.left(), l.body.y_range()));
        for row in Layout::seen(l.top, l.body.height(), l.cell.y, self.count.0) {
            let at = pos2(outer.left(), l.rect((row, 0)).center().y);
            let width = l.body.left() - outer.left() - beside;
            text_at(&side, at, &(self.rows)(row), small.clone(), color(lit.is_some_and(|l| l.0 == row)), width);
        }
        let above = inside(ui, Rect::from_x_y_ranges(l.body.x_range(), outer.top()..=l.body.top()));
        // When even turned names are wider than their columns, only some are shown.
        let every = if turned { (line / l.cell.x).ceil().max(1.0) as usize } else { 1 };
        let bottom = l.body.top() - beside / 2.0;
        for column in Layout::seen(l.left, l.body.width(), l.cell.x, self.count.1) {
            let is_lit = lit.is_some_and(|l| l.1 == column);
            if column % every != 0 {
                continue;
            }
            let (middle, color) = (l.rect((0, column)).center().x, color(is_lit));
            let most = if turned { t.scaled(s.turned) } else { l.cell.x };
            let text = one_line(&above, &(self.columns)(column), small.clone(), color, most);
            if turned {
                let shape = TextShape::new(pos2(middle - text.size().y / 2.0, bottom), text, color);
                above.painter().add(shape.with_angle(-std::f32::consts::FRAC_PI_2));
            } else {
                above.painter().galley(pos2(middle - text.size().x / 2.0, bottom - text.size().y), text, color);
            }
        }
    }

    fn cells(&self, ui: &mut Ui, t: &Theme, s: &MatrixSizes, l: &Layout, ends: (f64, f64), chosen: Option<(usize, usize)>) {
        let (p, small, colors) = (&t.palette, small_font(t), DataColors::new(t));
        let inside = inside(ui, l.body);
        let painter = inside.painter();
        let mut texts = Vec::new();
        let mut mesh = Mesh::default();
        let columns = Layout::seen(l.left, l.body.width(), l.cell.x, self.count.1);
        for row in Layout::seen(l.top, l.body.height(), l.cell.y, self.count.0) {
            for column in columns.clone() {
                let rect = l.rect((row, column)).shrink((s.gap / 2.0).min(l.cell.min_elem() / 2.0));
                let amount = (self.amount)(row, column);
                if !amount.is_finite() {
                    // Only its outline: nothing is known.
                    painter.rect_stroke(rect, 0.0, Stroke::new(HAIRLINE, p.line), viewr::egui::StrokeKind::Inside);
                    continue;
                }
                let color = self.heat(&colors, amount, ends);
                mesh.add_colored_rect(rect, color);
                let on = readable_on(p, color);
                texts.push((rect, painter.layout_no_wrap(self.write(amount, ends), small.clone(), on), on));
            }
        }
        painter.add(Shape::mesh(mesh));
        // Written in all of them or in none, as a cell without an amount would look as if there was none.
        if texts.iter().all(|(rect, text, _)| text.size().x + 2.0 * s.gap <= rect.width()) {
            for (rect, text, color) in texts {
                painter.galley(rect.center() - text.size() / 2.0, text, color);
            }
        }
        if let Some(at) = chosen {
            let rect = l.rect(at).shrink(s.chosen / 2.0);
            painter.rect_stroke(rect, 0.0, Stroke::new(s.chosen, p.text), viewr::egui::StrokeKind::Middle);
        }
    }

    /// The colours from the least to the most, which end here.
    fn scale(&self, ui: &Ui, t: &Theme, s: &MatrixSizes, right: viewr::egui::Pos2, ends: (f64, f64), room: f32) {
        let (p, small, colors) = (&t.palette, small_font(t), DataColors::new(t));
        let size = vec2(t.scaled(s.scale_width), t.scaled(s.scale_height));
        let beside = t.scaled(s.beside) / 2.0;
        let [low, high] = [ends.0, ends.1].map(|v| one_line(ui, &self.write(v, ends), small.clone(), p.muted, room / 3.0));
        if low.size().x + high.size().x + size.x + 2.0 * beside > room {
            return;
        }
        let at = pos2(right.x - high.size().x, right.y - high.size().y / 2.0);
        ui.painter().galley(at, high, p.muted);
        let bar = Rect::from_min_size(pos2(at.x - beside - size.x, right.y - size.y / 2.0), size);
        let mut mesh = Mesh::default();
        for i in 0..STEPS {
            // Halved first, as the difference between the largest numbers is no number.
            let amount = |i: usize| 2.0 * (ends.0 / 2.0 + (ends.1 / 2.0 - ends.0 / 2.0) * (i as f64 / (STEPS - 1) as f64));
            let x = |i: usize| bar.left() + bar.width() * i as f32 / STEPS as f32;
            mesh.add_colored_rect(Rect::from_x_y_ranges(x(i)..=x(i + 1), bar.y_range()), self.heat(&colors, amount(i), ends));
        }
        ui.painter().add(Shape::mesh(mesh));
        ui.painter().galley(pos2(bar.left() - beside - low.size().x, at.y), low, p.muted);
    }
}
