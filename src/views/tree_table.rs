//! A table whose rows are inside each other.

use super::Overrides;
use crate::shared::{
    draw::{one_line, plain, scaled, usable},
    find,
};
use std::{collections::BTreeSet, sync::Arc};
use viewr::{
    Column, Sort, Table, TableRow, Theme,
    egui::{CursorIcon, EventFilter, Id, Key, Modifiers, Rect, Role, Sense, Shape, Stroke, Ui, Vec2, WidgetInfo, pos2, vec2},
};

/// How much further in each level is, and the most levels that are.
const INDENT: f32 = 16.0;
const DEEPEST: usize = 24;
/// The room of an arrow, half its size and the width of its line.
const ARROW_ROOM: f32 = 18.0;
const ARROW: f32 = 4.0;
const ARROW_LINE: f32 = 1.5;

/// What the user did in a [`TreeTable`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct TreeTableResponse<K> {
    /// The user chose another order, so that it is time to sort the rows.
    pub sorted: bool,
    /// The user chose another row.
    pub selected: bool,
    /// The row that was double-clicked, or the chosen one when Enter was pressed.
    pub opened: Option<K>,
}

/// A table whose rows can be inside each other, such as processes under those that started them, or the fields of a packet.
///
/// ```
/// # struct Process { id: u32, name: String, depth: usize, memory: String }
/// # struct App { processes: Vec<Process>, chosen: Option<u32>, closed: std::collections::BTreeSet<u32> }
/// # fn draw(ui: &mut viewr::egui::Ui, app: &mut App) {
/// use viewr::Column;
/// use viewr_ops::TreeTable;
///
/// let processes = &app.processes;
/// let columns = [Column::new("Process"), Column::new("Memory").width(90.0).right()];
/// TreeTable::new(&columns, processes.len(), |i| processes[i].depth)
///     .key(|i| processes[i].id)
///     .select(&mut app.chosen)
///     .closed(&mut app.closed)
///     .show(ui, |row| {
///         let process = &processes[row.index()];
///         row.text(&process.name);
///         row.text(&process.memory);
///     });
/// # }
/// ```
///
/// The rows are given in the order in which they are read: each is followed by those inside it, which are one deeper. Everything is open
/// at first, and your app keeps what the user closed. Contents are asked for only for the rows on the screen. How deep each row is
/// is asked for all of them in every frame once something is closed, which takes a few milliseconds for a million rows.
///
/// # Keys
///
/// Those of a [`Table`]. The left arrow closes a row, or goes to the one it is in, and the right arrow opens it, or goes to the first one
/// inside.
#[must_use = "nothing is drawn without `show`"]
pub struct TreeTable<'a, K = usize> {
    columns: &'a [Column],
    count: usize,
    depth: Box<dyn Fn(usize) -> usize + 'a>,
    key: Box<dyn Fn(usize) -> K + 'a>,
    selected: Option<&'a mut Option<K>>,
    closed: Option<&'a mut BTreeSet<K>>,
    sort: Option<&'a mut Option<Sort>>,
    height: Option<f32>,
    empty: String,
    over: Overrides,
}

view!(id ['a, K] TreeTable<'a, K>);

impl<'a> TreeTable<'a> {
    /// A table with these columns and this many rows. `depth` gives how deep a row is, from 0, by its place.
    pub fn new(columns: &'a [Column], count: usize, depth: impl Fn(usize) -> usize + 'a) -> Self {
        Self {
            columns,
            count,
            depth: Box::new(depth),
            key: Box::new(|i| i),
            selected: None,
            closed: None,
            sort: None,
            height: None,
            empty: String::new(),
            over: Overrides::default(),
        }
    }
}

impl<'a, K> TreeTable<'a, K> {
    /// What your app knows each row by, given its place, such as the number of a process. What is chosen and closed then stays so while rows
    /// come, go and are sorted. Call this before [`select`](Self::select) and [`closed`](Self::closed).
    pub fn key<L>(self, key: impl Fn(usize) -> L + 'a) -> TreeTable<'a, L> {
        let Self { columns, count, depth, sort, height, empty, over, .. } = self;
        TreeTable { columns, count, depth, key: Box::new(key), selected: None, closed: None, sort, height, empty, over }
    }
    /// Lets the user choose a row. Your app keeps its key. When your app chooses one, it is brought into view, and what it is in is opened.
    pub fn select(mut self, selected: &'a mut Option<K>) -> Self {
        self.selected = Some(selected);
        self
    }
    /// Lets the user close rows, which hides those inside them. Your app keeps the keys of the closed ones.
    pub fn closed(mut self, closed: &'a mut BTreeSet<K>) -> Self {
        self.closed = Some(closed);
        self
    }
    /// Lets the user choose an order by clicking a heading. Sort the rows when the response says `sorted`, keeping each before those inside
    /// it.
    pub fn sort(mut self, sort: &'a mut Option<Sort>) -> Self {
        self.sort = Some(sort);
        self
    }
    /// The most height it takes, headings included. Without it, that is the height there is, or that of all its rows inside something that
    /// scrolls already.
    pub fn height(mut self, height: f32) -> Self {
        self.height = usable(height);
        self
    }
    /// What to say when there are no rows.
    pub fn empty(mut self, text: impl Into<String>) -> Self {
        self.empty = text.into();
        self
    }
}

/// A row of a [`TreeTable`] that is being drawn. Each call to [`text`](Self::text) or [`cell`](Self::cell) fills the next column.
pub struct TreeRow<'r, 't> {
    row: &'r mut TableRow<'t>,
    t: &'r Theme,
    index: usize,
    depth: usize,
    /// Whether it is open, when there is something inside it that can be hidden.
    open: Option<bool>,
    first: bool,
    toggled: bool,
    id: Id,
}

impl TreeRow<'_, '_> {
    /// The place of this row, from 0.
    pub fn index(&self) -> usize {
        self.index
    }
    /// Fills a cell with text on one line.
    pub fn text(&mut self, text: impl Into<String>) {
        let text = text.into();
        if !std::mem::take(&mut self.first) {
            return self.row.text(plain(&text));
        }
        let t = self.t;
        self.branch(&text.clone(), |ui| {
            let shown = one_line(ui, &text, t.text_font(), t.palette.text, ui.available_width());
            let (rect, _) = ui.allocate_exact_size(vec2(shown.size().x, ui.available_height()), Sense::hover());
            ui.painter().galley(pos2(rect.left(), rect.center().y - shown.size().y / 2.0), shown, t.palette.text);
        });
    }
    /// Fills a cell with components of your own, side by side.
    pub fn cell<R>(&mut self, contents: impl FnOnce(&mut Ui) -> R) -> R {
        if std::mem::take(&mut self.first) { self.branch("", contents) } else { self.row.cell(contents) }
    }
    /// A menu that opens when the row is clicked with the secondary button.
    pub fn menu(&mut self, items: impl FnOnce(&mut Ui)) {
        self.row.menu(items);
    }

    /// The first cell, after its arrow.
    fn branch<R>(&mut self, name: &str, contents: impl FnOnce(&mut Ui) -> R) -> R {
        let (t, open, id) = (self.t, self.open, self.id);
        let indent = scaled(t, INDENT) * self.depth.min(DEEPEST) as f32;
        let (toggled, out) = self.row.cell(|ui| {
            let room = scaled(t, ARROW_ROOM);
            let (_, space) = ui.allocate_space(vec2((indent + room - ui.spacing().item_spacing.x).max(0.0), ui.available_height()));
            let mut toggled = false;
            if let Some(open) = open {
                let rect = Rect::from_x_y_ranges(space.left() + indent..=space.left() + indent + room, space.y_range());
                // Not for the keyboard, or Tab would stop at every row.
                let r = ui.interact(rect, id, Sense::CLICK).on_hover_cursor(CursorIcon::PointingHand);
                r.widget_info(|| WidgetInfo::selected(Role::DisclosureTriangle, ui.is_enabled(), open, name));
                let color = if r.hovered() { t.palette.text } else { t.palette.muted };
                ui.painter().add(arrow(t, rect, open, color));
                toggled = r.clicked();
            }
            (toggled, contents(ui))
        });
        self.toggled |= toggled;
        out
    }
}

/// An arrow that points down at what is open, and right at what is closed.
fn arrow(t: &Theme, rect: Rect, open: bool, color: viewr::egui::Color32) -> Shape {
    let to = if open { Vec2::DOWN } else { Vec2::RIGHT };
    let (c, size) = (pos2(rect.left() + scaled(t, ARROW + ARROW_LINE), rect.center().y), scaled(t, ARROW));
    let (side, tip) = (to.rot90() * size, to * size / 2.0);
    Shape::line(vec![c - side - tip, c + tip, c + side - tip], Stroke::new(scaled(t, ARROW_LINE), color))
}

impl<K: Ord + Clone + Send + Sync + 'static> TreeTable<'_, K> {
    /// Draws the table over the width there is. `row` is called for each row that can be seen, to fill its cells from the left.
    pub fn show(mut self, ui: &mut Ui, row: impl FnMut(&mut TreeRow<'_, '_>)) -> TreeTableResponse<K> {
        std::mem::take(&mut self.over).section(ui, |ui, t, id| self.draw(ui, t, id, row))
    }

    /// Whether there are rows inside this one.
    fn parent(&self, i: usize) -> bool {
        i + 1 < self.count && (self.depth)(i + 1) > (self.depth)(i)
    }
    /// The row that this one is in.
    fn above(&self, i: usize) -> Option<usize> {
        let depth = (self.depth)(i);
        (0..i).rev().find(|j| (self.depth)(*j) < depth)
    }
    /// The first row after all those inside this one.
    fn after(&self, i: usize) -> usize {
        let depth = (self.depth)(i);
        (i + 1..self.count).find(|j| (self.depth)(*j) <= depth).unwrap_or(self.count)
    }

    /// The places of the rows that are not hidden, or nothing when that is all of them.
    fn open_rows(&self) -> Option<Vec<usize>> {
        let closed = self.closed.as_ref().filter(|closed| !closed.is_empty())?;
        let (mut out, mut hidden) = (Vec::new(), None);
        let mut depth = if self.count > 0 { (self.depth)(0) } else { 0 };
        for i in 0..self.count {
            let next = if i + 1 < self.count { (self.depth)(i + 1) } else { 0 };
            if hidden.is_none_or(|within| depth <= within) {
                out.push(i);
                hidden = (next > depth && closed.contains(&(self.key)(i))).then_some(depth);
            }
            depth = next;
        }
        Some(out)
    }

    fn draw(mut self, ui: &mut Ui, t: &Arc<Theme>, id: Id, mut row: impl FnMut(&mut TreeRow<'_, '_>)) -> TreeTableResponse<K> {
        let known = id.with("known");
        let key = self.selected.as_ref().and_then(|s| (**s).clone());
        let chosen = key.as_ref().and_then(|key| find(ui, id, key, 0..self.count, |i| (self.key)(i)));
        // One that your app chose is shown, wherever it is.
        let other = chosen.is_some() && ui.data(|d| d.get_temp::<Option<K>>(known)).unwrap_or_default() != key;
        if other && let Some(mut at) = chosen {
            while let Some(above) = self.above(at) {
                let key = (self.key)(above);
                if let Some(closed) = &mut self.closed {
                    closed.remove(&key);
                }
                at = above;
            }
        }

        let rows = self.open_rows();
        let count = rows.as_ref().map_or(self.count, Vec::len);
        let real = |shown: usize| rows.as_ref().map_or(shown, |rows| rows[shown]);
        let shown = |real: usize| rows.as_ref().map_or(Some(real), |rows| rows.binary_search(&real).ok());
        let mut selected = chosen.and_then(shown);
        let mut table = Table::new(self.columns).id(id).empty(std::mem::take(&mut self.empty)).reveal(selected.filter(|_| other));
        if let Some(height) = self.height {
            table = table.height(height);
        }
        if let Some(sort) = self.sort.take() {
            table = table.sort(sort);
        }
        if self.selected.is_some() {
            table = table.select(&mut selected);
        }
        let mut toggled = None;
        let response = table.show(ui, count, |cells| {
            let index = real(cells.index());
            let open = self.parent(index).then_some(()).and(self.closed.as_ref()).map(|closed| !closed.contains(&(self.key)(index)));
            let depth = (self.depth)(index);
            let id = id.with(("arrow", index));
            let mut cells = TreeRow { row: cells, t, index, depth, open, first: true, toggled: false, id };
            row(&mut cells);
            if cells.toggled {
                toggled = Some(index);
            }
        });

        let mut to = selected.map(real);
        if let Some(keys) = response.id.filter(|keys| ui.memory(|m| m.has_focus(*keys))) {
            // After the table, which keeps only the other two arrows for itself.
            let filter = EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() };
            ui.memory_mut(|m| m.set_focus_lock_filter(keys, filter));
            let pressed = |key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
            let (left, right) = (pressed(Key::ArrowLeft), pressed(Key::ArrowRight));
            if let Some(at) = to.filter(|_| left || right) {
                let key = (self.key)(at);
                let open = self.parent(at).then(|| self.closed.as_ref().is_none_or(|closed| !closed.contains(&key)));
                match open {
                    Some(true) if left && self.closed.is_some() => toggled = Some(at),
                    Some(false) if right => toggled = Some(at),
                    Some(true) if right => to = Some(at + 1),
                    _ if left => to = self.above(at).or(to),
                    _ => {}
                }
            }
        }
        if let Some(at) = toggled {
            let (key, inside) = ((self.key)(at), at + 1..self.after(at));
            if let Some(closed) = &mut self.closed
                && !closed.remove(&key)
            {
                closed.insert(key);
                // A chosen row does not disappear: what it was in is chosen instead.
                if to.is_some_and(|to| inside.contains(&to)) {
                    to = Some(at);
                }
            }
            ui.ctx().request_repaint();
        }

        let mut out = TreeTableResponse { sorted: response.sorted, selected: false, opened: response.opened.map(|i| (self.key)(real(i))) };
        let now = to.map(|at| (self.key)(at));
        let stepped = to != selected.map(real);
        if let Some(selected) = &mut self.selected
            && now.is_some()
            && **selected != now
        {
            out.selected = true;
            **selected = now;
        }
        // What the arrows chose may be out of view, and is then brought into it like one that your app chose.
        let seen = self.selected.as_ref().and_then(|s| (**s).clone()).filter(|_| !stepped && (chosen.is_some() || out.selected));
        ui.data_mut(|d| d.insert_temp(known, seen));
        if stepped {
            ui.ctx().request_repaint();
        }
        out
    }
}
