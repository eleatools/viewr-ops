//! Bytes, in hexadecimal and as text.

use super::Overrides;
use crate::shared::{
    DataColors, Span,
    draw::{HAIRLINE, ROUNDEST, mono_font, one_line, ring, row_height, scaled, small_font, usable},
    grouped,
    scroll::{self, Extent},
};
use std::{fmt::Write, sync::Arc};
use viewr::{
    Theme,
    egui::{
        Color32, CursorIcon, Event, EventFilter, Id, Key, Modifiers, PointerButton, Pos2, Rect, Response, Role, Sense, Ui, UiBuilder,
        UiKind, WidgetInfo, pos2,
        text::{LayoutJob, TextFormat},
        vec2,
    },
    tooltip,
};

/// How many bytes a row can have when that goes by the width, and the most it has at all.
const WIDTHS: [u64; 3] = [32, 16, 8];
const WIDEST: u64 = 64;
/// Bytes are in groups of so many, with one more character between them.
const GROUP: u64 = 8;
const GROUP_GAP: f32 = 1.0;
/// The space between the columns, in characters, and above and below a row in points.
const BETWEEN: f32 = 2.0;
const ABOVE: f32 = 4.0;
const SIDE: f32 = 4.0;
/// The fewest digits of an address, and the digits of a byte with the space after it.
const DIGITS: usize = 8;
const BYTE: f32 = 3.0;
/// The least room for the names of regions, in characters.
const NAMES: f32 = 14.0;
/// The most height without anything that says otherwise, in rows.
const ROWS: f32 = 16.0;
/// How strongly the bytes of a region are tinted, and what is chosen.
const TINT: f32 = 0.20;
const CHOSEN: f32 = 0.45;
const UNDERLINE: f32 = 2.0;
/// The most bytes that there can be: further down, the places of rows would no longer be exact.
const LONGEST: u64 = 1 << 56;
/// The most bytes that are copied at once.
const MOST_COPIED: u64 = 1 << 20;

/// A named part of what a [`HexView`] shows, such as a header.
#[derive(Debug, Clone, PartialEq)]
#[must_use = "a region is drawn by a `HexView`"]
pub struct Region {
    span: Span,
    name: String,
    color: Option<Color32>,
}

impl Region {
    /// The bytes at these addresses, under this name.
    pub fn new(span: impl Into<Span>, name: impl Into<String>) -> Self {
        Self { span: span.into(), name: name.into(), color: None }
    }
    /// Its colour. Without it, each region has one of [`DataColors`], by its place.
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }
}

/// The bytes of a file, of memory or of a packet, in hexadecimal and as text.
///
/// ```
/// # struct App { packet: Vec<u8>, chosen: Option<viewr_ops::Span> }
/// # fn draw(ui: &mut viewr::egui::Ui, app: &mut App) {
/// use viewr_ops::{HexView, Region};
///
/// let packet = &app.packet;
/// let regions = [Region::new(0..14, "Ethernet"), Region::new(14..34, "IPv4")];
/// HexView::new(packet.len() as u64, |i| packet[i as usize]).regions(&regions).select(&mut app.chosen).show(ui);
/// # }
/// ```
///
/// Only the bytes on the screen are asked for, so it shows a file or the memory of a process of any size, up to 2⁵⁶ bytes from the
/// [`start`](HexView::start). Those that cannot be read are given as `None`, and shown as such.
///
/// # Choosing bytes
///
/// Dragging chooses bytes, and Shift extends that to where you click. A double-click chooses a whole region, and so does a click on its
/// name. With the keyboard, the arrows move, with Shift they extend, Page Up, Page Down, Home and End go further, and Ctrl+A chooses
/// everything. Ctrl+C copies the bytes in hexadecimal, a million at most.
#[must_use = "nothing is drawn without `show`"]
pub struct HexView<'a> {
    len: u64,
    byte: Box<dyn Fn(u64) -> Option<u8> + 'a>,
    start: u64,
    regions: &'a [Region],
    selected: Option<&'a mut Option<Span>>,
    per_row: Option<u64>,
    height: Option<f32>,
    empty: String,
    name: String,
    over: Overrides,
}

view!(id ['a] HexView<'a>);

/// Where the user started to choose, and where that has got to: places from 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Held {
    from: u64,
    to: u64,
}

/// Where the parts of a row are, in points.
struct Layout {
    per_row: u64,
    /// The width of a character.
    one: f32,
    row: f32,
    body: Rect,
    hex: f32,
    text: f32,
    /// Where the names start, when they have room.
    names: Option<f32>,
    top: f64,
}

impl Layout {
    /// The space before a byte of a row in the first column, without that of a column.
    fn gaps(&self, column: u64) -> f32 {
        (column / GROUP) as f32 * GROUP_GAP
    }
    fn hex(&self, column: u64) -> f32 {
        self.hex + (column as f32 * BYTE + self.gaps(column)) * self.one
    }
    fn y(&self, row: u64) -> f32 {
        self.body.top() + ((row as f64 - self.top) * f64::from(self.row)) as f32
    }

    /// The byte at a place, or the nearest one.
    fn at(&self, at: Pos2, len: u64) -> u64 {
        let row = (self.top + f64::from((at.y - self.body.top()) / self.row)).max(0.0) as u64;
        let near = |x: &dyn Fn(u64) -> f32| (0..self.per_row).rev().find(|c| x(*c) <= at.x).unwrap_or(0);
        let column = if at.x < self.text - BETWEEN / 2.0 * self.one {
            near(&|column| self.hex(column) - self.one / 2.0)
        } else {
            near(&|column| self.text + column as f32 * self.one)
        };
        row.saturating_mul(self.per_row).saturating_add(column).min(len.saturating_sub(1))
    }
    /// Whether a place is on the bytes, and not on the addresses or the names.
    fn on_bytes(&self, at: Pos2) -> bool {
        at.x >= self.hex - self.one && at.x < self.text + (self.per_row + 1) as f32 * self.one
    }
}

impl<'a> HexView<'a> {
    /// This many bytes. `byte` gives one by its place from 0: a `u8`, or an `Option<u8>` that is `None` for one that cannot be read.
    pub fn new<B: Into<Option<u8>>>(len: u64, byte: impl Fn(u64) -> B + 'a) -> Self {
        Self {
            len: len.min(LONGEST),
            byte: Box::new(move |i| byte(i).into()),
            start: 0,
            regions: &[],
            selected: None,
            per_row: None,
            height: None,
            empty: String::new(),
            name: String::new(),
            over: Overrides::default(),
        }
    }
    /// The address of the first byte. Regions and what is chosen are given by address too.
    pub fn start(mut self, address: u64) -> Self {
        self.start = address;
        self
    }
    /// Parts with a name, which are coloured. Where they overlap, the later one is on top, so give a part after what it is in.
    pub fn regions(mut self, regions: &'a [Region]) -> Self {
        self.regions = regions;
        self
    }
    /// Lets the user choose bytes. Your app keeps their addresses. What it chooses itself is brought into view.
    pub fn select(mut self, selected: &'a mut Option<Span>) -> Self {
        self.selected = Some(selected);
        self
    }
    /// How many bytes a row has, 64 at most. Without it, that is 8, 16 or 32, whichever fits.
    pub fn per_row(mut self, bytes: u64) -> Self {
        self.per_row = Some(bytes.clamp(1, WIDEST));
        self
    }
    /// The most height it takes. Without it, that is the height there is, or sixteen rows inside something that scrolls already.
    pub fn height(mut self, height: f32) -> Self {
        self.height = usable(height);
        self
    }
    /// What to say when there are no bytes.
    pub fn empty(mut self, text: impl Into<String>) -> Self {
        self.empty = text.into();
        self
    }
    /// What it shows, for screen readers.
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    /// Draws the bytes over the width there is. The response is `changed` when the user chose others.
    pub fn show(mut self, ui: &mut Ui) -> Response {
        std::mem::take(&mut self.over).section(ui, |ui, t, id| self.draw(ui, t, id))
    }

    /// The span of some places, as addresses.
    fn addresses(&self, from: u64, to: u64) -> Span {
        let at = |place: u64| i128::from(self.start) + i128::from(place);
        Span::new(at(from.min(to)), at(from.max(to)) + 1)
    }
    /// The first and the last place of a span of addresses, if any of it is shown.
    fn places(&self, span: Span) -> Option<(u64, u64)> {
        let start = i128::from(self.start);
        let place = |at: i128| at.clamp(start, start + i128::from(self.len)) - start;
        let (from, to) = (place(span.start()), place(span.end()));
        (from < to).then(|| (from as u64, (to - 1) as u64))
    }
    /// The region that is on top at a place.
    fn region(&self, place: u64) -> Option<usize> {
        let at = i128::from(self.start) + i128::from(place);
        self.regions.iter().rposition(|f| f.span.contains(at))
    }

    fn draw(mut self, ui: &mut Ui, t: &Arc<Theme>, id: Id) -> Response {
        let (p, mono) = (&t.palette, mono_font(t));
        let row = (row_height(ui, &mono) + scaled(t, ABOVE)).ceil();
        /// Enough characters for the width of one to be exact.
        const MANY: usize = 64;
        let one = ui.painter().layout_no_wrap("0".repeat(MANY), mono.clone(), p.text).size().x / MANY as f32;
        let width = usable(ui.available_width()).unwrap_or(0.0).max(one);
        let side = scaled(t, SIDE);

        let last = u128::from(self.start) + u128::from(self.len.saturating_sub(1));
        let digits = format!("{last:x}").len().max(DIGITS);
        let needed = |per_row: u64| {
            let groups = per_row.saturating_sub(1) / GROUP;
            (digits as f32 + 2.0 * BETWEEN + per_row as f32 * (BYTE + 1.0) + groups as f32 * GROUP_GAP) * one + 2.0 * side + scroll::room(t)
        };
        let fits = || WIDTHS.into_iter().find(|n| needed(*n) <= width).unwrap_or(WIDTHS[2]);
        let per_row = self.per_row.unwrap_or_else(fits);
        let rows = self.len.div_ceil(per_row);

        let scrolls = ui.stack().iter().any(|s| s.kind() == Some(UiKind::ScrollArea));
        let room = if scrolls { None } else { usable(ui.available_height()) };
        let most = self.height.or(room).unwrap_or(ROWS * row).max(row);
        let height = (rows.max(1) as f64 * f64::from(row)).min(most.into()) as f32;
        let (_, outer) = ui.allocate_space(vec2(width, height));
        let extent = Extent { all: rows as f64, seen: f64::from(height / row), unit: row };
        let bar = if extent.furthest() > 0.0 { scroll::room(t) } else { 0.0 };
        let body = outer.with_max_x(outer.right() - bar);
        let mut r = ui.interact(body, id, Sense::click_and_drag());

        let hex = body.left() + side + (digits as f32 + BETWEEN) * one;
        let text = hex + (per_row as f32 * BYTE + (per_row.saturating_sub(1) / GROUP) as f32 * GROUP_GAP + BETWEEN - 1.0) * one;
        let names = text + (per_row as f32 + BETWEEN) * one;
        let names = (!self.regions.is_empty() && body.right() - names > NAMES * one).then_some(names);
        let top_id = id.with("top");
        let top: f64 = ui.data(|d| d.get_temp(top_id)).unwrap_or_default();
        let mut l = Layout { per_row, one, row, body, hex, text, names, top };
        scroll::scroll(ui, t, id, (body, outer.with_min_x(body.right())), extent, &mut l.top);

        // What is chosen, and from where to where when the user did that.
        let (held_id, known_id) = (id.with("held"), id.with("known"));
        let before = self.selected.as_ref().and_then(|s| **s);
        let places = before.and_then(|span| self.places(span));
        let held: Option<Held> = ui.data(|d| d.get_temp(held_id));
        let same = |held: &Held| places == Some((held.from.min(held.to), held.from.max(held.to)));
        let mut held = held.filter(same).or(places.map(|(from, to)| Held { from, to }));
        if before != ui.data(|d| d.get_temp(known_id)).unwrap_or_default()
            && let Some((from, to)) = places
        {
            // The end first, so that the start is seen when there is no room for both.
            scroll::reveal(&mut l.top, extent, (to / per_row) as f64, (to / per_row) as f64 + 1.0);
            scroll::reveal(&mut l.top, extent, (from / per_row) as f64, (from / per_row) as f64 + 1.0);
        }
        let mut now = before;
        if self.selected.is_some() && self.len > 0 {
            if let Some(to) = self.choose(ui, &r, &mut l, extent, held) {
                held = to;
                now = held.map(|h| self.addresses(h.from, h.to));
            }
            if let Some(selected) = &mut self.selected
                && **selected != now
            {
                **selected = now;
                r.mark_changed();
                ui.ctx().request_repaint();
            }
        }
        if r.clicked() || r.drag_started() {
            r.request_focus();
        }
        ui.data_mut(|d| {
            d.insert_temp(held_id, held.unwrap_or(Held { from: 0, to: 0 }));
            d.insert_temp(known_id, now);
            d.insert_temp(top_id, l.top);
        });
        r.widget_info(|| {
            let said = held.map(|h| self.say(h.from.min(h.to), h.from.max(h.to))).unwrap_or_default();
            WidgetInfo::labeled(Role::Canvas, ui.is_enabled(), format!("{} {said}", self.name))
        });
        if !ui.is_rect_visible(outer) {
            return r;
        }

        let chosen = held.map(|h| (h.from.min(h.to), h.from.max(h.to)));
        self.rows(ui, t, &l, rows, digits, chosen);
        if self.len == 0 && !self.empty.is_empty() {
            let text = one_line(ui, &self.empty, t.text_font(), p.muted, width);
            ui.painter().galley(outer.center() - text.size() / 2.0, text, p.muted);
        }
        if r.has_focus() {
            ui.painter().add(t.surface(body, t.style.corner.min(ROUNDEST), Color32::TRANSPARENT, ring(t)));
        }
        let below = |at: Pos2| l.top + f64::from((at.y - body.top()) / row) < rows as f64;
        if let Some(at) = r.hover_pos().filter(|at| !r.dragged() && self.len > 0 && l.on_bytes(*at) && below(*at)) {
            ui.ctx().set_cursor_icon(CursorIcon::Text);
            let place = l.at(at, self.len);
            let mut here = r.clone();
            here.interact_rect = Rect::from_min_size(pos2(at.x, l.y(place / per_row)), vec2(1.0, row));
            tooltip(ui, &here, self.say(place, place));
        }
        r
    }

    /// What the user chose with the pointer or the keys, or nothing when they did neither.
    fn choose(&self, ui: &Ui, r: &Response, l: &mut Layout, extent: Extent, held: Option<Held>) -> Option<Option<Held>> {
        let (last, per_row) = (self.len - 1, l.per_row);
        let mut out = None;
        let show = |l: &mut Layout, place: u64| {
            let row = (place / per_row) as f64;
            scroll::reveal(&mut l.top, extent, row, row + 1.0);
        };
        let pressed = ui.input(|i| i.pointer.press_origin());
        let whole = |region: usize| self.places(self.regions[region].span).map(|(from, to)| Held { from, to });
        if r.drag_started_by(PointerButton::Primary)
            && let Some(from) = pressed.filter(|at| l.on_bytes(*at))
        {
            let from = l.at(from, self.len);
            ui.data_mut(|d| d.insert_temp(r.id.with("drag"), from));
        }
        if r.dragged_by(PointerButton::Primary) {
            if let (Some(from), Some(at)) = (ui.data(|d| d.get_temp::<u64>(r.id.with("drag"))), r.interact_pointer_pos()) {
                let to = l.at(at, self.len);
                show(l, to);
                if !l.body.y_range().contains(at.y) {
                    // It goes on while the pointer is held beyond the edge.
                    ui.ctx().request_repaint();
                }
                out = Some(Some(Held { from, to }));
            }
        } else if !r.drag_stopped() {
            ui.data_mut(|d| d.remove::<u64>(r.id.with("drag")));
        }
        if let Some(at) = r.interact_pointer_pos().filter(|_| r.clicked_by(PointerButton::Primary)) {
            let to = l.at(at, self.len);
            if l.names.is_some_and(|x| at.x >= x) {
                let row = to / per_row;
                let named = self.named(row, per_row).filter_map(whole).next();
                out = named.map(Some);
            } else if !l.on_bytes(at) {
                out = Some(None);
            } else if r.double_clicked()
                && let Some(region) = self.region(to).and_then(whole)
            {
                out = Some(Some(region));
            } else {
                let from = held.filter(|_| ui.input(|i| i.modifiers.shift)).map_or(to, |h| h.from);
                out = Some(Some(Held { from, to }));
            }
        }
        if !r.has_focus() {
            return out;
        }

        let filter = EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() };
        ui.memory_mut(|m| m.set_focus_lock_filter(r.id, filter));
        let page = (extent.seen as u64).saturating_sub(1).max(1) * per_row;
        let (moves, extends, all, copy) = ui.input_mut(|i| {
            let mut moves = Vec::new();
            for (key, forward, by) in [
                (Key::ArrowRight, true, 1),
                (Key::ArrowLeft, false, 1),
                (Key::ArrowDown, true, per_row),
                (Key::ArrowUp, false, per_row),
                (Key::PageDown, true, page),
                (Key::PageUp, false, page),
                (Key::End, true, u64::MAX),
                (Key::Home, false, u64::MAX),
            ] {
                // Shift is allowed as well, and says what the key does.
                (0..i.count_and_consume_key(Modifiers::NONE, key)).for_each(|_| moves.push((forward, by)));
            }
            let copy = i.events.iter().any(|e| matches!(e, Event::Copy));
            (moves, i.modifiers.shift, i.consume_key(Modifiers::COMMAND, Key::A), copy)
        });
        if !moves.is_empty() {
            // The first press goes to what is in view.
            let first = Held { from: (l.top.ceil() as u64 * per_row).min(last), to: (l.top.ceil() as u64 * per_row).min(last) };
            let mut now = held.unwrap_or(first);
            if held.is_some() {
                for (forward, by) in moves {
                    // A step beyond the first or the last row stays in the row.
                    let to = if forward { now.to.saturating_add(by) } else { now.to.wrapping_sub(by) };
                    let beyond = if forward { to > last } else { by > now.to };
                    now.to = match (beyond, forward) {
                        (false, _) => to,
                        (true, _) if by == per_row => now.to,
                        (true, true) => last,
                        (true, false) => 0,
                    };
                }
                now.from = if extends { now.from } else { now.to };
            }
            show(l, now.to);
            out = Some(Some(now));
        }
        if all {
            out = Some(Some(Held { from: 0, to: last }));
        }
        if copy && let Some(h) = held {
            let (from, to) = (h.from.min(h.to), h.from.max(h.to));
            let bytes = (from..=to.min(from.saturating_add(MOST_COPIED - 1))).map(|i| (self.byte)(i));
            ui.ctx().copy_text(bytes.map(hex).collect::<Vec<_>>().join(" "));
        }
        out
    }

    /// The regions that start in a row.
    fn named(&self, row: u64, per_row: u64) -> impl Iterator<Item = usize> {
        let first = row * per_row;
        let starts = move |f: &Region| self.places(f.span).is_some_and(|(from, _)| (first..first.saturating_add(per_row)).contains(&from));
        self.regions.iter().enumerate().filter(move |(_, f)| starts(f)).map(|(i, _)| i)
    }

    fn rows(&self, ui: &mut Ui, t: &Theme, l: &Layout, rows: u64, digits: usize, chosen: Option<(u64, u64)>) {
        let (p, mono, colors) = (&t.palette, mono_font(t), DataColors::new(t));
        let color = |region: usize| self.regions[region].color.unwrap_or_else(|| colors.series(region));
        let mut inside = ui.new_child(UiBuilder::new().max_rect(l.body));
        inside.shrink_clip_rect(l.body);
        let painter = inside.painter();
        let first = l.top as u64;
        let end = rows.min(first + (l.body.height() / l.row).ceil() as u64 + 1);
        let format = |color| TextFormat::simple(mono.clone(), color);
        for row in first..end {
            let (top, from) = (l.y(row), row * l.per_row);
            let count = l.per_row.min(self.len - from);
            let line = Rect::from_x_y_ranges(l.body.x_range(), top..=top + l.row);
            let regions: Vec<_> = (0..count).map(|c| self.region(from + c)).collect();

            // What is behind the bytes: each run of the same region at once, tinted like it or, when chosen, like the accent.
            let look = |column: u64| {
                let place = from + column;
                (regions[column as usize], chosen.is_some_and(|(a, b)| (a..=b).contains(&place)))
            };
            let mut at = 0;
            while at < count {
                let to = (at..count).take_while(|c| look(*c) == look(at)).last().unwrap_or(at);
                let (region, chosen) = look(at);
                let under = region.map(color);
                let fill = if chosen { Some(p.accent.gamma_multiply(CHOSEN)) } else { under.map(|color| color.gamma_multiply(TINT)) };
                let hex = l.hex(at) - l.one / 2.0..=l.hex(to) + (BYTE - 0.5) * l.one;
                let text = l.text + at as f32 * l.one..=l.text + (to + 1) as f32 * l.one;
                for x in [hex, text] {
                    let rect = Rect::from_x_y_ranges(x, line.y_range().shrink(HAIRLINE / 2.0));
                    if let Some(fill) = fill {
                        painter.rect_filled(rect, 0.0, fill);
                    }
                    if let Some(under) = under {
                        painter.rect_filled(rect.with_min_y(rect.bottom() - UNDERLINE), 0.0, under);
                    }
                }
                at = to + 1;
            }

            let middle = line.center().y;
            let draw = |x: f32, job: LayoutJob| {
                let galley = painter.layout_job(job);
                painter.galley(pos2(x, middle - galley.size().y / 2.0), galley, p.text);
            };
            let address = format!("{:0digits$x}", u128::from(self.start) + u128::from(from));
            draw(l.body.left() + scaled(t, SIDE), LayoutJob::single_section(address, format(p.muted)));
            let (mut bytes, mut text) = (LayoutJob::default(), LayoutJob::default());
            for column in 0..count {
                let byte = (self.byte)(from + column);
                // Zeros and what is no text step back, as they say the least.
                let quiet = |quiet: bool| format(if quiet { p.muted } else { p.text });
                bytes.append(&hex(byte), 0.0, quiet(byte.is_none_or(|b| b == 0)));
                bytes.append(if (column + 1) % GROUP == 0 { "  " } else { " " }, 0.0, format(p.text));
                match byte.filter(|b| (b' '..=b'~').contains(b)) {
                    Some(shown) => text.append(char::from(shown).encode_utf8(&mut [0; 4]), 0.0, quiet(false)),
                    None => text.append(".", 0.0, quiet(true)),
                }
            }
            bytes.wrap.max_width = f32::INFINITY;
            draw(l.hex, bytes);
            draw(l.text, text);

            if let Some(mut x) = l.names {
                for region in self.named(row, l.per_row) {
                    let room = l.body.right() - x;
                    if room < l.one * BYTE {
                        break;
                    }
                    let swatch = Rect::from_center_size(pos2(x + l.one / 2.0, middle), vec2(l.one, l.one));
                    painter.rect_filled(swatch, 1.0, color(region));
                    let name = one_line(&inside, &self.regions[region].name, small_font(t), p.text, room - 2.0 * l.one);
                    let width = name.size().x;
                    painter.galley(pos2(x + 1.5 * l.one, middle - name.size().y / 2.0), name, p.text);
                    x += width + 3.5 * l.one;
                }
            }
        }
    }

    /// Some bytes in words: their region, where they are and what they are.
    fn say(&self, from: u64, to: u64) -> String {
        let mut out = String::new();
        if let Some(region) = self.region(from) {
            out = format!("{}\n", self.regions[region].name);
        }
        let address = u128::from(self.start) + u128::from(from);
        // Writing to a text cannot fail.
        if from == to {
            _ = write!(out, "0x{address:x} ({})", grouped(address));
            if let Some(byte) = (self.byte)(from) {
                _ = write!(out, "\n0x{byte:02x} = {byte} = 0b{byte:08b}");
            }
        } else {
            _ = write!(out, "0x{address:x} – 0x{:x} ({})", u128::from(self.start) + u128::from(to), grouped(u128::from(to - from) + 1));
        }
        out
    }
}

/// A byte in two digits, or a mark for one that cannot be read.
fn hex(byte: Option<u8>) -> String {
    byte.map_or_else(|| "??".to_owned(), |b| format!("{b:02x}"))
}
