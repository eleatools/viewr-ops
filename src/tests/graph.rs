use super::*;
use crate::views::{LINKED, placed};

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
