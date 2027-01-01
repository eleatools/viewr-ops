use super::*;
use crate::views::{LINKED, placed};
use viewr::Status;

/// A tree in which each has three below it, and a ring beside it.
fn links() -> Vec<(usize, usize)> {
    (1..40).map(|i| ((i - 1) / 3, i)).chain((40..50).map(|i| (i, 40 + (i + 1) % 10))).collect()
}

#[test]
fn nodes_are_apart_and_linked_ones_are_close() {
    let (links, places) = (links(), placed(50, &links()));
    for (i, a) in places.iter().enumerate() {
        for b in &places[..i] {
            assert!(a.distance(*b) > LINKED / 5.0, "{}", a.distance(*b));
        }
    }
    let mean = |pairs: &[(usize, usize)]| pairs.iter().map(|(a, b)| places[*a].distance(places[*b])).sum::<f32>() / pairs.len() as f32;
    let all: Vec<_> = (0..50).flat_map(|a| (0..a).map(move |b| (a, b))).collect();
    assert!(mean(&links) < 0.4 * mean(&all), "{} {}", mean(&links), mean(&all));
}

#[test]
fn the_same_graph_always_looks_the_same() {
    assert_eq!(placed(50, &links()), placed(50, &links()));
}

struct App {
    ctx: Context,
    time: f64,
    nodes: Vec<&'static str>,
    chosen: Option<&'static str>,
    last: Option<ViewResponse<&'static str>>,
}

impl App {
    fn new() -> Self {
        let mut app = Self { ctx: with(Theme::default()), time: 0.0, nodes: vec!["a", "b", "c", "d"], chosen: None, last: None };
        app.frame(vec![]);
        app.frame(vec![]);
        app
    }
    /// Where the names of the nodes are drawn.
    fn at(&mut self, time: f64, input: Vec<Event>) -> Vec<(String, Pos2)> {
        let Self { ctx, nodes, chosen, last, .. } = self;
        let shapes = frame(ctx, time, input, |ui| {
            let graph = Graph::new(nodes.len(), |i| nodes[i]).key(|i| nodes[i]).links(4, |i| (i, i + 1));
            *last = Some(graph.select(chosen).show(ui));
        });
        let name = |s: &ClippedShape| match &s.shape {
            Shape::Text(t) => Some((t.galley.text().to_owned(), t.pos + vec2(t.galley.size().x / 2.0, 0.0))),
            _ => None,
        };
        shapes.iter().filter_map(name).collect()
    }
    fn frame(&mut self, input: Vec<Event>) -> Vec<(String, Pos2)> {
        self.time += 1.0;
        self.at(self.time, input)
    }
    /// The middle of a node, which is above its name.
    fn place(&mut self, name: &str) -> Pos2 {
        self.frame(vec![]).into_iter().find(|(n, _)| n == name).unwrap().1 - vec2(0.0, 10.0)
    }
    fn click(&mut self, at: Pos2, times: usize) {
        self.frame(vec![Event::PointerMoved(at)]);
        self.time += 1.0;
        for i in 0..times {
            let time = self.time + 0.1 * i as f64;
            self.at(time, button(at, true));
            self.at(time + 0.05, button(at, false));
        }
    }
    fn drag(&mut self, from: Pos2, to: Pos2) {
        self.frame(vec![Event::PointerMoved(from)]);
        self.frame(button(from, true));
        self.frame(vec![Event::PointerMoved(to)]);
        self.frame(button(to, false));
        self.frame(vec![Event::PointerMoved(pos2(990.0, 390.0))]);
    }
}

#[test]
fn a_click_chooses_a_node_and_a_double_click_opens_it() {
    let mut app = App::new();
    let at = app.place("b");
    app.click(at, 1);
    assert!(app.last.unwrap().selected && app.chosen == Some("b"));
    app.click(at, 2);
    assert_eq!(app.last.unwrap().opened, Some("b"));
    app.frame(key(Key::Enter, Modifiers::NONE));
    assert_eq!((app.last.unwrap().opened, app.chosen), (Some("b"), Some("b")));
    app.click(pos2(5.0, 5.0), 1);
    assert_eq!(app.chosen, None);
}

#[test]
fn a_node_that_was_dragged_stays_while_others_come_and_go() {
    let mut app = App::new();
    let (from, other) = (app.place("d"), app.place("a"));
    let to = pos2(700.0, 60.0);
    app.drag(from, to);
    assert!(app.place("d").distance(to) < 1.0 && app.place("a").distance(other) < 1.0);
    app.nodes = vec!["new", "a", "b", "c", "d"];
    app.frame(vec![]);
    assert!(app.place("d").distance(to) < 1.0, "known by its key, not its place");
}

#[test]
fn dragging_beside_the_nodes_moves_them_all_and_a_double_click_shows_everything() {
    let mut app = App::new();
    let before = (app.place("a"), app.place("d"));
    app.drag(pos2(20.0, 20.0), pos2(120.0, 50.0));
    let by = vec2(100.0, 30.0);
    assert!(app.place("a").distance(before.0 + by) < 1.0 && app.place("d").distance(before.1 + by) < 1.0);
    app.click(pos2(5.0, 5.0), 2);
    assert!(app.place("a").distance(before.0) < 1.0);
}

#[test]
fn the_arrows_go_to_a_node_in_that_direction() {
    let mut app = App::new();
    let at = app.place("b");
    app.click(at, 1);
    app.frame(vec![]);
    let places: Vec<_> = ["a", "b", "c", "d"].into_iter().map(|n| (n, app.place(n))).collect();
    for (k, to) in [
        (Key::ArrowLeft, vec2(-1.0, 0.0)),
        (Key::ArrowRight, vec2(1.0, 0.0)),
        (Key::ArrowUp, vec2(0.0, -1.0)),
        (Key::ArrowDown, vec2(0.0, 1.0)),
    ] {
        app.chosen = Some("b");
        app.frame(vec![]);
        app.frame(key(k, Modifiers::NONE));
        let now = places.iter().find(|(n, _)| Some(*n) == app.chosen).unwrap();
        assert!(now.0 == "b" || (now.1 - at).dot(to) > 0.0, "{k:?} {now:?}");
    }
}

#[test]
fn a_node_that_is_dragged_stays_in_hand_when_others_come() {
    let mut app = App::new();
    let from = app.place("d");
    app.frame(vec![Event::PointerMoved(from)]);
    app.frame(button(from, true));
    app.frame(vec![Event::PointerMoved(from + vec2(30.0, 0.0))]);
    app.nodes = vec!["new", "a", "b", "c", "d"];
    let to = from + vec2(90.0, 5.0);
    app.frame(vec![Event::PointerMoved(to)]);
    assert!(app.place("d").distance(to) < 1.0, "{:?} {to:?}", app.place("d"));
}

#[test]
fn a_chosen_node_does_not_pull_the_user_back_when_others_come() {
    let mut app = App::new();
    app.chosen = Some("d");
    app.frame(vec![]);
    // So far down that it is out of view, and the first one is not.
    app.drag(pos2(20.0, 20.0), pos2(20.0, 120.0));
    let away = app.place("a");
    app.nodes = vec!["new", "a", "b", "c", "d"];
    app.frame(vec![]);
    assert!(app.place("a").distance(away) < 80.0, "{:?} {away:?}", app.place("a"));
}

/// Draws a graph with everything known about it, with the pointer here.
fn show(count: usize, links: &[(usize, usize)], status: impl Fn(usize) -> Status, at: Pos2) -> Vec<ClippedShape> {
    let ctx = with(Theme::default());
    let mut shapes = Vec::new();
    for input in [vec![], vec![Event::PointerMoved(at)], vec![], vec![]].into_iter().enumerate() {
        shapes = frame(&ctx, input.0 as f64, input.1, |ui| {
            let graph = Graph::new(count, |i| i.to_string()).links(links.len(), |i| links[i]).link_text(|i| format!("link {i}"));
            _ = graph.link_status(|i| Some(status(i))).status(|i| Some(status(i))).show(ui);
        });
    }
    shapes
}

#[test]
fn an_error_is_not_hidden_by_what_comes_after_it() {
    let t = Theme::default();
    let status = |i| if i == 0 { Status::Error } else { Status::Ok };
    let shapes = show(2, &[(0, 1), (0, 1)], status, pos2(5.0, 5.0));
    let mut lines = shapes.iter().filter_map(|s| if let Shape::LineSegment { stroke, .. } = &s.shape { Some(stroke.color) } else { None });
    assert_eq!(lines.next_back(), Some(Status::Error.color(&t).gamma_multiply(0.8)));
    // The marks of all nodes are on top of all nodes, and that of an error comes last.
    let filled = |s: &ClippedShape, color| matches!(&s.shape, Shape::Path(p) if p.fill == color);
    let error = shapes.iter().rposition(|s| filled(s, Status::Error.color(&t))).unwrap();
    let after = shapes[error + 1..]
        .iter()
        .any(|s| matches!(&s.shape, Shape::Circle(c) if c.fill == t.palette.accent || c.fill == Status::Ok.color(&t)));
    assert!(!after);
}

#[test]
fn the_pointer_is_told_about_the_most_serious_link_and_one_to_itself() {
    let status = |i| if i == 0 { Status::Error } else { Status::Ok };
    let said = |links: &[(usize, usize)], at| texts(&show(2, links, status, at)).into_iter().find(|t| t.contains("link"));
    let shapes = show(2, &[(0, 1)], status, pos2(5.0, 5.0));
    let line = shapes.iter().find_map(|s| if let Shape::LineSegment { points, .. } = &s.shape { Some(*points) } else { None }).unwrap();
    assert_eq!(said(&[(0, 1), (0, 1)], line[0].lerp(line[1], 0.5)).unwrap(), "0 → 1\nlink 0");
    let shapes = show(2, &[(0, 0)], status, pos2(5.0, 5.0));
    let ring = shapes.iter().find_map(|s| if let Shape::Circle(c) = &s.shape { (c.fill.a() == 0).then_some(*c) } else { None }).unwrap();
    assert_eq!(said(&[(0, 0)], ring.center - vec2(0.0, ring.radius)).unwrap(), "0 → 0\nlink 0");
}

/// How long the first frame and the later ones take. Run it with `cargo test --release -- --ignored --nocapture`.
#[test]
#[ignore = "it measures rather than checks"]
fn large_graphs() {
    for count in [100, 1000, 5000] {
        let ctx = with(Theme::default());
        let mut times = Vec::new();
        for i in 0..400 {
            let start = std::time::Instant::now();
            frame(&ctx, f64::from(i), vec![], |ui| {
                _ = Graph::new(count, |i| i.to_string()).links(count - 1, |i| (i / 4, i + 1)).show(ui);
            });
            times.push(start.elapsed());
        }
        println!(
            "{count} nodes: {:?} for the first frame, {:?} at most, {:?} at the end",
            times[0],
            times.iter().max().unwrap(),
            times[399]
        );
    }
}

/// Where the names are, and the lines, of a graph in the middle of the window.
fn names_and_lines(shapes: &[ClippedShape]) -> (Vec<Rect>, Vec<[Pos2; 2]>) {
    let name = |s: &ClippedShape| if let Shape::Text(t) = &s.shape { Some(Rect::from_min_size(t.pos, t.galley.size())) } else { None };
    let line = |s: &ClippedShape| if let Shape::LineSegment { points, .. } = &s.shape { Some(*points) } else { None };
    (shapes.iter().filter_map(name).collect(), shapes.iter().filter_map(line).collect())
}

#[test]
fn links_stop_beside_the_names_and_nothing_is_painted_behind_those() {
    let links: Vec<_> = (0..40).flat_map(|i| [(i, (i * 7 + 1) % 40), (i, (i * 3 + 2) % 40)]).filter(|(a, b)| a != b).collect();
    let t = Theme::default();
    let ctx = with(t.clone());
    let mut shapes = Vec::new();
    for time in 0..40 {
        shapes = frame(&ctx, time as f64, vec![], |ui| {
            _ = Graph::new(40, |i| format!("node {i}")).links(links.len(), |i| links[i]).show(ui);
        });
    }
    let (names, lines) = names_and_lines(&shapes);
    assert!(names.len() > 5 && lines.len() > links.len(), "some are cut: {} names, {} lines", names.len(), lines.len());
    for [from, to] in lines {
        for i in 0..=100 {
            let at = from.lerp(to, i as f32 / 100.0);
            assert!(!names.iter().any(|name| name.contains(at)), "{from:?} {to:?}");
        }
    }
    assert!(!any_rect(&shapes, |r| names.iter().any(|name| r.rect.contains_rect(*name) && r.fill.a() > 0 && r.rect.height() < 40.0)));
}

#[test]
fn a_name_on_top_of_something_has_a_ground_of_its_own() {
    // So many in so little room that the name of the chosen one is in the way of others.
    let ctx = with(Theme::default());
    let mut shapes = Vec::new();
    for time in 0..40 {
        shapes = frame(&ctx, time as f64, vec![], |ui| {
            _ = Graph::new(200, |i| format!("the name of node {i}")).select(&mut Some(0)).height(100.0).show(ui);
        });
    }
    let raised = Theme::default().palette.raised;
    assert!(any_rect(&shapes, |r| r.fill == raised));
    assert!(texts(&shapes).contains(&"the name of node 0".to_owned()));
}
