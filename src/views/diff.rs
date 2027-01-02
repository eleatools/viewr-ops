//! Two versions of a text beside each other.

use super::ViewResponse;
use crate::shared::{
    draw::mono_font,
    rows::{Moved, Rows, widest},
};
use std::{ops::Range, sync::Arc};
use viewr::{
    Highlight, Theme,
    egui::{Id, Rect, RichText, Role, Stroke, Ui, WidgetInfo, pos2, vec2},
};
use viewr_kit::{
    Change, Controls, Items, Overrides, controls,
    draw::{self, HAIRLINE, free_height, free_width, inside, one_line, row_height, tell, text_at, usable},
    menu, sizes, view,
};

/// The height without anything that says otherwise, in lines.
const LINES: f32 = 12.0;
const NARROWEST: f32 = 120.0;
/// How strong the colour is behind a line that was removed or added.
const TINT: f32 = 0.14;
/// What stands before a line that was removed, and before one that was added.
const SIGNS: [&str; 2] = ["−", "+"];

/// The places of a line in the old and in the new version.
type Lines = (Option<usize>, Option<usize>);
type Parts<'a> = Box<dyn Fn(usize) -> (Vec<Range<usize>>, Vec<Range<usize>>) + 'a>;
type Text<'a> = Box<dyn Fn(usize) -> String + 'a>;

/// What changed between two versions of a text, side by side: a configuration before and after, or what a command said on two hosts.
///
/// ```
/// # struct App { old: Vec<String>, new: Vec<String>, rows: Vec<(Option<usize>, Option<usize>)>, chosen: Option<usize> }
/// # fn draw(ui: &mut viewr::egui::Ui, app: &mut App) {
/// use viewr_ops::Diff;
///
/// let (old, new, rows) = (&app.old, &app.new, &app.rows);
/// Diff::new(rows.len(), |i| rows[i])
///     .texts(|line| &old[line], |line| &new[line])
///     .names("before", "after")
///     .select(&mut app.chosen)
///     .show(ui);
/// # }
/// ```
///
/// # Rows
///
/// Your app finds the differences, such as with a library for that, and gives each row as the places of its two lines, counted from 0:
///
/// | Row | What it is |
/// |---|---|
/// | `(Some(4), Some(5))` | A line of both. When the two texts differ, it was changed. |
/// | `(Some(4), None)` | One that was removed |
/// | `(None, Some(5))` | One that was added |
/// | `(None, None)` | Lines that are left out, as they are the same. Their number is shown when the rows around it tell. |
///
/// A click on lines that are left out, or Enter, opens that row: [`ViewResponse::opened`] has its key. Your app can then put the lines in
/// its place. Other rows open with a double click.
///
/// Only the rows on the screen are read, so there can be millions. The numbers beside the lines count from 1.
///
/// Each line takes one row, with hidden characters shown as dots. A tooltip shows more of one that is cut off.
///
/// # Keys
///
/// The arrows, Page Up, Page Down, Home and End choose a row, or scroll when rows cannot be chosen. Enter opens the chosen row, and Ctrl+C
/// copies its text, of both versions when it was changed.
#[must_use = "nothing is drawn without `show`"]
pub struct Diff<'a, K = usize> {
    count: usize,
    lines: Box<dyn Fn(usize) -> Lines + 'a>,
    texts: [Text<'a>; 2],
    names: [String; 2],
    highlight: Option<Parts<'a>>,
    tooltip: Option<Text<'a>>,
    key: Box<dyn Fn(usize) -> K + 'a>,
    selected: Option<&'a mut Option<K>>,
    menu: Option<Items<'a, K>>,
    height: Option<f32>,
    empty: String,
    name: String,
    controls: Controls,
    sizes: Change<'a, DiffSizes>,
    over: Overrides,
}

view!(id ['a, K] Diff<'a, K>, DiffSizes);
controls!(['a, K] Diff<'a, K>);

sizes! {
    /// The sizes of what a [`Diff`] draws.
    DiffSizes {
        /// The space between two rows.
        line_gap: 3.0 / 0.5,
        /// The space between the number of a line, its sign and its text.
        between: 8.0,
        /// The space at both sides of each version.
        side: 6.0,
    }
}

impl<'a> Diff<'a> {
    /// This many rows, from top to bottom. `lines` gives the [places of the lines](Self#rows) of one in the old and in the new version, by
    /// its index.
    pub fn new(count: usize, lines: impl Fn(usize) -> (Option<usize>, Option<usize>) + 'a) -> Self {
        Self {
            count,
            lines: Box::new(lines),
            texts: [Box::new(|_| String::new()), Box::new(|_| String::new())],
            names: Default::default(),
            highlight: None,
            tooltip: None,
            key: Box::new(|i| i),
            selected: None,
            menu: None,
            height: None,
            empty: String::new(),
            name: String::new(),
            controls: Controls::default(),
            sizes: None,
            over: Overrides::default(),
        }
    }
}

impl<'a, K> Diff<'a, K> {
    /// The key your app knows a row by, given its index. Call this before [`select`](Self::select) and [`menu`](Self::menu).
    pub fn key<L>(self, key: impl Fn(usize) -> L + 'a) -> Diff<'a, L> {
        Diff {
            count: self.count,
            lines: self.lines,
            texts: self.texts,
            names: self.names,
            highlight: self.highlight,
            tooltip: self.tooltip,
            key: Box::new(key),
            selected: None,
            menu: None,
            height: self.height,
            empty: self.empty,
            name: self.name,
            controls: self.controls,
            sizes: self.sizes,
            over: self.over,
        }
    }
    /// The lines of the old and of the new version, by their places.
    pub fn texts<S: Into<String>, T: Into<String>>(mut self, old: impl Fn(usize) -> S + 'a, new: impl Fn(usize) -> T + 'a) -> Self {
        self.texts = [Box::new(move |line| old(line).into()), Box::new(move |line| new(line).into())];
        self
    }
    /// What the two versions are called, written above them.
    pub fn names(mut self, old: impl Into<String>, new: impl Into<String>) -> Self {
        self.names = [old.into(), new.into()];
        self
    }
    /// Marks parts of a row, such as the words that changed. `parts` gives those of the old and those of the new line, as ranges of bytes of
    /// their texts. It is asked for only for rows on the screen.
    pub fn highlight(mut self, parts: impl Fn(usize) -> (Vec<Range<usize>>, Vec<Range<usize>>) + 'a) -> Self {
        self.highlight = Some(Box::new(parts));
        self
    }
    /// A tooltip for each row, by its index, in place of the text of a line that is cut off. An empty one is not shown.
    pub fn tooltip<S: Into<String>>(mut self, tooltip: impl Fn(usize) -> S + 'a) -> Self {
        self.tooltip = Some(Box::new(move |i| tooltip(i).into()));
        self
    }
    /// Lets the user choose a row. Your app keeps its key. One that your app chooses, such as the next change, is brought into view.
    pub fn select(mut self, selected: &'a mut Option<K>) -> Self {
        self.selected = Some(selected);
        self
    }
    /// A menu that opens when a row is clicked with the secondary button, which chooses it too. `items` is given its key.
    pub fn menu(mut self, items: impl FnMut(&mut Ui, &K) + 'a) -> Self {
        self.menu = Some(Box::new(items));
        self
    }
    /// The height. By default, it fills what is there, or takes a dozen lines inside a scroll area.
    pub fn height(mut self, height: f32) -> Self {
        self.height = usable(height);
        self
    }
    /// What to say when there are no rows.
    pub fn empty(mut self, text: impl Into<String>) -> Self {
        self.empty = text.into();
        self
    }
    /// A name for screen readers.
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }
}

/// A line of one version.
struct Side {
    place: usize,
    text: String,
    /// Whether the other version has another line there, or none.
    differs: bool,
}

impl<K: PartialEq + Clone + Send + Sync + 'static> Diff<'_, K> {
    /// Draws both versions over the width there is.
    pub fn show(mut self, ui: &mut Ui) -> ViewResponse<K> {
        std::mem::take(&mut self.over).section(ui, |ui, t, id| self.draw(ui, t, id))
    }

    fn draw(mut self, ui: &mut Ui, t: &Arc<Theme>, id: Id) -> ViewResponse<K> {
        let (s, c) = (DiffSizes::of(t, self.sizes.take()), std::mem::take(&mut self.controls));
        let (p, small) = (&t.palette, t.small_font());
        let row = (row_height(ui, &mono_font(t)).max(row_height(ui, &small)) + t.scaled(s.line_gap)).ceil();
        let head = if self.names.iter().all(String::is_empty) { 0.0 } else { row };
        let width = free_width(ui, t.scaled(NARROWEST));
        let height = self.height.or_else(|| free_height(ui)).unwrap_or(LINES * row + head).max(head + row);
        let (_, outer) = ui.allocate_space(vec2(width, height));

        let (mut selected, mut items) = (self.selected.take(), self.menu.take());
        let rows = Rows {
            id,
            view: outer.with_min_y(outer.top() + head),
            height: row,
            count: self.count,
            shown: 0..self.count,
            dropped: 0,
            key: &*self.key,
            text: &|i| self.copied(i),
            sideways: false,
        };
        let moved = rows.go(ui, &c, &mut selected, &items, &mut false);
        let (r, body) = (&moved.r, moved.body);

        r.widget_info(|| {
            let row = moved.chosen.map(|i| self.say(i)).unwrap_or_default();
            WidgetInfo::labeled(Role::ListBox, ui.is_enabled(), format!("{} {row}", self.name))
        });
        if ui.is_rect_visible(outer) {
            self.rows(ui, t, &s, &rows, &moved, selected.is_some());
            if head > 0.0 {
                for (name, side) in self.names.iter().zip(halves(body)) {
                    let side = side.x_range().shrink(t.scaled(s.side));
                    text_at(ui, pos2(side.min, outer.top() + head / 2.0), name, small.clone(), p.muted, side.span().max(0.0));
                }
                ui.painter().hline(outer.x_range(), body.top() - HAIRLINE / 2.0, Stroke::new(HAIRLINE, p.line));
            }
            if self.count == 0 {
                draw::nothing(ui, t, body, &self.empty);
            }
            draw::focus(ui, t, r, body);
        }
        let there = |key: &K| rows.place(ui, id.with("menu"), key).is_some();
        menu(ui, r, moved.asked.map(rows.key), there, &mut items);
        ViewResponse { selected: moved.selected, opened: self.opened(ui, id, &moved) }
    }

    /// What was opened, which takes only one click where lines are left out.
    fn opened(&self, ui: &Ui, id: Id, moved: &Moved<K>) -> Option<K> {
        let Some(at) = moved.clicked else { return moved.opened.clone() };
        let gap = (self.lines)(at) == (None, None);
        // The second click of a double one may be on a line that the first has just brought there, which is not meant.
        let before = ui.data_mut(|d| std::mem::replace(d.get_temp_mut_or_default::<bool>(id.with("gap")), gap));
        if gap { Some((self.key)(at)) } else { moved.opened.clone().filter(|_| !before) }
    }

    /// The lines of a row. Without either, some are left out.
    fn sides(&self, i: usize) -> [Option<Side>; 2] {
        let (old, new) = (self.lines)(i);
        let text = |line: Option<usize>, version: usize| line.map(|line| (line, (self.texts[version])(line)));
        let (old, new) = (text(old, 0), text(new, 1));
        let differs = old.as_ref().map(|old| &old.1) != new.as_ref().map(|new| &new.1);
        [old, new].map(|line| line.map(|(place, text)| Side { place, text, differs }))
    }

    /// How many lines are left out in this row, when those around it tell.
    fn left_out(&self, i: usize) -> Option<usize> {
        let before = i.checked_sub(1).map(|i| (self.lines)(i));
        let after = Some(i + 1).filter(|i| *i < self.count).map(|i| (self.lines)(i))?;
        let between = |from: Option<Option<usize>>, to: Option<usize>| {
            // Without a row before it, they are left out from the first line on.
            let from = from.map_or(Some(0), |line| line?.checked_add(1))?;
            to?.checked_sub(from)
        };
        between(before.map(|b| b.0), after.0).or_else(|| between(before.map(|b| b.1), after.1)).filter(|lines| *lines > 0)
    }

    /// A row in words, as a screen reader is told.
    fn say(&self, i: usize) -> String {
        match self.sides(i) {
            [None, None] => self.gap(i),
            [Some(both), Some(_)] if !both.differs => both.text,
            sides => {
                let side = |(side, sign): (Option<Side>, &str)| side.map(|side| format!("{sign} {}", side.text));
                sides.into_iter().zip(SIGNS).filter_map(side).collect::<Vec<_>>().join("\n")
            }
        }
    }
    /// The text of a row as it is copied, without signs.
    fn copied(&self, i: usize) -> String {
        match self.sides(i) {
            [Some(both), Some(_)] if !both.differs => both.text,
            sides => sides.into_iter().flatten().map(|side| side.text).collect::<Vec<_>>().join("\n"),
        }
    }
    /// What is written where lines are left out, which needs no words.
    fn gap(&self, i: usize) -> String {
        self.left_out(i).map_or_else(|| "…".to_owned(), |lines| format!("… {} …", viewr_kit::grouped(lines as u128)))
    }

    /// Draws the rows in view.
    fn rows(&self, ui: &mut Ui, t: &Theme, s: &DiffSizes, rows: &Rows<'_, K>, moved: &Moved<K>, selects: bool) {
        let (p, small, mono) = (&t.palette, t.small_font(), mono_font(t));
        let (view, height) = (moved.body, rows.height);
        let (side, between) = (t.scaled(s.side), t.scaled(s.between));
        let inner = inside(ui, view);
        let (seen, above) = moved.seen(rows);
        let shown: Vec<_> = seen.clone().map(|i| self.sides(i)).collect();

        let sign = SIGNS.map(|sign| one_line(&inner, sign, mono.clone(), p.text, view.width()).size().x);
        let sign = sign[0].max(sign[1]);
        // Both versions leave as much room for their numbers.
        let number = |place: usize| (place as u128 + 1).to_string();
        let last = self.count.checked_sub(1).map(|i| (self.lines)(i)).and_then(|(old, new)| old.max(new));
        let largest = shown.iter().flatten().flatten().map(|side| side.place).chain(last).max();
        let now = largest.map_or(0.0, |place| one_line(&inner, &number(place), mono.clone(), p.muted, view.width()).size().x);
        let numbers = widest(&inner, moved.r.id.with("numbers"), (view.width(), t.text_size), now);

        for (i, sides) in seen.clone().zip(shown) {
            let rect =
                Rect::from_min_size(pos2(view.left(), view.top() + above + (i - seen.start) as f32 * height), vec2(view.width(), height));
            let (middle, hovered) = (rect.center().y, moved.hovered == Some(i));
            inner.painter().add(t.row(rect, i, moved.chosen == Some(i), hovered && selects));
            let gap = sides.iter().all(Option::is_none);
            if gap {
                let text = one_line(&inner, &self.gap(i), small.clone(), p.muted, (view.width() - 2.0 * side).max(0.0));
                let room = (text.size().x / 2.0 + between).min(view.width() / 2.0);
                for line in [view.left()..=rect.center().x - room, rect.center().x + room..=view.right()] {
                    inner.painter().hline(line, middle, Stroke::new(HAIRLINE, p.line));
                }
                inner.painter().galley(rect.center() - text.size() / 2.0, text, p.muted);
            }
            let parts = if gap { None } else { self.highlight.as_ref().map(|parts| parts(i)) };
            let parts = parts.map_or([vec![], vec![]], |(old, new)| [old, new]);
            for (at, ((line, half), parts)) in sides.into_iter().zip(halves(rect)).zip(parts).enumerate() {
                let Some(line) = line else { continue };
                // No wider than its half, however large the sizes are.
                let mut painter = inner.painter().clone();
                painter.shrink_clip_rect(half);
                let number = one_line(&inner, &number(line.place), mono.clone(), p.muted, half.width());
                let mut left = half.left() + side + numbers;
                painter.galley(pos2(left - number.size().x, middle - number.size().y / 2.0), number, p.muted);
                left += between;
                if line.differs {
                    let color = [p.error, p.ok][at];
                    painter.rect_filled(half, 0.0, color.gamma_multiply(TINT));
                    let sign = one_line(&inner, SIGNS[at], mono.clone(), color, half.width());
                    painter.galley(pos2(left, middle - sign.size().y / 2.0), sign, color);
                }
                left += sign + between;
                let text = Highlight::new(RichText::new(&line.text).font(mono.clone()).color(p.text), parts);
                let text = text.layout(&inner, (half.right() - side - left).max(0.0));
                if hovered && self.tooltip.is_none() && text.elided && moved.r.hover_pos().is_some_and(|at| half.x_range().contains(at.x)) {
                    let mut here = moved.r.clone();
                    here.interact_rect = half.with_min_x(left.min(half.right())).intersect(view);
                    tell(&inner, &here, &line.text);
                }
                painter.galley(pos2(left, middle - text.size().y / 2.0), text, p.text);
            }
            if !gap {
                inner.painter().vline(rect.center().x, rect.y_range(), Stroke::new(HAIRLINE, p.line));
            }
            if let Some(tooltip) = self.tooltip.as_ref().filter(|_| hovered) {
                let mut here = moved.r.clone();
                here.interact_rect = rect.intersect(view);
                tell(&inner, &here, &tooltip(i));
            }
        }
    }
}

/// The room of the old and of the new version.
fn halves(rect: Rect) -> [Rect; 2] {
    [rect.with_max_x(rect.center().x), rect.with_min_x(rect.center().x)]
}
