//! Events in lanes, along time or positions.

mod events;

pub use events::Events;

use super::Overrides;
use crate::shared::{
    Axis, Ruler, Scale, Span,
    draw::{HAIRLINE, ROUNDEST, STATUSES, hatch, one_line, ring, row_height, scaled, small_font, status_mark, text_at, usable},
    scroll::{self, Extent},
    zoom::{self, Shown},
};
use events::Found;
use std::sync::Arc;
use viewr::{
    Theme,
    egui::{
        Color32, CursorIcon, Id, Key, Modifiers, PointerButton, Pos2, Rect, Role, Sense, Shape, Stroke, Ui, UiBuilder, UiKind, WidgetInfo,
        epaint::CubicBezierShape, pos2, vec2,
    },
    tooltip,
};

/// The height of a row and of what is on it, and the room above and below the rows of a lane.
const ROW: f32 = 22.0;
const BAR: f32 = 15.0;
const LANE: f32 = 5.0;
/// The most of the width that the names of the lanes take, and the space beside them.
const NAMES: f32 = 0.3;
const BESIDE: f32 = 10.0;
/// Events that start closer together than this are drawn as one mark.
const APART: f32 = 4.0;
/// Something that only happened is drawn this far from its middle to its edge, and at least so when others are near.
const MOMENT: f32 = 5.0;
const SMALLEST: f32 = 2.5;
/// A bar is outlined and filled lightly from this width on, and has room for its label from this one on.
const WIDE: f32 = 7.0;
const LABELLED: f32 = 30.0;
/// How far the inside of a bar is from its colour to the background.
const INSIDE: f32 = 0.68;
/// Space before a label, and the least room for one beside its mark.
const PAD: f32 = 5.0;
const LABEL_ROOM: f32 = 36.0;
/// The line over a mark that stands for several events: its thickness and the space below it.
const CAP: f32 = 1.5;
const CAP_GAP: f32 = 1.5;
/// The width of the line around the event that is chosen, and the room outside it.
const CHOSEN: f32 = 2.0;
const CHOSEN_ROOM: f32 = 2.0;
/// How near the pointer must be to a mark.
const REACH: f32 = 3.0;
/// The space at both ends, as one part of so many of all there is.
const ENDS: u128 = 50;
/// The size of the head of a link, and the least it bends.
const HEAD: f32 = 6.0;
const BEND: f32 = 18.0;
/// How strong links and the hatching of gaps are.
const LINK: f32 = 0.8;
const GAP: f32 = 0.9;

type Text<'a> = Option<Box<dyn Fn(usize) -> String + 'a>>;

/// A row of a [`Timeline`], such as a host, a user or a source, with its events.
///
/// An event has a key, by which your app knows it, such as its number in a database. Without a [`key`](Self::key) that is its place in
/// the lane, which suits a timeline with a single one.
#[must_use = "a lane is drawn by a `Timeline`"]
pub struct Lane<'a, K = usize> {
    name: String,
    events: &'a Events,
    key: Box<dyn Fn(usize) -> K + 'a>,
    label: Text<'a>,
    text: Text<'a>,
    color: Option<Color32>,
    gaps: &'a [Span],
}

impl<'a> Lane<'a> {
    /// A lane with these events.
    pub fn new(name: impl Into<String>, events: &'a Events) -> Self {
        Self { name: name.into(), events, key: Box::new(|event| event), label: None, text: None, color: None, gaps: &[] }
    }
}

impl<'a, K> Lane<'a, K> {
    /// What your app knows each event by, given its place. The keys of all lanes should differ.
    pub fn key<L>(self, key: impl Fn(usize) -> L + 'a) -> Lane<'a, L> {
        let Self { name, events, label, text, color, gaps, .. } = self;
        Lane { name, events, key: Box::new(key), label, text, color, gaps }
    }
    /// What to write on each event, or beside it, where there is room. It is asked for only there.
    pub fn label<S: Into<String>>(mut self, label: impl Fn(usize) -> S + 'a) -> Self {
        self.label = Some(Box::new(move |event| label(event).into()));
        self
    }
    /// What else to say about an event under the pointer, after its label and when it was.
    pub fn text<S: Into<String>>(mut self, text: impl Fn(usize) -> S + 'a) -> Self {
        self.text = Some(Box::new(move |event| text(event).into()));
        self
    }
    /// The colour of its events, in place of the accent. Those with a status have the colour of that.
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }
    /// Where nothing is known, such as while a source was switched off. That is hatched, so that it does not look as if nothing happened.
    pub fn gaps(mut self, gaps: &'a [Span]) -> Self {
        self.gaps = gaps;
        self
    }
}

/// An arrow from one event to the start of another that it led to, in a [`Timeline`]. It leaves from the end of the first, or from its
/// middle when that still goes on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Link {
    from: (usize, usize),
    to: (usize, usize),
}

impl Link {
    /// From one event to another. Each is given by the place of its lane and its place in that lane, both from 0.
    pub fn new(from: (usize, usize), to: (usize, usize)) -> Self {
        Self { from, to }
    }
}

/// What the user did in a [`Timeline`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct TimelineResponse<K> {
    /// The user zoomed or moved, so that another range is shown.
    pub moved: bool,
    /// The user chose another event, or none.
    pub selected: bool,
    /// The event that was double-clicked, or the chosen one when Enter was pressed.
    pub opened: Option<K>,
}

/// Events in lanes: what happened, when, for how long, and what led to what.
///
/// ```
/// # struct Login { id: u64, user: String }
/// # struct App { logins: Vec<Login>, events: viewr_ops::Events, shown: Option<viewr_ops::Span>, chosen: Option<u64> }
/// # fn draw(ui: &mut viewr::egui::Ui, app: &mut App) {
/// use viewr_ops::{Axis, Lane, Timeline};
///
/// let logins = &app.logins;
/// let lanes = [Lane::new("Logins", &app.events).key(|i| logins[i].id).label(|i| &logins[i].user)];
/// let timeline = Timeline::new(&lanes).axis(Axis::clock()).range(&mut app.shown).select(&mut app.chosen).show(ui);
/// if let Some(login) = timeline.opened { /* show more about it */ }
/// # }
/// ```
///
/// Your app makes the [`Events`] of a lane once, and after that a million of them are as quick to draw as a hundred.
///
/// # What is drawn
///
/// An event that lasted is a bar, and one that only happened is a mark. Those with a status have its colour, and a warning and an error
/// a shape of their own. Events too close together to tell apart are drawn as one mark with a line above it. It has the status of the most
/// serious one, so an error is seen however far out you zoom, and says how many there are.
///
/// # Moving around
///
/// Dragging moves along, and Ctrl and the wheel, or two fingers, zoom. A click chooses an event, and one beside them chooses none. A
/// double-click opens an event, zooms in on several that share a mark, and beside them shows everything. With the keyboard, the left
/// and right arrows move, plus and minus zoom, Home shows everything, the up and down arrows choose the event before or after in the
/// same lane, and Enter opens it.
#[must_use = "nothing is drawn without `show`"]
pub struct Timeline<'a, K = usize> {
    lanes: &'a [Lane<'a, K>],
    axis: Axis<'a>,
    whole: Option<Span>,
    range: Option<&'a mut Option<Span>>,
    selected: Option<&'a mut Option<K>>,
    links: &'a [Link],
    side: Option<f32>,
    height: Option<f32>,
    empty: String,
    name: String,
    over: Overrides,
}

view!(id ['a, K] Timeline<'a, K>);

/// A mark as it is drawn.
struct Mark {
    lane: usize,
    found: Found,
    rect: Rect,
    /// The free space after it.
    room: f32,
}

impl<'a, K: PartialEq + Clone + Send + Sync + 'static> Timeline<'a, K> {
    /// A timeline with these lanes, from top to bottom.
    pub fn new(lanes: &'a [Lane<'a, K>]) -> Self {
        Self {
            lanes,
            axis: Axis::default(),
            whole: None,
            range: None,
            selected: None,
            links: &[],
            side: None,
            height: None,
            empty: String::new(),
            name: String::new(),
            over: Overrides::default(),
        }
    }
    /// What the values are, such as [`Axis::clock`]. Without it, they are positions.
    pub fn axis(mut self, axis: Axis<'a>) -> Self {
        self.axis = axis;
        self
    }
    /// All there is to show. Without it, that is from the first event to the last. Give it to views that share a range, so that everything
    /// is the same in each.
    pub fn whole(mut self, whole: impl Into<Span>) -> Self {
        self.whole = Some(whole.into());
        self
    }
    /// The range that is shown, which your app keeps. `None` is everything. Without this, the timeline keeps its own.
    pub fn range(mut self, range: &'a mut Option<Span>) -> Self {
        self.range = Some(range);
        self
    }
    /// Lets the user choose an event. Your app keeps its key.
    pub fn select(mut self, selected: &'a mut Option<K>) -> Self {
        self.selected = Some(selected);
        self
    }
    /// Arrows between events.
    pub fn links(mut self, links: &'a [Link]) -> Self {
        self.links = links;
        self
    }
    /// The width of the names at the left, so that views above each other line up. Without it, that is what the names need.
    pub fn side(mut self, width: f32) -> Self {
        self.side = usable(width);
        self
    }
    /// The most height it takes, with its axis. More lanes than fit are scrolled. Without it, that is the height there is, or that of all
    /// its lanes inside something that scrolls already.
    pub fn height(mut self, height: f32) -> Self {
        self.height = usable(height);
        self
    }
    /// What to say when there are no lanes.
    pub fn empty(mut self, text: impl Into<String>) -> Self {
        self.empty = text.into();
        self
    }
    /// What it shows, for screen readers.
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    /// Draws the timeline over the width there is.
    pub fn show(mut self, ui: &mut Ui) -> TimelineResponse<K> {
        std::mem::take(&mut self.over).section(ui, |ui, t, id| self.draw(ui, t, id))
    }

    fn draw(mut self, ui: &mut Ui, t: &Arc<Theme>, id: Id) -> TimelineResponse<K> {
        let mut out = TimelineResponse { moved: false, selected: false, opened: None };
        let (p, small) = (&t.palette, small_font(t));
        let (row, pad) = (scaled(t, ROW).max(row_height(ui, &small) + 2.0), scaled(t, LANE));
        // Where each lane starts, and where the last one ends.
        let mut tops = vec![0.0_f32];
        for lane in self.lanes {
            tops.push(tops[tops.len() - 1] + lane.events.rows() as f32 * row + 2.0 * pad);
        }
        let all = tops[self.lanes.len()].max(row + 2.0 * pad);
        let ruler = Ruler::height(ui, t);
        let scrolls = || ui.stack().iter().any(|s| s.kind() == Some(UiKind::ScrollArea));
        let most = self.height.or_else(|| if scrolls() { None } else { usable(ui.available_height()) }).unwrap_or(f32::INFINITY);
        let height = all.min((most - ruler).max(row + 2.0 * pad));
        let width = usable(ui.available_width()).unwrap_or(0.0).max(scaled(t, 4.0 * LABELLED));
        let (_, outer) = ui.allocate_space(vec2(width, height + ruler));

        let widest = self.lanes.iter().map(|l| one_line(ui, &l.name, t.text_font(), p.text, width * NAMES).size().x).fold(0.0, f32::max);
        let needed = if widest > 0.0 { (widest + scaled(t, BESIDE)).ceil() } else { 0.0 };
        let names = self.side.unwrap_or(needed).min(width / 2.0);
        let bar = if all > height + 0.5 { scroll::room(t) } else { 0.0 };
        let plot = Rect::from_min_max(outer.min + vec2(names, 0.0), pos2(outer.right() - bar, outer.top() + height));
        let r = ui.interact(plot, id, Sense::click_and_drag());

        let whole = self.all();
        let mut shown = Shown::new(ui, id, self.range.take());
        let scale = |range: Option<Span>| Scale { span: range.unwrap_or(whole), left: plot.left(), right: plot.right() };
        let to = zoom::navigate(ui, &r, scale(shown.range), shown.range, whole, true);
        out.moved |= shown.set(ui, to);

        // The event that is chosen, wherever it is, and what the keys choose instead.
        let mut chosen = self.selected.as_ref().and_then(|key| (**key).clone()).and_then(|key| self.find(ui, id, key));
        let extent = Extent { all: all.into(), seen: height.into(), unit: 1.0 };
        let mut top: f64 = ui.data(|d| d.get_temp(id.with("top"))).unwrap_or_default();
        let known = id.with("known");
        let mut bring = chosen != ui.data(|d| d.get_temp(known)).unwrap_or_default();
        if r.has_focus() {
            let (steps, open) = ui.input_mut(|i| {
                let mut count = |key| i.count_and_consume_key(Modifiers::NONE, key) as i32;
                let steps = count(Key::ArrowDown) - count(Key::ArrowUp);
                (steps, count(Key::Enter) > 0)
            });
            if steps != 0 && self.selected.is_some() {
                let from = scale(shown.range).span.start();
                let first = || self.lanes.iter().enumerate().find_map(|(i, lane)| Some((i, lane.events.from(from)?)));
                let beside = |(lane, event): (usize, usize)| Some((lane, self.lanes[lane].events.beside(event, steps > 0)?));
                if let Some(at) = chosen.map_or_else(first, beside) {
                    (chosen, bring) = (Some(at), true);
                    out.selected |= self.choose(chosen);
                    // It is shown, wherever that is.
                    let (now, event) = (scale(shown.range).span, self.span(at));
                    if !now.contains(event.start()) {
                        let start = event.start().saturating_sub_unsigned(now.len() / 2);
                        out.moved |= shown.set(ui, zoom::moved(now, start, whole));
                    }
                }
            }
            if open {
                out.opened = chosen.map(|at| self.key(at));
            }
        }
        if let (Some((lane, _)), true) = (chosen, bring) {
            scroll::reveal(&mut top, extent, tops[lane].into(), tops[lane + 1].into());
        }
        let beside = Rect::from_min_max(pos2(plot.right(), plot.top()), pos2(outer.right(), plot.bottom()));
        scroll::scroll(ui, t, id, (Rect::from_min_max(outer.min, plot.max), beside), extent, &mut top);
        ui.data_mut(|d| d.insert_temp(id.with("top"), top));

        let scale = scale(shown.range);
        r.widget_info(|| {
            let event = chosen.map(|at| format!(", {}", self.say(at, scale))).unwrap_or_default();
            WidgetInfo::labeled(Role::Canvas, ui.is_enabled(), format!("{} {}{event}", self.name, self.axis.describe(scale.span)))
        });
        if !ui.is_rect_visible(outer) {
            ui.data_mut(|d| d.insert_temp(known, chosen));
            return out;
        }

        let y = |lane: usize| plot.top() + tops[lane] - top as f32;
        let ruler = Ruler::new(ui, t, &self.axis, scale);
        ruler.grid(ui, t, plot.y_range());
        let marks = {
            let mut names = ui.new_child(UiBuilder::new().max_rect(outer));
            names.shrink_clip_rect(Rect::from_min_max(outer.min, plot.max));
            let mut inside = ui.new_child(UiBuilder::new().max_rect(plot));
            inside.shrink_clip_rect(plot);
            let (names, inside) = (&names, &inside);
            let seen = (0..self.lanes.len()).filter(|i| y(*i) < plot.bottom() && y(i + 1) > plot.top());
            let mut marks = Vec::new();
            for i in seen {
                let lane = &self.lanes[i];
                let (from, to) = (y(i), y(i + 1));
                names.painter().hline(outer.left()..=plot.right(), to - HAIRLINE / 2.0, Stroke::new(HAIRLINE, p.line));
                let middle = pos2(outer.left(), from + pad + row / 2.0);
                text_at(names, middle, &lane.name, t.text_font(), p.text, plot.left() - outer.left() - scaled(t, BESIDE));
                for gap in lane.gaps {
                    let gap = Rect::from_x_y_ranges(scale.x(gap.start())..=scale.x(gap.end()), from..=to);
                    hatch(inside, gap, p.line.gamma_multiply(GAP));
                }
                for row_at in 0..lane.events.rows() {
                    let middle = from + pad + (row_at as f32 + 0.5) * row;
                    if (middle - row..middle + row).contains(&plot.top()) || inside.clip_rect().expand(row).y_range().contains(middle) {
                        self.marks(t, i, row_at, middle, scale, &mut marks);
                    }
                }
            }
            let middle = |(lane, event): (usize, usize)| y(lane) + pad + (self.lanes[lane].events.row_of(event) as f32 + 0.5) * row;
            self.arrows(inside, t, scale, chosen, &middle);
            // The most serious go on top.
            marks.sort_by_key(|m| m.found.severity);
            marks.iter().for_each(|mark| self.mark(inside, t, mark));
            if let Some(at) = chosen {
                let rect = place(t, scale, self.span(at), middle(at));
                let (stroke, room) = (Stroke::new(scaled(t, CHOSEN), p.text), scaled(t, CHOSEN_ROOM) + scaled(t, CHOSEN));
                // Drawn itself too, as others may be in front of it.
                let events = &self.lanes[at.0].events;
                let found = Found { event: at.1, severity: events.severity(at.1), count: 1, more: false, span: self.span(at) };
                self.mark(inside, t, &Mark { lane: at.0, found, rect, room: 0.0 });
                inside.painter().add(t.surface(rect.expand(room), t.style.corner.min(ROUNDEST), Color32::TRANSPARENT, stroke));
            }
            marks
        };
        ruler.draw(ui, t, plot.bottom());
        if self.lanes.is_empty() && !self.empty.is_empty() {
            let text = one_line(ui, &self.empty, t.text_font(), p.muted, plot.width());
            ui.painter().galley(plot.center() - text.size() / 2.0, text, p.muted);
        }
        if r.has_focus() {
            ui.painter().add(t.surface(plot, t.style.corner.min(ROUNDEST), Color32::TRANSPARENT, ring(t)));
        }

        // The most serious one that the pointer is on.
        let under = |at: Pos2| marks.iter().rev().find(|m| m.rect.expand(scaled(t, REACH)).contains(at));
        if r.clicked() {
            r.request_focus();
        }
        let clicked = r.clicked_by(PointerButton::Primary).then(|| r.interact_pointer_pos()).flatten().map(under);
        if let Some(mark) = clicked {
            let at = mark.map(|m| (m.lane, m.found.event));
            if r.double_clicked() {
                match mark {
                    Some(m) if m.found.count > 1 => {
                        // Around all of them. The same ones may still share a mark, when they happened at the same moment.
                        let len = (m.found.span.len() / 2).max(self.axis.around().min(scale.span.len() / 4)).max(1);
                        let near =
                            Span::new(m.found.span.start().saturating_sub_unsigned(len), m.found.span.end().saturating_add_unsigned(len));
                        out.moved |= near.len() < scale.span.len() && shown.set(ui, Some(near));
                    }
                    Some(_) => out.opened = at.map(|at| self.key(at)),
                    None => out.moved |= shown.set(ui, None),
                }
            }
            if self.selected.is_some() {
                out.selected |= self.choose(at);
                chosen = at;
            }
        }
        ui.data_mut(|d| d.insert_temp(known, chosen));
        if let Some(mark) = r.hover_pos().filter(|_| !r.dragged()).and_then(under) {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            let mut here = r.clone();
            here.interact_rect = mark.rect.intersect(plot);
            tooltip(ui, &here, self.tell(mark, scale));
        } else if r.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        }
        if out.moved || out.selected {
            ui.ctx().request_repaint();
        }
        out
    }

    /// All there is, with some space at both ends unless the app says what that is.
    fn all(&self) -> Span {
        if let Some(whole) = self.whole.filter(|w| !w.is_empty()) {
            return whole;
        }
        let join = |a: Span, b: Span| Span::new(a.start().min(b.start()), a.end().max(b.end()));
        let events = self.lanes.iter().filter_map(|l| l.events.whole()).reduce(join).unwrap_or(Span::moment(0));
        let space = if events.is_empty() { self.axis.around() } else { (events.len() / ENDS).max(1) };
        Span::new(events.start().saturating_sub_unsigned(space), events.end().saturating_add_unsigned(space))
    }

    fn key(&self, (lane, event): (usize, usize)) -> K {
        (self.lanes[lane].key)(event)
    }
    fn span(&self, (lane, event): (usize, usize)) -> Span {
        self.lanes[lane].events.span(event).unwrap_or(Span::moment(0))
    }

    /// Chooses an event, or none. Returns whether that is another one.
    fn choose(&mut self, at: Option<(usize, usize)>) -> bool {
        let key = at.map(|at| self.key(at));
        let Some(selected) = &mut self.selected else { return false };
        let other = **selected != key;
        **selected = key;
        other
    }

    /// The lane and place of the event with this key. One that was found is quick to find again while it stays there. One that is missing
    /// is looked for everywhere each time, as it can come back at any place.
    fn find(&self, ui: &Ui, id: Id, key: K) -> Option<(usize, usize)> {
        let id = id.with("place");
        let there = |(lane, event): (usize, usize)| self.lanes.get(lane).is_some_and(|l| event < l.events.len() && (l.key)(event) == key);
        let known = ui.data(|d| d.get_temp(id)).filter(|at| there(*at));
        if known.is_some() {
            return known;
        }
        let within = |(i, lane): (usize, &Lane<'_, K>)| (0..lane.events.len()).find(|e| (lane.key)(*e) == key).map(|e| (i, e));
        let at = self.lanes.iter().enumerate().find_map(within)?;
        ui.data_mut(|d| d.insert_temp(id, at));
        Some(at)
    }

    /// Finds what to draw on a row.
    fn marks(&self, t: &Theme, lane: usize, row: usize, middle: f32, scale: Scale, out: &mut Vec<Mark>) {
        let from = out.len();
        for found in self.lanes[lane].events.found(row, scale, scaled(t, APART)) {
            let mut rect = place(t, scale, found.span, middle);
            if found.count > 1 {
                let left = scale.x(found.span.start());
                let right = scale.x(found.span.end()).max(left + scaled(t, APART) - HAIRLINE);
                rect = Rect::from_x_y_ranges(left..=right, rect.y_range());
            }
            out.push(Mark { lane, found, rect, room: f32::INFINITY });
        }
        for i in from..out.len().saturating_sub(1) {
            let (next, several) = (out[i + 1].rect, out[i + 1].found.count > 1);
            let mark = &mut out[i];
            // Without a pause between them, those of several are drawn without a gap.
            if several && mark.found.count > 1 && next.left() - mark.rect.right() < scaled(t, APART) / 2.0 {
                mark.rect.max.x = next.left();
            }
            mark.room = next.left() - mark.rect.right();
            // Marks of moments that are near each other shrink rather than cover each other.
            if mark.found.count == 1 && mark.found.span.is_empty() && mark.room < 0.0 {
                let by = (-mark.room / 2.0).min(mark.rect.width() / 2.0 - scaled(t, SMALLEST)).max(0.0);
                mark.rect = mark.rect.shrink(by);
            }
        }
    }

    fn mark(&self, ui: &Ui, t: &Theme, mark: &Mark) {
        let (lane, found, rect, p) = (&self.lanes[mark.lane], mark.found, mark.rect, &t.palette);
        let status = STATUSES[found.severity];
        let color = status.map_or(lane.color.unwrap_or(p.accent), |s| s.color(t));
        let (painter, seen, pad) = (ui.painter(), ui.clip_rect(), scaled(t, PAD));
        if !rect.expand2(vec2(scaled(t, MOMENT), 0.0)).intersects(seen) && mark.room <= 0.0 {
            return;
        }
        let beside = |text: &str| {
            let room = mark.room.min(seen.right() - rect.right()) - 2.0 * pad;
            if room > scaled(t, LABEL_ROOM) && rect.right() > seen.left() {
                text_at(ui, pos2(rect.right() + pad, rect.center().y), text, small_font(t), p.muted, room);
            }
        };
        if found.count > 1 {
            painter.rect_filled(rect, 0.0, color);
            let (cap, gap) = (scaled(t, CAP), scaled(t, CAP_GAP));
            let above = rect.top() - gap;
            painter.rect_filled(Rect::from_x_y_ranges(rect.x_range(), above - cap..=above), 0.0, color);
            beside(&count(found));
        } else if found.span.is_empty() {
            painter.add(status_mark(status, rect.center(), rect.width() / 2.0, color));
            if mark.room > pad
                && let Some(label) = &lane.label
            {
                beside(&label(found.event));
            }
        } else if rect.width() < scaled(t, WIDE) {
            painter.rect_filled(rect, 0.0, color);
        } else {
            // No longer than needed, as the corners of one that goes far beyond the edges are not seen.
            let shape = rect.intersect(seen.expand(scaled(t, 2.0 * ROW)));
            let fill = color.lerp_to_gamma(p.panel, INSIDE);
            painter.add(t.surface(shape, t.style.corner.min(ROUNDEST), fill, Stroke::new(HAIRLINE, color)));
            let mut left = rect.left().max(seen.left()) + pad;
            if found.severity >= SERIOUS {
                let r = scaled(t, MOMENT) * 0.8;
                painter.add(status_mark(status, pos2(left + r, rect.center().y), r, color));
                left += 2.0 * r + pad;
            }
            let room = rect.right().min(seen.right()) - left - pad;
            if room > scaled(t, LABEL_ROOM)
                && let Some(label) = &lane.label
            {
                text_at(ui, pos2(left, rect.center().y), &label(found.event), small_font(t), p.text, room);
            }
        }
    }

    fn arrows(&self, ui: &Ui, t: &Theme, scale: Scale, chosen: Option<(usize, usize)>, middle: &dyn Fn((usize, usize)) -> f32) {
        let seen = ui.clip_rect();
        let there = |(lane, event): (usize, usize)| self.lanes.get(lane).is_some_and(|l| event < l.events.len());
        for link in self.links.iter().filter(|link| there(link.from) && there(link.to)) {
            let (first, second) = (self.span(link.from), self.span(link.to));
            let to = pos2(scale.x(second.start()) - scaled(t, MOMENT), middle(link.to));
            // From the end of the first, or from the inside of one that still goes on when the second begins.
            let (left, right) = (scale.x(first.start()), scale.x(first.end()));
            let from = pos2(if first.end() > second.start() { (to.x - scaled(t, BEND)).max(left) } else { right }, middle(link.from));
            let bend = ((to.x - from.x).abs() / 2.0).clamp(scaled(t, BEND), seen.width().max(scaled(t, BEND)));
            if !Rect::from_two_pos(from, to).expand2(vec2(bend, HEAD)).intersects(seen) {
                continue;
            }
            let lit = chosen.is_some_and(|at| at == link.from || at == link.to);
            let color = if lit { t.palette.accent } else { t.palette.muted.gamma_multiply(LINK) };
            let stroke = Stroke::new(if lit { CHOSEN } else { HAIRLINE }, color);
            let head = scaled(t, HEAD);
            let end = to - vec2(head, 0.0);
            let points = [from, from + vec2(bend, 0.0), end - vec2(bend, 0.0), end];
            ui.painter().add(CubicBezierShape::from_points_stroke(points, false, Color32::TRANSPARENT, stroke));
            let corners = vec![to, end + vec2(0.0, -head / 2.0), end + vec2(0.0, head / 2.0)];
            ui.painter().add(Shape::convex_polygon(corners, color, Stroke::NONE));
        }
    }

    /// An event in words: its label and when it was.
    fn say(&self, at: (usize, usize), scale: Scale) -> String {
        let (lane, span) = (&self.lanes[at.0], self.span(at));
        let label = lane.label.as_ref().map(|label| label(at.1) + "\n").unwrap_or_default();
        if span.is_empty() {
            // As exact as can be seen.
            let exact = i128::try_from(scale.span.len() / (scale.right - scale.left).max(1.0) as u128).unwrap_or(i128::MAX);
            format!("{label}{}", self.axis.moment(span.start(), 10_i128.pow(exact.max(1).ilog10())))
        } else {
            format!("{label}{} ({})", self.axis.describe(span), self.axis.length(span))
        }
    }

    /// What is said about the mark under the pointer.
    fn tell(&self, mark: &Mark, scale: Scale) -> String {
        let (lane, event) = (&self.lanes[mark.lane], mark.found.event);
        let said = self.say((mark.lane, event), scale);
        if mark.found.count > 1 {
            return format!("{}\n{}\n\n{said}", count(mark.found), self.axis.describe(mark.found.span));
        }
        match &lane.text {
            Some(text) => format!("{said}\n{}", text(event)),
            None => said,
        }
    }
}

/// From this severity on, an event has a shape of its own.
const SERIOUS: usize = 3;

/// How many events a mark stands for, written so that it needs no words.
fn count(found: Found) -> String {
    format!("× {}{}", crate::shared::grouped(found.count as u128), if found.more { "+" } else { "" })
}

/// Where an event is drawn, on a row with this middle.
fn place(t: &Theme, scale: Scale, span: Span, middle: f32) -> Rect {
    let (left, right) = (scale.x(span.start()), scale.x(span.end()));
    if span.is_empty() {
        return Rect::from_center_size(pos2(left, middle), vec2(1.0, 1.0) * 2.0 * scaled(t, MOMENT));
    }
    let half = scaled(t, BAR) / 2.0;
    Rect::from_min_max(pos2(left, middle - half), pos2(right.max(left + scaled(t, 2.0)), middle + half))
}
