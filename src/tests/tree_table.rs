use super::*;
use std::collections::BTreeSet;
use viewr::Column;

/// a (b (c, d), e), f, g (h)
const NAMES: [(&str, usize); 8] = [("a", 0), ("b", 1), ("c", 2), ("d", 2), ("e", 1), ("f", 0), ("g", 0), ("h", 1)];

struct App {
    ctx: Context,
    time: f64,
    chosen: Option<&'static str>,
    closed: BTreeSet<&'static str>,
    height: f32,
    last: Option<TreeTableResponse<&'static str>>,
}

impl App {
    fn new() -> Self {
        let mut app = Self { ctx: with(Theme::default()), time: 0.0, chosen: None, closed: BTreeSet::new(), height: 380.0, last: None };
        app.frame(vec![]);
        app.frame(vec![]);
        app
    }
    /// The names that are drawn, each with where it starts.
    fn frame(&mut self, input: Vec<Event>) -> Vec<(String, Pos2)> {
        self.time += 1.0;
        self.at(self.time, input)
    }
    fn at(&mut self, time: f64, input: Vec<Event>) -> Vec<(String, Pos2)> {
        let Self { ctx, chosen, closed, last, height, .. } = self;
        let shapes = frame(ctx, time, input, |ui| {
            let columns = [Column::new("Name")];
            let tree = TreeTable::new(&columns, NAMES.len(), |i| NAMES[i].1).key(|i| NAMES[i].0).height(*height);
            *last = Some(tree.select(chosen).closed(closed).show(ui, |row| row.text(NAMES[row.index()].0)));
        });
        let text = |s: &ClippedShape| match &s.shape {
            Shape::Text(t) if t.galley.text().len() == 1 => Some((t.galley.text().to_owned(), t.pos)),
            _ => None,
        };
        shapes.iter().filter_map(text).collect()
    }
    fn names(&mut self) -> String {
        self.frame(vec![]).into_iter().map(|(name, _)| name).collect()
    }
    fn click(&mut self, name: &str, away: f32) {
        let at = self.frame(vec![]).into_iter().find(|(n, _)| n == name).unwrap().1 + vec2(away, 8.0);
        self.frame(vec![Event::PointerMoved(at)]);
        self.frame(button(at, true));
        self.at(self.time + 0.05, button(at, false));
    }
    fn key(&mut self, pressed: Key) {
        self.frame(key(pressed, Modifiers::NONE));
        self.frame(vec![]);
    }
}

#[test]
fn rows_are_further_in_the_deeper_they_are() {
    let rows = App::new().frame(vec![]);
    assert_eq!(rows.iter().map(|(n, _)| n.as_str()).collect::<String>(), "abcdefgh");
    let x = |i: usize| rows[i].1.x;
    assert!(x(0) < x(1) && x(1) < x(2) && x(2) == x(3) && x(1) == x(4) && x(0) == x(5));
}

#[test]
fn an_arrow_closes_a_row_and_opens_it_again_without_choosing_it() {
    let mut app = App::new();
    app.click("b", -10.0);
    assert_eq!((app.names().as_str(), app.chosen), ("abefgh", None));
    app.click("a", -10.0);
    assert_eq!(app.names(), "afgh");
    app.click("a", -10.0);
    assert_eq!(app.names(), "abefgh", "b is still closed");
    app.click("f", -10.0);
    assert_eq!((app.names().as_str(), app.chosen), ("abefgh", Some("f")), "without anything inside, there is no arrow");
}

#[test]
fn the_left_and_right_arrows_walk_through_the_levels() {
    let mut app = App::new();
    app.click("d", 2.0);
    assert_eq!(app.chosen, Some("d"));
    app.frame(vec![]);
    for (pressed, chosen, names) in [
        (Key::ArrowLeft, "b", "abcdefgh"),
        (Key::ArrowLeft, "b", "abefgh"),
        (Key::ArrowLeft, "a", "abefgh"),
        (Key::ArrowRight, "b", "abefgh"),
        (Key::ArrowRight, "b", "abcdefgh"),
        (Key::ArrowDown, "c", "abcdefgh"),
        (Key::ArrowRight, "c", "abcdefgh"),
    ] {
        app.key(pressed);
        assert_eq!((app.chosen, app.names().as_str()), (Some(chosen), names));
    }
}

#[test]
fn a_chosen_row_never_disappears() {
    let mut app = App::new();
    app.click("c", 2.0);
    app.click("a", -10.0);
    assert_eq!((app.names().as_str(), app.chosen), ("afgh", Some("a")));
    // The app chooses one inside: what it is in is opened.
    app.closed.insert("b");
    app.chosen = Some("d");
    app.frame(vec![]);
    assert_eq!(app.names(), "abcdefgh");
    assert!(!app.last.unwrap().selected, "that was not the user");
}

#[test]
fn a_row_that_the_app_chose_is_brought_into_view() {
    let mut app = App::new();
    app.height = 110.0;
    let before = app.names();
    assert!(!before.contains('h'));
    app.chosen = Some("h");
    for _ in 0..40 {
        app.frame(vec![]);
    }
    assert!(app.names().contains('h'), "{}", app.names());
}

#[test]
fn a_double_click_opens_a_row() {
    let mut app = App::new();
    let at = app.frame(vec![]).into_iter().find(|(n, _)| n == "e").unwrap().1 + vec2(2.0, 8.0);
    let time = app.time;
    for (after, pressed) in [(1.0, true), (1.05, false), (1.1, true), (1.15, false)] {
        app.at(time + after, button(at, pressed));
    }
    assert_eq!(app.last.unwrap().opened, Some("e"));
}

#[test]
fn a_chosen_row_that_comes_back_in_the_middle_is_found_again() {
    let ctx = with(Theme::default());
    let mut chosen = Some(50);
    let mut time = 0.0;
    let mut show = |rows: Vec<usize>| {
        let mut shapes = Vec::new();
        // Long enough to scroll to it.
        for _ in 0..40 {
            time += 1.0;
            shapes = frame(&ctx, time, vec![], |ui| {
                let columns = [Column::new("Name")];
                let tree = TreeTable::new(&columns, rows.len(), |_| 0).key(|i| rows[i]).select(&mut chosen).height(150.0);
                _ = tree.show(ui, |row| row.text(format!("row {}", rows[row.index()])));
            });
        }
        texts(&shapes).contains(&"row 50".to_owned())
    };
    assert!(!show((0..100).filter(|i| *i != 50).collect()));
    assert!(show((0..100).collect()));
}

/// How long a frame takes with a million rows, of which some are closed.
#[test]
#[ignore = "it measures rather than checks"]
fn a_million_rows() {
    let ctx = with(Theme::default());
    let columns = [Column::new("Name")];
    let mut closed: BTreeSet<usize> = (0..1_000_000).step_by(1000).collect();
    let start = std::time::Instant::now();
    for i in 0..50 {
        frame(&ctx, f64::from(i), vec![], |ui| {
            let tree = TreeTable::new(&columns, 1_000_000, |i| usize::from(i % 10 > 0)).closed(&mut closed);
            _ = tree.show(ui, |row| row.text(row.index().to_string()));
        });
    }
    println!("a million rows, some closed: {:?} a frame", start.elapsed() / 50);
}
