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

/// A tree in which any number of rows can be chosen, of which the app shows only some.
struct Several {
    ctx: Context,
    time: f64,
    shown: Vec<usize>,
    chosen: BTreeSet<&'static str>,
    closed: BTreeSet<&'static str>,
    selected: bool,
}

impl Several {
    fn new() -> Self {
        let (chosen, closed) = Default::default();
        let mut app = Self { ctx: with(Theme::default()), time: 0.0, shown: (0..NAMES.len()).collect(), chosen, closed, selected: false };
        app.frame(vec![], Modifiers::NONE);
        app.frame(vec![], Modifiers::NONE);
        app
    }
    fn frame(&mut self, mut events: Vec<Event>, modifiers: Modifiers) -> Vec<(String, Pos2)> {
        // Short enough for a click, and long enough between two for them not to be one.
        self.time += 0.2;
        let Self { ctx, time, shown, chosen, closed, selected } = self;
        let columns = [Column::new("Name")];
        events.insert(0, Event::ModifiersChanged(modifiers));
        let shapes = frame(ctx, *time, events, |ui| {
            let tree = TreeTable::new(&columns, shown.len(), |i| NAMES[shown[i]].1).key(|i| NAMES[shown[i]].0);
            *selected = tree.select_many(chosen).closed(closed).show(ui, |row| row.text(NAMES[shown[row.index()]].0)).selected;
        });
        let text = |s: &ClippedShape| match &s.shape {
            Shape::Text(t) if t.galley.text().len() == 1 => Some((t.galley.text().to_owned(), t.pos)),
            _ => None,
        };
        shapes.iter().filter_map(text).collect()
    }
    /// Clicks a row, or its arrow. Returns what is chosen then.
    fn click(&mut self, name: &str, away: f32, modifiers: Modifiers) -> String {
        let at = self.frame(vec![], modifiers).into_iter().find(|(n, _)| n == name).unwrap().1 + vec2(away, 8.0);
        let part = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers };
        self.frame(vec![Event::PointerMoved(at)], modifiers);
        self.frame(vec![part(true)], modifiers);
        self.frame(vec![part(false)], modifiers);
        self.now()
    }
    fn key(&mut self, pressed: Key, modifiers: Modifiers) -> String {
        self.frame(key(pressed, modifiers), modifiers);
        self.now()
    }
    fn now(&self) -> String {
        self.chosen.iter().copied().collect()
    }
}

#[test]
fn several_rows_can_be_chosen() {
    let (mut app, none, shift, ctrl) = (Several::new(), Modifiers::NONE, Modifiers::SHIFT, Modifiers::COMMAND);
    assert_eq!(app.click("b", 2.0, none), "b");
    assert!(app.selected);
    assert_eq!(app.click("e", 2.0, shift), "bcde");
    assert_eq!(app.click("c", 2.0, ctrl), "bde");
    assert_eq!(app.click("g", 2.0, ctrl), "bdeg");
    // The arrows to the sides are for one row.
    assert_eq!(app.key(Key::ArrowLeft, none), "bdeg");
    assert_eq!(app.click("d", 2.0, none), "d");
    assert_eq!(app.key(Key::ArrowLeft, none), "b");
    assert_eq!(app.key(Key::A, ctrl), "abcdefgh");
}

#[test]
fn chosen_rows_never_disappear_when_what_they_are_in_is_closed() {
    let mut app = Several::new();
    app.chosen = ["c", "d", "g"].into();
    assert_eq!(app.click("b", -10.0, Modifiers::NONE), "bg");
    // The app chooses some: all that they are in is opened.
    (app.closed, app.chosen) = (["a", "b", "g"].into(), ["d", "h"].into());
    let rows: String = app.frame(vec![], Modifiers::NONE).into_iter().map(|(name, _)| name).collect();
    assert_eq!((rows.as_str(), app.closed.len(), app.now().as_str()), ("abcdefgh", 0, "dh"));
    assert!(!app.selected, "that was not the user");
}

#[test]
fn only_what_chosen_rows_are_in_is_opened() {
    let mut app = Several::new();
    (app.closed, app.chosen) = (["a", "b", "g"].into(), ["e"].into());
    app.frame(vec![], Modifiers::NONE);
    assert_eq!(app.closed, ["b", "g"].into());
    (app.closed, app.chosen) = (["a", "b", "g"].into(), ["h"].into());
    app.frame(vec![], Modifiers::NONE);
    assert_eq!(app.closed, ["a", "b"].into());
}

#[test]
fn a_row_that_the_arrows_go_to_is_brought_into_view() {
    let mut app = App::new();
    (app.height, app.chosen) = (110.0, Some("e"));
    (0..40).for_each(|_| _ = app.frame(vec![]));
    app.click("e", 2.0);
    assert!(!app.names().contains('a'), "{}", app.names());
    app.key(Key::ArrowLeft);
    (0..40).for_each(|_| _ = app.frame(vec![]));
    assert_eq!(app.chosen, Some("a"));
    assert!(app.names().contains('a'), "{}", app.names());
}

#[test]
fn chosen_rows_that_the_app_filters_out_stay_chosen_while_others_are_added() {
    let mut app = Several::new();
    app.chosen = ["c", "f"].into();
    app.frame(vec![], Modifiers::NONE);
    app.shown = vec![5, 6];
    assert_eq!(app.click("g", 2.0, Modifiers::COMMAND), "cfg");
    assert_eq!(app.click("g", 2.0, Modifiers::NONE), "g");
}

#[test]
fn chosen_rows_that_cannot_be_seen_stay_chosen_when_the_user_does_something_else() {
    let mut app = Several::new();
    app.chosen = ["c", "f", "h"].into();
    app.frame(vec![], Modifiers::NONE);
    // The app filters "f" out, and the user closes what "c" is in.
    app.shown = vec![0, 1, 2, 3, 4, 6, 7];
    assert_eq!(app.click("b", -10.0, Modifiers::NONE), "bfh");
    // The app closes what "h" is in, and the user adds a row.
    app.closed.insert("g");
    app.frame(vec![], Modifiers::NONE);
    assert_eq!(app.click("e", 2.0, Modifiers::COMMAND), "befh");
    assert_eq!(app.click("e", 2.0, Modifiers::NONE), "e");
}

#[test]
fn an_open_menu_stays_with_its_row_when_one_comes_before_it() {
    let (ctx, mut time) = (with(Theme::default()), 0.0);
    let mut draw = |rows: &[u32], input: Vec<Event>| {
        time += 0.05;
        texts(&frame(&ctx, time, input, |ui| {
            let columns = [Column::new("Name")];
            _ = TreeTable::new(&columns, rows.len(), |_| 0).key(|i| rows[i]).show(ui, |row| {
                let key = rows[row.index()];
                row.text(format!("row {key}"));
                row.menu(|ui| _ = viewr::MenuItem::new(format!("Copy {key}")).show(ui));
            });
        }))
    };
    let menu = |texts: Vec<String>| texts.into_iter().find(|text| text.starts_with("Copy"));
    (0..2).for_each(|_| _ = draw(&[1, 2, 3], vec![]));
    secondary(pos2(100.0, 90.0)).into_iter().for_each(|input| _ = draw(&[1, 2, 3], input));
    let open = menu(draw(&[1, 2, 3], vec![]));
    assert!(open.is_some());
    draw(&[0, 1, 2, 3], vec![]);
    assert_eq!(menu(draw(&[0, 1, 2, 3], vec![])), open);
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
    let mut chosen: BTreeSet<usize> = (0..1_000_000).collect();
    let start = std::time::Instant::now();
    for i in 0..10 {
        frame(&ctx, 100.0 + f64::from(i), vec![], |ui| {
            let tree = TreeTable::new(&columns, 1_000_000, |i| usize::from(i % 10 > 0)).select_many(&mut chosen);
            _ = tree.show(ui, |row| row.text(row.index().to_string()));
        });
    }
    println!("a million rows, all chosen: {:?} a frame", start.elapsed() / 10);
}

#[test]
fn a_row_and_its_arrow_are_named_by_the_first_cell_or_by_the_app() {
    use viewr::egui::accesskit::Role;
    // What the rows and the arrows are called.
    let names = |cells: fn(&mut TreeRow<'_, '_>)| {
        let ctx = with(Theme::default());
        ctx.enable_accesskit();
        let mut out = None;
        for time in [0.0, 1.0] {
            let input = RawInput { time: Some(time), ..Default::default() };
            let columns = [Column::new("Name"), Column::new("Size")];
            let (mut chosen, mut closed) = (None, BTreeSet::new());
            let mut drawn = ctx.run_ui(input, |ui| {
                let tree = TreeTable::new(&columns, NAMES.len(), |i| NAMES[i].1).key(|i| i).height(380.0);
                _ = tree.select(&mut chosen).closed(&mut closed).show(ui, cells);
            });
            drawn.textures_delta.clear();
            out = Some(drawn);
        }
        let nodes = out.unwrap().platform_output.accesskit_update.unwrap().nodes;
        let of = |role| {
            let all = nodes.iter().filter(move |(_, node)| node.role() == role);
            // In no order of their own.
            all.map(|(_, node)| node.label().unwrap_or_default().to_owned()).collect::<BTreeSet<_>>().into_iter().collect::<String>()
        };
        (of(Role::Row), of(Role::DisclosureTriangle))
    };
    let expected = ("abcdefgh".to_owned(), "abg".to_owned());
    let text = names(|row| {
        row.text(NAMES[row.index()].0);
        row.text("size");
    });
    assert_eq!(text, expected);
    let cell = names(|row| {
        row.name(NAMES[row.index()].0);
        row.cell(|ui| _ = ui.button("x"));
        row.text("size");
    });
    assert_eq!(cell, expected);
    let both = names(|row| {
        row.name(NAMES[row.index()].0);
        row.text("another");
    });
    assert_eq!(both, expected, "the app counts most");
}

#[test]
fn a_scroll_bar_can_be_pressed_while_the_rows_disappear() {
    use viewr::egui::style::ScrollStyle;
    const SIDE: f32 = 300.0;
    for bars in [ScrollStyle::floating(), ScrollStyle::thin(), ScrollStyle::solid()] {
        // At once, or while the bar fades away.
        for (left, late) in (0..3).flat_map(|left| [0.0, 0.03, 0.06].map(|late| (left, late))) {
            for (text, y) in [1.0, 14.0].into_iter().flat_map(|text| [3.0, 40.0, 100.0, 290.0].map(|y| (text, y))) {
                let (ctx, at) = (with(Theme::default().text_size(text)), pos2(SIDE - 4.0, y));
                let draw = |time, count, events| {
                    frame(&ctx, time, events, |ui| {
                        ui.spacing_mut().scroll = bars;
                        ui.set_max_width(SIDE);
                        TreeTable::new(&[Column::new("name")], count, |_| 0).height(SIDE).show(ui, |row| row.text("a row"));
                    });
                };
                for time in 0..3 {
                    draw(f64::from(time), 500, vec![Event::PointerMoved(at)]);
                }
                if late > 0.0 {
                    draw(3.0, left, vec![]);
                }
                draw(3.0 + late, left, button(at, true));
                draw(3.1 + late, left, button(at, false));
            }
        }
    }
}
