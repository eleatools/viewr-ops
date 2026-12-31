//! A network graph.

mod layout;

use super::{Overrides, ViewResponse};
use crate::shared::{
    DataColors, choose,
    draw::{
        self, HAIRLINE, STATUSES, dense, free_width, inside, keep_arrows, one_line, row_height, severity, small_font, status_mark, tell,
        text_at, usable,
    },
    menu::{Items, asked, menu},
    zoom,
};
use layout::Places;
use std::{
    hash::Hash,
    sync::{Arc, Mutex, PoisonError},
};
use viewr::{
    Status, Theme,
    egui::{
        Color32, CursorIcon, Id, Key, Modifiers, PointerButton, Pos2, Rect, Role, Sense, Shape, Stroke, Ui, Vec2, WidgetInfo, pos2, vec2,
    },
};

/// The height without anything that says otherwise, comfortable and compact, and the least.
const HEIGHT: [f32; 2] = [320.0, 256.0];
const LEAST: f32 = 60.0;
/// The size of a node from its middle to its edge, how much that changes with the zoom, and how near the pointer must be.
const NODE: f32 = 8.0;
const NODE_SIZES: std::ops::RangeInclusive<f32> = 0.45..=1.4;
const REACH: f32 = 4.0;
/// The size of the mark of a status, from its middle to its edge.
const STATUS: f32 = 4.5;
/// The space between a node and its name, and at the edges when everything is shown.
const BELOW: f32 = 3.0;
const EDGES: f32 = 36.0;
const BETWEEN: f32 = 14.0;
/// The widest a name is, and the most that are drawn.
const NAME: f32 = 150.0;
const MOST_NAMES: usize = 300;
/// How far the zoom goes, and how far it goes by itself to show everything.
const ZOOMS: std::ops::RangeInclusive<f32> = 0.02..=6.0;
const LARGEST_FIT: f32 = 1.3;
/// How much a press of a key magnifies.
const PRESS: f32 = 1.4;
/// The size of the head of an arrow, and of the loop of what links to itself.
const HEAD: f32 = 6.0;
const LOOP: f32 = 9.0;
/// The width of links, and of those of what is chosen.
const CHOSEN: f32 = 2.0;
/// How strong the colour is of what has nothing to do with the chosen node.
const FAINT: f32 = 0.3;
/// How much of the background is behind a name.
const BEHIND: f32 = 0.85;
/// How far a node to the side may be, for each point ahead, to be what an arrow key goes to.
const ASIDE: f32 = 1.2;

type Of<'a, T> = Option<Box<dyn Fn(usize) -> T + 'a>>;

/// A network graph: nodes and the links between them, such as which host talks to which, or which process started which.
///
/// ```
/// # struct App { hosts: Vec<String>, talks: Vec<(usize, usize)>, chosen: Option<usize> }
/// # fn draw(ui: &mut viewr::egui::Ui, app: &mut App) {
/// use viewr_ops::Graph;
///
/// let (hosts, talks) = (&app.hosts, &app.talks);
/// Graph::new(hosts.len(), |i| &hosts[i]).links(talks.len(), |i| talks[i]).select(&mut app.chosen).show(ui);
/// # }
/// ```
///
/// The layout is automatic, and the same graph always looks the same. When nodes come and go, the others stay about where they were. It
/// suits a few thousand nodes, all of which are read in every frame. What is serious is drawn on top.
///
/// # Moving around
///
/// Drag to move, or drag a node to put it somewhere, where it stays. A click chooses a node and highlights its links. A double-click opens
/// a node, and shows everything when it is beside them. Ctrl and the wheel, or two fingers, zoom.
///
/// Keys: the arrows choose the next node in that direction, plus and minus zoom, Home shows everything, and Enter opens a node.
#[must_use = "nothing is drawn without `show`"]
pub struct Graph<'a, K = usize> {
    count: usize,
    node: Box<dyn Fn(usize) -> String + 'a>,
    key: Box<dyn Fn(usize) -> K + 'a>,
    links: usize,
    link: Box<dyn Fn(usize) -> (usize, usize) + 'a>,
    link_text: Of<'a, String>,
    link_status: Of<'a, Option<Status>>,
    arrows: bool,
    status: Of<'a, Option<Status>>,
    kinds: &'a [&'a str],
    kind: Of<'a, usize>,
    selected: Option<&'a mut Option<K>>,
    menu: Option<Items<'a, K>>,
    height: Option<f32>,
    empty: String,
    name: String,
    over: Overrides,
}

view!(id ['a, K] Graph<'a, K>);

impl<'a> Graph<'a> {
    /// This many nodes. `name` gives the name of one by its index.
    pub fn new<S: Into<String>>(count: usize, name: impl Fn(usize) -> S + 'a) -> Self {
        Self {
            count,
            node: Box::new(move |i| name(i).into()),
            key: Box::new(|i| i),
            links: 0,
            link: Box::new(|_| (0, 0)),
            link_text: None,
            link_status: None,
            arrows: true,
            status: None,
            kinds: &[],
            kind: None,
            selected: None,
            menu: None,
            height: None,
            empty: String::new(),
            name: String::new(),
            over: Overrides::default(),
        }
    }
}

impl<'a, K> Graph<'a, K> {
    /// The key your app knows a node by, given its index. With it, nodes stay in place when others come and go. Call this before
    /// [`select`](Self::select) and [`menu`](Self::menu).
    pub fn key<L>(self, key: impl Fn(usize) -> L + 'a) -> Graph<'a, L> {
        let Self { count, node, links, link, link_text, link_status, arrows, status, kinds, kind, height, empty, name, over, .. } = self;
        let key = Box::new(key);
        Graph {
            count,
            node,
            key,
            links,
            link,
            link_text,
            link_status,
            arrows,
            status,
            kinds,
            kind,
            selected: None,
            menu: None,
            height,
            empty,
            name,
            over,
        }
    }
    /// This many links. `link` gives the indices of the nodes that one goes from and to.
    pub fn links(mut self, count: usize, link: impl Fn(usize) -> (usize, usize) + 'a) -> Self {
        (self.links, self.link) = (count, Box::new(link));
        self
    }
    /// What to say about a link under the pointer.
    pub fn link_text<S: Into<String>>(mut self, text: impl Fn(usize) -> S + 'a) -> Self {
        self.link_text = Some(Box::new(move |i| text(i).into()));
        self
    }
    /// The status of a link, which has its colour.
    pub fn link_status(mut self, status: impl Fn(usize) -> Option<Status> + 'a) -> Self {
        self.link_status = Some(Box::new(status));
        self
    }
    /// Whether links are arrows, which they are by default.
    pub fn arrows(mut self, arrows: bool) -> Self {
        self.arrows = arrows;
        self
    }
    /// Kinds of nodes, each with its own colour and shape. `kind` gives the index in `names` of the kind of a node.
    pub fn kinds(mut self, names: &'a [&'a str], kind: impl Fn(usize) -> usize + 'a) -> Self {
        self.kinds = names;
        self.kind = Some(Box::new(kind));
        self
    }
    /// The status of a node, drawn as a mark beside it.
    pub fn status(mut self, status: impl Fn(usize) -> Option<Status> + 'a) -> Self {
        self.status = Some(Box::new(status));
        self
    }
    /// Lets the user choose a node. Your app keeps its key.
    pub fn select(mut self, selected: &'a mut Option<K>) -> Self {
        self.selected = Some(selected);
        self
    }
    /// A menu that opens when a node is clicked with the secondary button, which chooses it too. `items` is given its key.
    pub fn menu(mut self, items: impl FnMut(&mut Ui, &K) + 'a) -> Self {
        self.menu = Some(Box::new(items));
        self
    }
    /// The height in points.
    pub fn height(mut self, height: f32) -> Self {
        self.height = usable(height);
        self
    }
    /// What to say when there are no nodes.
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

/// The part of the plane that is shown: what is in the middle, and how much it is magnified.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Camera {
    middle: Pos2,
    zoom: f32,
}

impl Camera {
    /// One that shows everything.
    fn on(bounds: Rect, view: Rect, edges: f32) -> Self {
        let room = (view.size() - Vec2::splat(2.0 * edges)).max(Vec2::splat(1.0));
        let size = bounds.size().max(Vec2::splat(1.0));
        Self { middle: bounds.center(), zoom: (room / size).min_elem().clamp(*ZOOMS.start(), LARGEST_FIT) }
    }
    fn place(self, at: Pos2, view: Rect) -> Pos2 {
        view.center() + (at - self.middle) * self.zoom
    }
    fn plane(self, at: Pos2, view: Rect) -> Pos2 {
        self.middle + (at - view.center()) / self.zoom
    }
    fn zoomed(self, by: f32, about: Pos2, view: Rect) -> Self {
        let fixed = self.plane(about, view);
        let zoom = (self.zoom * by).clamp(*ZOOMS.start(), *ZOOMS.end());
        Self { middle: fixed - (about - view.center()) / zoom, zoom }
    }
}

/// What the pointer has taken hold of: a node, or the plane at one of its points.
#[derive(Debug, Clone)]
enum Held<K> {
    /// By its key, as its place changes when others come and go.
    Node(K, Vec2),
    Plane(Pos2),
}

impl<K: Hash + Eq + Clone + Send + Sync + 'static> Graph<'_, K> {
    /// Draws the graph over the width there is.
    pub fn show(mut self, ui: &mut Ui) -> ViewResponse<K> {
        std::mem::take(&mut self.over).section(ui, |ui, t, id| self.draw(ui, t, id))
    }

    fn draw(mut self, ui: &mut Ui, t: &Arc<Theme>, id: Id) -> ViewResponse<K> {
        let mut out = ViewResponse { selected: false, opened: None };
        let width = free_width(ui, t.scaled(LEAST));
        let height = self.height.unwrap_or_else(|| dense(t, HEIGHT)).max(t.scaled(LEAST));
        let legend = if self.kinds.is_empty() { 0.0 } else { row_height(ui, &small_font(t)) + t.scaled(BELOW) };
        let (_, outer) = ui.allocate_space(vec2(width, height));
        let view = outer.with_min_y(outer.top() + legend);
        let r = ui.interact(view, id, Sense::click_and_drag());

        // A link to a node that is not there is left out, and keeps its number.
        let all: Vec<_> = (0..self.links).map(|i| (i, (self.link)(i))).filter(|(_, (a, b))| *a < self.count && *b < self.count).collect();
        let links: Vec<_> = all.iter().map(|(_, link)| *link).collect();
        let keys: Vec<K> = (0..self.count).map(&self.key).collect();
        let mut chosen = self.selected.as_ref().and_then(|s| (**s).as_ref()).and_then(|key| keys.iter().position(|k| k == key));
        let places: Arc<Mutex<Places<K>>> = ui.data_mut(|d| d.get_temp_mut_or_default::<Arc<Mutex<Places<K>>>>(id.with("places")).clone());
        let mut places = places.lock().unwrap_or_else(PoisonError::into_inner);
        if places.update(keys.clone(), &links) {
            ui.ctx().request_repaint();
        }

        let camera_id = id.with("camera");
        let own: Option<Camera> = ui.data(|d| d.get_temp(camera_id)).unwrap_or_default();
        let fit = Camera::on(places.bounds(), view, t.scaled(EDGES));
        let mut camera = own;
        let size = |camera: Camera| t.scaled(NODE) * camera.zoom.clamp(*NODE_SIZES.start(), *NODE_SIZES.end());
        let near = |places: &Places<K>, camera: Camera, at: Pos2| {
            nearest(places.at.iter().map(|place| camera.place(*place, view)), at, size(camera) + t.scaled(REACH))
        };

        // Dragging a node, or everything.
        let held_id = id.with("held");
        if r.drag_started_by(PointerButton::Primary)
            && let Some(from) = ui.input(|i| i.pointer.press_origin())
        {
            let now = camera.unwrap_or(fit);
            let held = near(&places, now, from)
                .map_or(Held::Plane(now.plane(from, view)), |i| Held::Node(keys[i].clone(), places.at[i] - now.plane(from, view)));
            ui.data_mut(|d| d.insert_temp(held_id, held));
        }
        if r.dragged_by(PointerButton::Primary)
            && let (Some(held), Some(at)) = (ui.data(|d| d.get_temp::<Held<K>>(held_id)), r.interact_pointer_pos())
        {
            // From here on it stays, rather than fitting everything again after a change.
            let now = camera.unwrap_or(fit);
            camera = Some(now);
            match held {
                Held::Node(key, off) => {
                    if let Some(i) = keys.iter().position(|k| *k == key) {
                        places.hold(i, now.plane(at, view) + off);
                    }
                }
                Held::Plane(point) => camera = Some(Camera { middle: point - (at - view.center()) / now.zoom, ..now }),
            }
        }
        let pinch = zoom::pinch(ui, &r) as f32;
        if pinch != 1.0
            && let Some(at) = r.hover_pos()
        {
            camera = Some(camera.unwrap_or(fit).zoomed(pinch, at, view));
        }

        let known: Option<K> = ui.data(|d| d.get_temp(id.with("known"))).unwrap_or_default();
        let mut show = chosen.map(|i| &keys[i]) != known.as_ref();
        if r.has_focus() {
            keep_arrows(ui, id, true, true);
            let (steps, zoomed, home, enter) = ui.input_mut(|i| {
                let mut count = |key| i.count_and_consume_key(Modifiers::NONE, key);
                let directions =
                    [(Key::ArrowRight, Vec2::RIGHT), (Key::ArrowLeft, Vec2::LEFT), (Key::ArrowDown, Vec2::DOWN), (Key::ArrowUp, Vec2::UP)];
                let steps: Vec<_> = directions.into_iter().flat_map(|(key, to)| std::iter::repeat_n(to, count(key))).collect();
                let zoomed = (count(Key::Plus) + count(Key::Equals)) as i32 - count(Key::Minus) as i32;
                (steps, zoomed, count(Key::Home) > 0, count(Key::Enter) > 0)
            });
            if self.selected.is_some() && !steps.is_empty() {
                for to in steps {
                    let from = chosen.map_or(camera.unwrap_or(fit).middle, |i| places.at[i]);
                    let next = towards(&places.at, from, to, chosen);
                    if next.is_some() || chosen.is_none() {
                        chosen = next.or((self.count > 0).then_some(0));
                        show = true;
                    }
                }
                out.selected |= choose(chosen.map(|i| keys[i].clone()), &mut self.selected);
            }
            if zoomed != 0 {
                camera = Some(camera.unwrap_or(fit).zoomed(PRESS.powi(zoomed), view.center(), view));
            }
            if home {
                camera = None;
            }
            if enter {
                out.opened = chosen.map(|i| keys[i].clone());
            }
        }
        // egui also takes Enter for a click, but that has no place.
        if let Some(at) = r.interact_pointer_pos().filter(|_| r.clicked()) {
            r.request_focus();
            let at = near(&places, camera.unwrap_or(fit), at);
            if self.selected.is_some() {
                chosen = at;
                out.selected |= choose(at.map(|i| keys[i].clone()), &mut self.selected);
            }
            if r.double_clicked() {
                match at {
                    Some(i) => out.opened = Some(keys[i].clone()),
                    None => camera = None,
                }
            }
        }
        let menu_at = asked(&r, &self.menu).and_then(|at| near(&places, camera.unwrap_or(fit), at));
        if menu_at.is_some() {
            r.request_focus();
            if self.selected.is_some() {
                chosen = menu_at;
                out.selected |= choose(menu_at.map(|i| keys[i].clone()), &mut self.selected);
            }
        }
        // What was chosen by the app or the keys is brought into view.
        if let (Some(i), Some(now), true) = (chosen, camera, show)
            && !view.shrink(t.scaled(EDGES).min(view.size().min_elem() / 4.0)).contains(now.place(places.at[i], view))
        {
            camera = Some(Camera { middle: places.at[i], ..now });
        }
        ui.data_mut(|d| {
            d.insert_temp(id.with("known"), chosen.map(|i| keys[i].clone()));
            d.insert_temp(camera_id, camera);
        });
        if camera != own || out.selected {
            ui.ctx().request_repaint();
        }

        r.widget_info(|| {
            let node = chosen.map(&self.node).unwrap_or_default();
            WidgetInfo::labeled(Role::Canvas, ui.is_enabled(), format!("{} {node}", self.name))
        });
        if !ui.is_rect_visible(outer) {
            return out;
        }
        let camera = camera.unwrap_or(fit);
        let at: Vec<_> = places.at.iter().map(|at| camera.place(*at, view)).collect();
        drop(places);

        let pointer = r.hover_pos().filter(|_| !r.dragged());
        let hovered = pointer.and_then(|pointer| nearest(at.iter().copied(), pointer, size(camera) + t.scaled(REACH)));
        let linked = {
            let inside = inside(ui, view);
            // What the chosen node, or the one under the pointer, has to do with.
            let about = hovered.or(chosen);
            let mut near = vec![about.is_none(); self.count];
            if let Some(about) = about {
                near[about] = true;
                for (a, b) in links.iter().filter(|(a, b)| *a == about || *b == about) {
                    (near[*a], near[*b]) = (true, true);
                }
            }
            let over = pointer.filter(|_| hovered.is_none());
            let linked = self.draw_links(&inside, t, &at, &all, about, size(camera), over);
            self.nodes(&inside, t, &at, &near, (chosen, hovered), size(camera), links.as_slice());
            linked
        };
        self.legend(ui, t, outer);
        if self.count == 0 {
            draw::nothing(ui, t, view, &self.empty);
        }
        draw::focus(ui, t, &r, view);

        let mut here = r.clone();
        if let Some(i) = hovered {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            here.interact_rect = Rect::from_center_size(at[i], Vec2::splat(2.0 * size(camera)));
            let kind = self.kind.as_ref().and_then(|kind| self.kinds.get(kind(i))).map(|kind| format!("\n{kind}")).unwrap_or_default();
            tell(ui, &here, &format!("{}{kind}", (self.node)(i)));
        } else if r.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        } else if let (Some(i), Some(at), Some(text)) = (linked, pointer, &self.link_text) {
            let (from, to) = (self.link)(i);
            here.interact_rect = Rect::from_center_size(at, Vec2::splat(2.0 * REACH));
            let arrow = if self.arrows { "→" } else { "–" };
            tell(ui, &here, &format!("{} {arrow} {}\n{}", (self.node)(from), (self.node)(to), text(i)));
        }
        menu(ui, &r, menu_at.map(|i| keys[i].clone()), |key| keys.contains(key), &mut self.menu);
        out
    }

    /// Draws the links. Returns the number of the one under the pointer.
    #[expect(clippy::too_many_arguments)]
    fn draw_links(
        &self,
        ui: &Ui,
        t: &Theme,
        at: &[Pos2],
        links: &[(usize, (usize, usize))],
        about: Option<usize>,
        node: f32,
        pointer: Option<Pos2>,
    ) -> Option<usize> {
        let (p, seen, painter) = (&t.palette, ui.clip_rect(), ui.painter());
        let mut nearest = (t.scaled(REACH), None);
        let own = |(a, b): (usize, usize)| about.is_some_and(|about| a == about || b == about);
        let status = |i: usize| self.link_status.as_ref().and_then(|status| status(i));
        let mut order: Vec<_> = links.iter().map(|(i, link)| (own(*link), severity(status(*i)), *i, *link)).collect();
        // Those of the chosen node come last, on top, and the most serious last among them.
        order.sort_by_key(|(own, severity, ..)| (*own, *severity));
        for (own, severity, i, (a, b)) in order {
            let (from, to) = (at[a], at[b]);
            if !Rect::from_two_pos(from, to).expand(3.0 * LOOP).intersects(seen) {
                continue;
            }
            let status = STATUSES[severity];
            let color = status.map_or(p.muted, |s| s.color(t)).gamma_multiply(if about.is_none() || own { 0.8 } else { FAINT });
            let stroke = Stroke::new(if own || status.is_some() { CHOSEN } else { HAIRLINE }, color);
            // The one on top counts, of those that are equally near.
            let mut reach = |far: f32| {
                if far <= nearest.0 {
                    nearest = (far, Some(i));
                }
            };
            if a == b {
                let size = t.scaled(LOOP);
                let middle = from - vec2(0.0, node + size * 0.6);
                painter.circle_stroke(middle, size, stroke);
                pointer.into_iter().for_each(|pointer| reach((pointer.distance(middle) - size).abs()));
                continue;
            }
            pointer.into_iter().for_each(|pointer| reach(pointer.distance(nearest_on(from, to, pointer))));
            let along = (to - from).normalized();
            let tip = to - along * (node + HAIRLINE);
            let head = t.scaled(HEAD);
            if self.arrows && from.distance(to) > 2.0 * node + head {
                let (back, side) = (tip - along * head, along.rot90() * head * 0.45);
                painter.line_segment([from, back], stroke);
                painter.add(Shape::convex_polygon(vec![tip, back + side, back - side], color, Stroke::NONE));
            } else {
                painter.line_segment([from, to], stroke);
            }
        }
        nearest.1
    }

    #[expect(clippy::too_many_arguments)]
    fn nodes(
        &self,
        ui: &Ui,
        t: &Theme,
        at: &[Pos2],
        near: &[bool],
        (chosen, hovered): (Option<usize>, Option<usize>),
        size: f32,
        links: &[(usize, usize)],
    ) {
        let (p, small, colors) = (&t.palette, small_font(t), DataColors::new(t));
        let seen = ui.clip_rect();
        let mut shown: Vec<_> = (0..self.count).filter(|i| seen.expand(2.0 * size).contains(at[*i])).collect();
        let (mut taken, mut serious): (Vec<Rect>, _) = (Vec::new(), Vec::new());
        for i in &shown {
            let (i, c) = (*i, at[*i]);
            let kind = self.kind.as_ref().map(|kind| kind(i));
            let color = kind.map_or(p.accent, |kind| colors.series(kind));
            // Mixed rather than seen through, or the links would show behind it.
            let color = if near[i] { color } else { color.lerp_to_gamma(p.panel, 1.0 - FAINT) };
            ui.painter().add(shape(kind.unwrap_or(0), c, size + HAIRLINE, p.panel));
            ui.painter().add(shape(kind.unwrap_or(0), c, size, color));
            if let Some(status) = self.status.as_ref().and_then(|status| status(i)) {
                serious.push((severity(Some(status)), c + vec2(size, -size), status.color(t)));
            }
            if chosen == Some(i) {
                ui.painter().circle_stroke(c, size + 2.0 * CHOSEN, Stroke::new(CHOSEN, p.text));
            }
            taken.push(Rect::from_center_size(c, Vec2::splat(2.0 * size)));
        }
        // On top of all nodes, the most serious last, so that none is hidden by one that matters less.
        serious.sort_by_key(|(severity, ..)| *severity);
        for (severity, c, color) in serious {
            let r = t.scaled(STATUS);
            ui.painter().add(status_mark(STATUSES[severity], c, r + CHOSEN, p.panel));
            ui.painter().add(status_mark(STATUSES[severity], c, r, color));
        }

        // Names where they have room, first those of the chosen node, of its neighbours and of the most linked.
        let mut degree = vec![0_usize; self.count];
        links.iter().for_each(|(a, b)| {
            degree[*a] += 1;
            degree[*b] += 1;
        });
        shown.sort_by_key(|i| (chosen != Some(*i) && hovered != Some(*i), !near[*i], std::cmp::Reverse(degree[*i]), *i));
        for i in shown.into_iter().take(MOST_NAMES) {
            let color = if near[i] { p.text } else { p.muted.gamma_multiply(0.6) };
            let name = one_line(ui, &(self.node)(i), small.clone(), color, t.scaled(NAME));
            let top = at[i] + vec2(-name.size().x / 2.0, size + t.scaled(BELOW));
            let rect = Rect::from_min_size(top, name.size());
            let own = chosen == Some(i) || hovered == Some(i);
            if own || !taken.iter().any(|other| other.intersects(rect)) {
                // A little of the background, so that links do not run through it.
                ui.painter().rect_filled(rect.expand(1.0), 2.0, p.panel.gamma_multiply(BEHIND));
                ui.painter().galley(top, name, color);
                taken.push(rect);
            }
        }
    }

    fn legend(&self, ui: &Ui, t: &Theme, outer: Rect) {
        let (small, colors) = (small_font(t), DataColors::new(t));
        let (mut left, middle) = (outer.left(), outer.top() + row_height(ui, &small) / 2.0);
        let mark = t.scaled(NODE) * 0.6;
        for (i, kind) in self.kinds.iter().enumerate() {
            let room = outer.right() - left - 2.0 * mark;
            if room < 4.0 * mark {
                break;
            }
            ui.painter().add(shape(i, pos2(left + mark, middle), mark, colors.series(i)));
            left += 2.0 * mark + t.scaled(BELOW) * 2.0;
            left += text_at(ui, pos2(left, middle), kind, small.clone(), t.palette.muted, room) + t.scaled(BETWEEN);
        }
    }
}

/// The place in the list of the nearest of these points, when it is within reach.
fn nearest(points: impl Iterator<Item = Pos2>, to: Pos2, reach: f32) -> Option<usize> {
    let far = points.map(|at| at.distance(to)).enumerate();
    far.min_by(|a, b| a.1.total_cmp(&b.1)).filter(|(_, far)| *far <= reach).map(|(i, _)| i)
}

/// The nearest point of a line between two others.
fn nearest_on(from: Pos2, to: Pos2, at: Pos2) -> Pos2 {
    let line = to - from;
    let part = (at - from).dot(line) / line.length_sq().max(f32::EPSILON);
    from + line * part.clamp(0.0, 1.0)
}

/// The nearest node in a direction, where one that is further to the side counts as further away.
fn towards(places: &[Pos2], from: Pos2, to: Vec2, but: Option<usize>) -> Option<usize> {
    let far = |i: usize| {
        let (ahead, aside) = ((places[i] - from).dot(to), (places[i] - from).dot(to.rot90()).abs());
        (Some(i) != but && ahead > 0.0 && aside <= ahead * ASIDE).then_some(ahead + aside)
    };
    let near = (0..places.len()).filter_map(|i| Some((i, far(i)?)));
    near.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i)
}

/// The shape of a kind of node: they differ in more than their colour.
fn shape(kind: usize, c: Pos2, r: f32, color: Color32) -> Shape {
    /// The corners of each, the angle of the first one, and the size that makes them look equally large.
    const SHAPES: [(usize, f32, f32); 5] = [(4, 0.125, 1.2), (4, 0.0, 1.25), (3, 0.75, 1.3), (6, 0.0, 1.1), (3, 0.25, 1.3)];
    let Some((corners, turn, size)) = (kind % (SHAPES.len() + 1)).checked_sub(1).map(|i| SHAPES[i]) else {
        return Shape::circle_filled(c, r, color);
    };
    let corner = |i: usize| c + Vec2::angled((i as f32 / corners as f32 + turn) * std::f32::consts::TAU) * r * size;
    Shape::convex_polygon((0..corners).map(corner).collect(), color, Stroke::NONE)
}

#[cfg(test)]
pub(crate) fn placed(count: usize, links: &[(usize, usize)]) -> Vec<Pos2> {
    let mut places = Places::default();
    while places.update((0..count).collect(), links) {}
    places.at
}
/// The length that links tend to.
#[cfg(test)]
pub(crate) const LINKED: f32 = layout::LINK;
