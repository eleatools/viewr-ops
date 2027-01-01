//! A live log.

use super::{Overrides, ViewResponse};
use crate::shared::{
    Axis, Controls, MILLISECOND, Span,
    draw::{self, HAIRLINE, free_height, free_width, inside, mono_font, one_line, row_height, small_font, tell, text_at, usable},
    grouped,
    menu::{Items, menu},
    rows::{Moved, Rows, widest, within},
    sizes::{Change, sizes},
};
use std::{ops::Range, sync::Arc};
use viewr::{
    Button, Highlight, Status, Theme,
    egui::{Align, Color32, Galley, Id, Layout, Rect, RichText, Role, Shape, Stroke, Ui, UiBuilder, WidgetInfo, pos2, vec2},
};

/// The height without anything that says otherwise, in lines.
const LINES: f32 = 12.0;
const NARROWEST: f32 = 80.0;
/// The space beside the button that goes to the end.
const AWAY: f32 = 8.0;

type Parts<'a> = Box<dyn Fn(usize) -> Vec<Range<usize>> + 'a>;
type Moment<'a> = Box<dyn Fn(usize) -> i128 + 'a>;

/// A live log: lines of text with their time, status and source, the newest at the bottom.
///
/// ```
/// # struct Entry { at: i128, unit: String, text: String }
/// # struct App { log: Vec<Entry>, chosen: Option<usize> }
/// # fn draw(ui: &mut viewr::egui::Ui, app: &mut App) {
/// use viewr_ops::{Axis, Stream};
///
/// let log = &app.log;
/// Stream::new(log.len(), |i| &log[i].text)
///     .at(Axis::clock(), |i| log[i].at)
///     .source(|i| &log[i].unit)
///     .select(&mut app.chosen)
///     .show(ui);
/// # }
/// ```
///
/// It follows the newest line until the user scrolls away or chooses a line. It then stays in place, says how many lines came since, and
/// follows again from the end. Only the lines on the screen are read, so there can be millions.
///
/// # Menus and searching
///
/// ```
/// # struct App { log: Vec<String>, find: String, chosen: Option<usize> }
/// # fn draw(ui: &mut viewr::egui::Ui, app: &mut App) {
/// use viewr::MenuItem;
/// use viewr_ops::Stream;
///
/// let (log, find) = (&app.log, &app.find);
/// Stream::new(log.len(), |i| &log[i])
///     .select(&mut app.chosen)
///     .highlight(|i| log[i].match_indices(find).map(|(at, found)| at..at + found.len()).collect())
///     .menu(|ui, line| {
///         if MenuItem::new("Copy").show(ui).clicked() {
///             ui.ctx().copy_text(log[*line].clone());
///         }
///     })
///     .show(ui);
/// # }
/// ```
///
/// Your app does the searching. To go to the next line that was found, choose it: it is brought into view.
///
/// # Text
///
/// Each line takes one row, with line breaks and hidden characters shown as dots. A tooltip shows more of one that is cut off.
///
/// # Keys
///
/// The arrows, Page Up, Page Down, Home and End choose a line, or scroll when lines cannot be chosen. Enter opens the chosen line, and
/// Ctrl+C copies it.
#[must_use = "nothing is drawn without `show`"]
pub struct Stream<'a, K = usize> {
    count: usize,
    text: Box<dyn Fn(usize) -> String + 'a>,
    at: Option<(Axis<'a>, Moment<'a>)>,
    status: Option<Box<dyn Fn(usize) -> Option<Status> + 'a>>,
    source: Option<Box<dyn Fn(usize) -> String + 'a>>,
    /// Given the place of a line, and how many were dropped before the first.
    key: Box<dyn Fn(usize, usize) -> K + 'a>,
    selected: Option<&'a mut Option<K>>,
    menu: Option<Items<'a, K>>,
    highlight: Option<Parts<'a>>,
    color: Option<Box<dyn Fn(usize) -> Option<Color32> + 'a>>,
    tooltip: Option<Box<dyn Fn(usize) -> String + 'a>>,
    follow: Option<&'a mut bool>,
    dropped: usize,
    range: Option<Span>,
    height: Option<f32>,
    empty: String,
    name: String,
    controls: Controls,
    sizes: Change<'a, StreamSizes>,
    over: Overrides,
}

view!(id ['a, K] Stream<'a, K>, StreamSizes);
controls!(['a, K] Stream<'a, K>);

sizes! {
    /// The sizes of what a [`Stream`] draws.
    StreamSizes {
        /// The space between two lines.
        line_gap: 3.0 / 0.5,
        /// The space between the parts of a line.
        between: 12.0,
        /// The space at both sides.
        side: 6.0,
        /// The most that the sources take, as a part of the width.
        sources: 0.22,
    }
}

impl<'a> Stream<'a> {
    /// This many lines, from the oldest to the newest. `text` gives one by its index.
    pub fn new<S: Into<String>>(count: usize, text: impl Fn(usize) -> S + 'a) -> Self {
        Self {
            count,
            text: Box::new(move |i| text(i).into()),
            at: None,
            status: None,
            source: None,
            key: Box::new(|i, dropped| i + dropped),
            selected: None,
            menu: None,
            highlight: None,
            color: None,
            tooltip: None,
            follow: None,
            dropped: 0,
            range: None,
            height: None,
            empty: String::new(),
            name: String::new(),
            controls: Controls::default(),
            sizes: None,
            over: Overrides::default(),
        }
    }
}

impl<'a, K> Stream<'a, K> {
    /// The key your app knows a line by, given its index. By default, that is its number, counted from the first line there ever was.
    /// Call this before [`select`](Self::select) and [`menu`](Self::menu).
    pub fn key<L>(self, key: impl Fn(usize) -> L + 'a) -> Stream<'a, L> {
        let Self {
            count,
            text,
            at,
            status,
            source,
            highlight,
            color,
            tooltip,
            follow,
            dropped,
            range,
            height,
            empty,
            name,
            controls,
            sizes,
            over,
            ..
        } = self;
        let key = Box::new(move |i, _| key(i));
        Stream {
            count,
            text,
            at,
            status,
            source,
            key,
            selected: None,
            menu: None,
            highlight,
            color,
            tooltip,
            follow,
            dropped,
            range,
            height,
            empty,
            name,
            controls,
            sizes,
            over,
        }
    }
    /// When each line was written, or where it is, and how to write that.
    pub fn at(mut self, axis: Axis<'a>, at: impl Fn(usize) -> i128 + 'a) -> Self {
        self.at = Some((axis, Box::new(at)));
        self
    }
    /// The status of a line, drawn as a mark before it.
    pub fn status(mut self, status: impl Fn(usize) -> Option<Status> + 'a) -> Self {
        self.status = Some(Box::new(status));
        self
    }
    /// Where a line comes from, such as a host or a program.
    pub fn source<S: Into<String>>(mut self, source: impl Fn(usize) -> S + 'a) -> Self {
        self.source = Some(Box::new(move |i| source(i).into()));
        self
    }
    /// Lets the user choose a line. Your app keeps its key.
    pub fn select(mut self, selected: &'a mut Option<K>) -> Self {
        self.selected = Some(selected);
        self
    }
    /// A menu that opens when a line is clicked with the secondary button, which chooses it too. `items` is given its key.
    pub fn menu(mut self, items: impl FnMut(&mut Ui, &K) + 'a) -> Self {
        self.menu = Some(Box::new(items));
        self
    }
    /// Marks parts of a line, such as what a search found. `parts` gives them as ranges of bytes of its text, like
    /// [`str::match_indices`] and most libraries for searching. It is asked for only for lines on the screen. When a part is cut off, the
    /// ellipsis is marked.
    pub fn highlight(mut self, parts: impl Fn(usize) -> Vec<Range<usize>> + 'a) -> Self {
        self.highlight = Some(Box::new(parts));
        self
    }
    /// The colour of the text of a line. `None` is that of other text.
    pub fn color(mut self, color: impl Fn(usize) -> Option<Color32> + 'a) -> Self {
        self.color = Some(Box::new(color));
        self
    }
    /// A tooltip for each line, by its index, in place of the text of one that is cut off. An empty one is not shown.
    pub fn tooltip<S: Into<String>>(mut self, tooltip: impl Fn(usize) -> S + 'a) -> Self {
        self.tooltip = Some(Box::new(move |i| tooltip(i).into()));
        self
    }
    /// Whether the newest line is followed, for an app that shows or sets that itself.
    pub fn follow(mut self, follow: &'a mut bool) -> Self {
        self.follow = Some(follow);
        self
    }
    /// How many older lines your app has dropped. With it, the lines in view stay in place when more are.
    pub fn dropped(mut self, dropped: usize) -> Self {
        self.dropped = dropped;
        self
    }
    /// Shows only the lines in this range, such as that of a [`Timeline`](crate::Timeline). `None` is all of them. The lines must be in
    /// order, and have a time from [`at`](Self::at).
    pub fn range(mut self, range: Option<Span>) -> Self {
        self.range = range;
        self
    }
    /// The height. By default, it fills what is there, or takes a dozen lines inside a scroll area.
    pub fn height(mut self, height: f32) -> Self {
        self.height = usable(height);
        self
    }
    /// What to say when there are no lines.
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

impl<K: PartialEq + Clone + Send + Sync + 'static> Stream<'_, K> {
    /// Draws the lines over the width there is.
    pub fn show(mut self, ui: &mut Ui) -> ViewResponse<K> {
        std::mem::take(&mut self.over).section(ui, |ui, t, id| self.draw(ui, t, id))
    }

    fn draw(mut self, ui: &mut Ui, t: &Arc<Theme>, id: Id) -> ViewResponse<K> {
        let (s, c) = (StreamSizes::of(t, self.sizes.take()), std::mem::take(&mut self.controls));
        let (p, small, mono) = (&t.palette, small_font(t), mono_font(t));
        let row = (row_height(ui, &t.text_font()).max(row_height(ui, &mono)) + t.scaled(s.line_gap)).ceil();
        let head = if self.at.as_ref().is_some_and(|(axis, _)| axis.day(0).is_some()) { row } else { 0.0 };
        let width = free_width(ui, t.scaled(NARROWEST));
        let height = self.height.or_else(|| free_height(ui)).unwrap_or(LINES * row + head).max(head + row);
        let (_, outer) = ui.allocate_space(vec2(width, height));

        let moment: Option<&dyn Fn(usize) -> i128> = self.at.as_ref().map(|(_, at)| &**at);
        let shown = within(self.count, moment, self.range);
        let view = Rect::from_min_max(pos2(outer.left(), outer.top() + head), outer.max);
        let (mut selected, mut items) = (self.selected.take(), self.menu.take());
        let rows = Rows {
            id,
            view,
            height: row,
            count: self.count,
            shown,
            dropped: self.dropped,
            key: &|i| (self.key)(i, self.dropped),
            text: &|i| self.line(i),
            sideways: false,
        };
        let (follow_id, end_id) = (id.with("follow"), id.with("end"));
        let mut follow = match &self.follow {
            Some(follow) => **follow,
            None => ui.data(|d| d.get_temp(follow_id)).unwrap_or(true),
        };
        let moved = rows.go(ui, &c, &mut selected, &items, &mut follow);
        let (r, body, top) = (&moved.r, moved.body, moved.top);
        // How many there were when it stopped following.
        let end = self.dropped + rows.shown.end;
        let before = ui.data(|d| d.get_temp::<usize>(end_id)).filter(|_| !follow).unwrap_or(end);
        ui.data_mut(|d| {
            d.insert_temp(end_id, before);
            d.insert_temp(follow_id, follow);
        });

        r.widget_info(|| {
            let line = moved.chosen.map(|at| self.line(at)).unwrap_or_default();
            WidgetInfo::labeled(Role::ListBox, ui.is_enabled(), format!("{} {line}", self.name))
        });
        if ui.is_rect_visible(outer) {
            self.lines(ui, t, &s, &rows, &moved, selected.is_some());
            if head > 0.0 && !rows.shown.is_empty() {
                // The day of the first line in view, as each line has only its time.
                let day =
                    self.at.as_ref().and_then(|(axis, at)| axis.day(at((rows.shown.start + top.ceil() as usize).min(rows.shown.end - 1))));
                let middle = pos2(outer.left() + t.scaled(s.side), outer.top() + head / 2.0);
                text_at(ui, middle, &day.unwrap_or_default(), small.clone(), p.muted, width);
                ui.painter().hline(outer.x_range(), view.top() - HAIRLINE / 2.0, Stroke::new(HAIRLINE, p.line));
            }
            if rows.shown.is_empty() {
                draw::nothing(ui, t, view, &self.empty);
            }
            draw::focus(ui, t, r, body);
        }
        if !follow && moved.extent.furthest() - top > 0.0 && self.resume(ui, t, id, body, end - before.min(end)) {
            follow = true;
            ui.data_mut(|d| d.insert_temp(follow_id, true));
            ui.ctx().request_repaint();
        }
        let there = |key: &K| rows.place(ui, id.with("menu"), key).is_some();
        menu(ui, r, moved.asked.map(rows.key), there, &mut items);
        let out = ViewResponse { selected: moved.selected, opened: moved.opened };
        if let Some(own) = &mut self.follow {
            **own = follow;
        }
        out
    }

    /// Draws the lines in view.
    fn lines(&self, ui: &mut Ui, t: &Theme, s: &StreamSizes, rows: &Rows<'_, K>, moved: &Moved<K>, selects: bool) {
        let (p, small, mono) = (&t.palette, small_font(t), mono_font(t));
        let (view, row, r) = (moved.body, rows.height, &moved.r);
        let inside = inside(ui, view);
        let (ui, side, between) = (&inside, t.scaled(s.side), t.scaled(s.between));
        let (Range { start: first, end: last }, above) = moved.seen(rows);
        let times = self.at.as_ref().map(|(axis, at)| {
            let time = |i| one_line(ui, &axis.time(at(i), MILLISECOND), mono.clone(), p.muted, view.width() / 2.0);
            (first..last).map(time).collect::<Vec<_>>()
        });
        let sources = self.source.as_ref().map(|source| {
            let source = |i| one_line(ui, &source(i), small.clone(), p.muted, view.width() * s.sources.min(1.0));
            (first..last).map(source).collect::<Vec<_>>()
        });
        let widest = |name: &str, texts: &Option<Vec<Arc<Galley>>>| {
            let now = texts.iter().flatten().map(|g| g.size().x).fold(0.0, f32::max);
            let widest = widest(ui, r.id.with(name), (view.width(), t.text_size), now);
            if widest > 0.0 { widest + between } else { 0.0 }
        };
        let (time, source) = (widest("time", &times), widest("source", &sources));
        let mark = if self.status.is_some() { t.text_size + between / 2.0 } else { 0.0 };
        let left = view.left() + side;
        for i in first..last {
            let rect = Rect::from_min_size(pos2(view.left(), view.top() + above + (i - first) as f32 * row), vec2(view.width(), row));
            let middle = rect.center().y;
            let hovered = moved.hovered == Some(i);
            // By its number, so that stripes stay with their lines when older ones are dropped.
            ui.painter().add(t.row(rect, i + self.dropped, moved.chosen == Some(i), hovered && selects));
            let place = |x: f32, text: &Galley| pos2(x, middle - text.size().y / 2.0);
            if let Some(time) = times.as_ref().map(|times| &times[i - first]) {
                ui.painter().galley(place(left, time), time.clone(), p.muted);
            }
            if let Some(status) = self.status.as_ref().and_then(|status| status(i)) {
                ui.painter().add(status.symbol(pos2(left + time + t.text_size / 2.0, middle), t.text_size, status.color(t)));
            }
            if let Some(source) = sources.as_ref().map(|sources| &sources[i - first]) {
                ui.painter().galley(place(left + time + mark, source), source.clone(), p.muted);
            }
            let from = left + time + mark + source;
            let text = (self.text)(i);
            let parts = self.highlight.as_ref().map(|parts| parts(i)).unwrap_or_default();
            let color = self.color.as_ref().and_then(|color| color(i)).unwrap_or(p.text);
            let shown = RichText::new(&text).font(t.text_font()).color(color);
            let shown = Highlight::new(shown, parts).layout(ui, view.right() - side - from);
            if hovered {
                let mut here = r.clone();
                here.interact_rect = rect.with_min_x(from).intersect(view);
                match &self.tooltip {
                    Some(tooltip) => tell(ui, &here, &tooltip(i)),
                    None if shown.elided => tell(ui, &here, &text),
                    None => {}
                }
            }
            ui.painter().galley(place(from, &shown), shown, color);
        }
    }

    /// The button that goes to the end, with how many lines came since.
    fn resume(&self, ui: &mut Ui, t: &Theme, id: Id, view: Rect, new: usize) -> bool {
        let text = if new > 0 { format!("↓ {}", grouped(new as u128)) } else { "↓".to_owned() };
        let place = UiBuilder::new().scope_id(id.with("resume")).max_rect(view.shrink(t.scaled(AWAY)));
        let mut ui = ui.new_child(place.layout(Layout::bottom_up(Align::Max)));
        // The lines behind it do not show through, as in some styles a button is only an outline.
        let behind = ui.painter().add(Shape::Noop);
        let r = Button::new(text).primary().show(&mut ui);
        ui.painter().set(behind, t.surface(r.rect, t.style.corner, t.palette.panel, Stroke::NONE));
        r.clicked()
    }

    /// A line in full, as it is copied.
    fn line(&self, i: usize) -> String {
        let at = self.at.as_ref().map(|(axis, at)| axis.moment(at(i), MILLISECOND));
        let source = self.source.as_ref().map(|source| source(i));
        [at, source, Some((self.text)(i))].into_iter().flatten().collect::<Vec<_>>().join("  ")
    }
}
