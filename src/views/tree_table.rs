//! A table of nested rows.

use super::Overrides;
use crate::shared::{
    draw::{keep_arrows, usable},
    sizes::{Change, sizes},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Debug,
    hash::Hash,
    sync::Arc,
};
use viewr::{
    Column, Highlight, Sort, Table, TableRow, Theme,
    egui::{CursorIcon, Id, Key, Modifiers, Rect, Role, Sense, Shape, Stroke, Ui, Vec2, WidgetInfo, pos2, vec2},
};

/// The most levels that are further in.
const DEEPEST: usize = 24;

/// What the user did in a [`TreeTable`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct TreeTableResponse<K> {
    /// The user chose another order, so that it is time to sort the rows.
    pub sorted: bool,
    /// The user chose another row, or others.
    pub selected: bool,
    /// The row that was double-clicked, or the one the keyboard was on when Enter was pressed.
    pub opened: Option<K>,
}

/// A table of nested rows, such as a process tree or the fields of a packet.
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
/// Rows are given in reading order: each is followed by those inside it, one level deeper. All are open at first, and your app keeps
/// which are closed. Only the rows on the screen are filled, but once one is closed, the depth of every row is read in every frame, which
/// takes a few milliseconds for a million. Every chosen row is looked up in every frame too, which takes as long for a hundred thousand.
///
/// # Keys
///
/// Those of a [`Table`]. Left closes a row or goes to its parent, and right opens it or goes to its first child, while one row is chosen.
#[must_use = "nothing is drawn without `show`"]
pub struct TreeTable<'a, K = usize> {
    columns: &'a [Column],
    count: usize,
    depth: Box<dyn Fn(usize) -> usize + 'a>,
    key: Box<dyn Fn(usize) -> K + 'a>,
    select: Select<'a, K>,
    closed: Option<&'a mut BTreeSet<K>>,
    sort: Option<&'a mut Option<Sort>>,
    height: Option<f32>,
    empty: String,
    sizes: Change<'a, TreeTableSizes>,
    over: Overrides,
}

view!(id ['a, K] TreeTable<'a, K>, TreeTableSizes);

sizes! {
    /// The sizes of what a [`TreeTable`] draws beside its columns.
    TreeTableSizes {
        /// How much further in each level is.
        indent: 16.0,
        /// The room of an arrow, before the first cell.
        arrow_room: 18.0,
        /// The size of an arrow, from its middle to its edge.
        arrow: 4.0,
        /// The width of the lines of an arrow.
        arrow_line: 1.5,
    }
}

impl<'a> TreeTable<'a> {
    /// A table with these columns and this many rows. `depth` gives how deep a row is, from 0, by its index.
    pub fn new(columns: &'a [Column], count: usize, depth: impl Fn(usize) -> usize + 'a) -> Self {
        Self {
            columns,
            count,
            depth: Box::new(depth),
            key: Box::new(|i| i),
            select: Select::None,
            closed: None,
            sort: None,
            height: None,
            empty: String::new(),
            sizes: None,
            over: Overrides::default(),
        }
    }
}

impl<'a, K> TreeTable<'a, K> {
    /// The key your app knows a row by, given its index, such as a process id. Choices and closed rows then survive sorting and changes.
    /// No two rows may have the same one, and its type has to be `Ord`, `Hash`, `Debug` and `Clone`. Call this before
    /// [`select`](Self::select) and [`closed`](Self::closed).
    pub fn key<L>(self, key: impl Fn(usize) -> L + 'a) -> TreeTable<'a, L> {
        let Self { columns, count, depth, sort, height, empty, sizes, over, .. } = self;
        TreeTable { columns, count, depth, key: Box::new(key), select: Select::None, closed: None, sort, height, empty, sizes, over }
    }
    /// Lets the user choose a row. Your app keeps its key. One that your app chooses is brought into view, and its parents are opened.
    pub fn select(mut self, selected: &'a mut Option<K>) -> Self {
        self.select = Select::One(selected);
        self
    }
    /// The same for any number of rows. Shift extends the choice, Ctrl adds or takes away a row that is clicked, and Ctrl+A chooses all that
    /// are not hidden.
    pub fn select_many(mut self, selected: &'a mut BTreeSet<K>) -> Self {
        self.select = Select::Many(selected);
        self
    }
    /// Lets the user close rows, which hides those inside them. Your app keeps the keys of the closed ones.
    pub fn closed(mut self, closed: &'a mut BTreeSet<K>) -> Self {
        self.closed = Some(closed);
        self
    }
    /// Lets the user sort by clicking a heading. Sort the rows when the response says `sorted`, keeping each before those inside it.
    pub fn sort(mut self, sort: &'a mut Option<Sort>) -> Self {
        self.sort = Some(sort);
        self
    }
    /// The most height, headings included. By default, it fits what is there, or all rows inside a scroll area.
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
    s: &'r TreeTableSizes,
    index: usize,
    depth: usize,
    /// Whether it is open, when there is something inside it that can be hidden.
    open: Option<bool>,
    first: bool,
    /// What it is called, when your app says so.
    name: Option<String>,
    toggled: bool,
    id: Id,
}

impl TreeRow<'_, '_> {
    /// The index of this row.
    pub fn index(&self) -> usize {
        self.index
    }
    /// Names the row, and the arrow that opens it, for a screen reader. Without it, that is the text of the first cell. Call this before
    /// that cell, when you fill it with a [`cell`](Self::cell).
    pub fn name(&mut self, name: impl Into<String>) {
        let name = name.into();
        self.row.name(&name);
        self.name = Some(name);
    }
    /// Fills a cell with text on one line.
    pub fn text(&mut self, text: impl Into<String>) {
        let text = text.into();
        if !std::mem::take(&mut self.first) {
            return self.row.text(text);
        }
        if self.name.is_none() {
            self.name(&text);
        }
        self.branch(|ui| _ = Highlight::new(&text, []).truncate().show(ui));
    }
    /// Fills a cell with components of your own, side by side.
    pub fn cell<R>(&mut self, contents: impl FnOnce(&mut Ui) -> R) -> R {
        if std::mem::take(&mut self.first) { self.branch(contents) } else { self.row.cell(contents) }
    }
    /// A menu that opens when the row is clicked with the secondary button.
    pub fn menu(&mut self, items: impl FnOnce(&mut Ui)) {
        self.row.menu(items);
    }

    /// The first cell, after its arrow.
    fn branch<R>(&mut self, contents: impl FnOnce(&mut Ui) -> R) -> R {
        let (t, s, open, id) = (self.t, self.s, self.open, self.id);
        let name = self.name.as_deref().unwrap_or_default();
        let indent = t.scaled(s.indent) * self.depth.min(DEEPEST) as f32;
        let (toggled, out) = self.row.cell(|ui| {
            let room = t.scaled(s.arrow_room);
            let (_, space) = ui.allocate_space(vec2((indent + room - ui.spacing().item_spacing.x).max(0.0), ui.available_height()));
            let mut toggled = false;
            if let Some(open) = open {
                let rect = Rect::from_x_y_ranges(space.left() + indent..=space.left() + indent + room, space.y_range());
                // Not for the keyboard, or Tab would stop at every row.
                let r = ui.interact(rect, id, Sense::CLICK).on_hover_cursor(CursorIcon::PointingHand);
                r.widget_info(|| WidgetInfo::selected(Role::DisclosureTriangle, ui.is_enabled(), open, name));
                let color = if r.hovered() { t.palette.text } else { t.palette.muted };
                ui.painter().add(arrow(t, s, rect, open, color));
                toggled = r.clicked();
            }
            (toggled, contents(ui))
        });
        self.toggled |= toggled;
        out
    }
}

/// An arrow that points down at what is open, and right at what is closed.
fn arrow(t: &Theme, s: &TreeTableSizes, rect: Rect, open: bool, color: viewr::egui::Color32) -> Shape {
    let to = if open { Vec2::DOWN } else { Vec2::RIGHT };
    let (c, size) = (pos2(rect.left() + t.scaled(s.arrow + s.arrow_line), rect.center().y), t.scaled(s.arrow));
    let (side, tip) = (to.rot90() * size, to * size / 2.0);
    Shape::line(vec![c - side - tip, c + tip, c + side - tip], Stroke::new(t.scaled(s.arrow_line), color))
}

/// Which rows are chosen, if they can be.
enum Select<'a, K> {
    None,
    One(&'a mut Option<K>),
    Many(&'a mut BTreeSet<K>),
}

impl<K: Ord> Select<'_, K> {
    fn len(&self) -> usize {
        match self {
            Self::None => 0,
            Self::One(one) => usize::from(one.is_some()),
            Self::Many(many) => many.len(),
        }
    }
    fn has(&self, key: &K) -> bool {
        match self {
            Self::None => false,
            Self::One(one) => one.as_ref() == Some(key),
            Self::Many(many) => many.contains(key),
        }
    }
    /// Chooses these instead. Returns whether they are others.
    fn set(&mut self, keys: BTreeSet<K>) -> bool {
        match self {
            Self::None => false,
            Self::One(one) => {
                let now = keys.into_iter().next();
                let other = **one != now;
                **one = now;
                other
            }
            Self::Many(many) => {
                let other = **many != keys;
                **many = keys;
                other
            }
        }
    }
}

/// Rows by their key, in the order of those, each with its place.
type Rows<K> = Arc<BTreeMap<K, usize>>;

impl<K: Ord + Clone + Hash + Debug + Send + Sync + 'static> TreeTable<'_, K> {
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

    /// The rows that are chosen, given those of the frame before. When that is not all of them, they are looked for everywhere, as they can
    /// come back anywhere.
    fn chosen(&self, before: &Rows<K>) -> Rows<K> {
        let still = |(key, at): (&K, &usize)| *at < self.count && self.select.has(key) && (self.key)(*at) == *key;
        let missing = self.select.len();
        if before.len() == missing && before.iter().all(still) {
            return before.clone();
        }
        let rows = (0..self.count).map(|at| ((self.key)(at), at)).filter(|(key, _)| self.select.has(key));
        Arc::new(rows.take(missing).collect())
    }

    /// Opens all that these rows are in.
    fn open(&mut self, rows: &BTreeSet<usize>) {
        let Some(closed) = self.closed.as_mut().filter(|closed| !closed.is_empty()) else { return };
        let Some(last) = rows.last() else { return };
        // From the last one up: a row that is less deep than what was passed is what that is in.
        let mut passed = 0;
        for at in (0..=*last).rev() {
            let depth = (self.depth)(at);
            if depth < passed {
                closed.remove(&(self.key)(at));
                passed = depth;
            } else if rows.contains(&at) {
                passed = depth;
            }
            if passed == 0 && rows.first().is_some_and(|first| at <= *first) {
                break;
            }
        }
    }

    fn draw(mut self, ui: &mut Ui, t: &Arc<Theme>, id: Id, mut row: impl FnMut(&mut TreeRow<'_, '_>)) -> TreeTableResponse<K> {
        let s = TreeTableSizes::of(t, self.sizes.take());
        let known = id.with("known");
        let before: Rows<K> = ui.data(|d| d.get_temp(known)).unwrap_or_default();
        let chosen = self.chosen(&before);
        // Those that your app chose are shown, wherever they are.
        let other = if Arc::ptr_eq(&before, &chosen) {
            BTreeSet::new()
        } else {
            chosen.iter().filter(|(key, _)| !before.contains_key(key)).map(|(_, at)| *at).collect()
        };
        self.open(&other);

        let rows = self.open_rows();
        let count = rows.as_ref().map_or(self.count, Vec::len);
        let real = |shown: usize| rows.as_ref().map_or(shown, |rows| rows[shown]);
        let shown = |real: usize| rows.as_ref().map_or(Some(real), |rows| rows.binary_search(&real).ok());
        let mut many: BTreeSet<usize> = chosen.values().filter_map(|at| shown(*at)).collect();
        let mut one = many.first().copied();
        let mut table = Table::new(self.columns).id(id).empty(std::mem::take(&mut self.empty));
        table = table.key(|at| (self.key)(real(at))).reveal(other.first().and_then(|at| shown(*at)));
        if let Some(height) = self.height {
            table = table.height(height);
        }
        if let Some(sort) = self.sort.take() {
            table = table.sort(sort);
        }
        table = match self.select {
            Select::None => table,
            Select::One(_) => table.select(&mut one),
            Select::Many(_) => table.select_many(&mut many),
        };
        let mut toggled = None;
        let response = table.show(ui, count, |cells| {
            let index = real(cells.index());
            let key = (self.key)(index);
            let open = self.closed.as_ref().filter(|_| self.parent(index)).map(|closed| !closed.contains(&key));
            let (depth, id) = ((self.depth)(index), id.with(("arrow", key)));
            let mut cells = TreeRow { row: cells, t, s: &s, index, depth, open, first: true, name: None, toggled: false, id };
            row(&mut cells);
            if cells.toggled {
                toggled = Some(index);
            }
        });
        if matches!(self.select, Select::One(_)) {
            many = one.into_iter().collect();
        }

        // The places that are chosen from here on, once that changes, and the one that the keys went to.
        let adds = response.selected && ui.input(|i| i.modifiers.command);
        let mut now: Option<BTreeSet<usize>> = response.selected.then(|| {
            // Adding a row to the others keeps those inside closed rows, which the table does not know of.
            let hidden = chosen.values().copied().filter(|at| adds && shown(*at).is_none());
            many.iter().map(|at| real(*at)).chain(hidden).collect()
        });
        let mut stepped = None;
        if let Some(keys) = response.id.filter(|keys| ui.memory(|m| m.has_focus(*keys))) {
            // After the table, which keeps only the other two arrows for itself.
            keep_arrows(ui, keys, true, true);
            let pressed = |key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
            let (left, right) = (pressed(Key::ArrowLeft), pressed(Key::ArrowRight));
            if let Some(at) = many.first().filter(|_| (left || right) && many.len() == 1).map(|at| real(*at)) {
                let key = (self.key)(at);
                let open = self.parent(at).then(|| self.closed.as_ref().is_none_or(|closed| !closed.contains(&key)));
                match open {
                    Some(true) if left && self.closed.is_some() => toggled = Some(at),
                    Some(false) if right => toggled = Some(at),
                    Some(true) if right => stepped = Some(at + 1),
                    _ if left => stepped = self.above(at),
                    _ => {}
                }
                now = stepped.map(|at| BTreeSet::from([at])).or(now);
            }
        }
        if let Some(at) = toggled {
            let (key, inside) = ((self.key)(at), at + 1..self.after(at));
            if let Some(closed) = &mut self.closed
                && !closed.remove(&key)
            {
                closed.insert(key);
                // A chosen row does not disappear: what it was in is chosen instead.
                let mut left = now.clone().unwrap_or_else(|| chosen.values().copied().collect());
                if left.range(inside.clone()).next().is_some() {
                    left.retain(|at| !inside.contains(at));
                    left.insert(at);
                    now = Some(left);
                }
            }
            ui.ctx().request_repaint();
        }

        let mut out = TreeTableResponse { sorted: response.sorted, selected: false, opened: response.opened.map(|i| (self.key)(real(i))) };
        let mut seen = chosen;
        if let Some(now) = now {
            let mut now: BTreeMap<K, usize> = now.into_iter().map(|at| ((self.key)(at), at)).collect();
            let mut keys: BTreeSet<K> = now.keys().cloned().collect();
            if let Select::Many(many) = &self.select
                && (adds || !(response.selected || stepped.is_some()))
            {
                // So does it, and closing a row, with those that are not among the rows now, such as while your app filters them.
                keys.extend(many.iter().filter(|key| !seen.contains_key(key)).cloned());
            }
            out.selected = self.select.set(keys);
            // What the arrows chose is brought into view like a choice of the app.
            now.retain(|_, at| stepped != Some(*at));
            seen = Arc::new(now);
        }
        ui.data_mut(|d| d.insert_temp(known, seen));
        if stepped.is_some() {
            ui.ctx().request_repaint();
        }
        out
    }
}
