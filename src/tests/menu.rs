use super::*;
use viewr::MenuItem;

/// Which view is drawn, what is in it, and what its menu was for.
struct App {
    ctx: Context,
    time: f64,
    view: usize,
    menus: bool,
    items: Vec<u32>,
    dropped: usize,
    chosen: Option<u32>,
    copied: Option<u32>,
}

const VIEWS: [&str; 5] = ["Stream", "Timeline", "Graph", "Sequence", "Diff"];

impl App {
    fn new(view: usize) -> Self {
        let mut app = Self {
            ctx: with(Theme::default()),
            time: 0.0,
            view,
            menus: true,
            items: (0..4).collect(),
            dropped: 0,
            chosen: None,
            copied: None,
        };
        app.frame(vec![]);
        app.frame(vec![]);
        app
    }
    fn frame(&mut self, input: Vec<Event>) -> Vec<ClippedShape> {
        self.time += 0.05;
        let Self { ctx, view, menus, items, dropped, chosen, copied, .. } = self;
        let mut menu = |ui: &mut Ui, key: &u32| {
            if MenuItem::new(format!("Copy {key}")).show(ui).clicked() {
                *copied = Some(*key);
            }
        };
        let (count, key) = (items.len(), |i: usize| items[i]);
        frame(ctx, self.time, input, |ui| match view {
            0 => {
                let stream = Stream::new(count, |i| format!("item {}", items[i])).key(key).dropped(*dropped);
                let stream = stream.select(chosen).height(100.0);
                _ = if *menus { stream.menu(&mut menu) } else { stream }.show(ui);
            }
            1 => {
                let events = Events::new(count, |i| (Span::moment(i128::from(items[i]) * 100 + 50), None));
                let lanes = [Lane::new("", &events).key(key)];
                let timeline = Timeline::new(&lanes).whole(0..1000).select(chosen);
                _ = if *menus { timeline.menu(&mut menu) } else { timeline }.show(ui);
            }
            3 => {
                let sequence = Sequence::new(&["a", "b"], count, |_| (0, 1)).label(|i| format!("item {}", items[i])).key(key);
                let sequence = sequence.select(chosen).height(300.0);
                _ = if *menus { sequence.menu(&mut menu) } else { sequence }.show(ui);
            }
            4 => {
                let diff = Diff::new(count, |i| (Some(i), None)).texts(|i| format!("item {}", items[i]), |_| "").key(key);
                let diff = diff.select(chosen).height(300.0);
                _ = if *menus { diff.menu(&mut menu) } else { diff }.show(ui);
            }
            _ => {
                let graph = Graph::new(count, |i| format!("item {}", items[i])).key(key).select(chosen);
                _ = if *menus { graph.menu(&mut menu) } else { graph }.show(ui);
            }
        })
    }
    /// The middle of an item on the screen.
    fn place(&mut self, item: u32) -> Pos2 {
        if self.view == 1 {
            return pos2((item as f32 + 0.5) * WIDTH / 10.0, 15.0);
        }
        let name = format!("item {item}");
        let shapes = self.frame(vec![]);
        let of = |s: &ClippedShape| match &s.shape {
            Shape::Text(t) if t.galley.text() == name => Some(t.pos + t.galley.size() / 2.0),
            _ => None,
        };
        let at = shapes.iter().find_map(of).unwrap();
        if self.view == 2 { at - vec2(0.0, 17.0) } else { at }
    }
    /// Clicks there with the secondary button. Returns the item that the menu is for.
    fn open(&mut self, at: Pos2) -> Option<u32> {
        secondary(at).into_iter().for_each(|input| _ = self.frame(input));
        self.menu().map(|(item, _)| item)
    }
    /// The item that the menu is for, and where its row is.
    fn menu(&mut self) -> Option<(u32, Pos2)> {
        self.frame(vec![]);
        let shapes = self.frame(vec![]);
        shapes.iter().find_map(|s| {
            fn find(s: &Shape) -> Option<(u32, Pos2)> {
                match s {
                    Shape::Vec(v) => v.iter().find_map(find),
                    Shape::Text(t) => Some((t.galley.text().strip_prefix("Copy ")?.parse().ok()?, t.pos + t.galley.size() / 2.0)),
                    _ => None,
                }
            }
            find(&s.shape)
        })
    }
}

/// Runs a check with each view that has a menu.
fn each(check: impl Fn(&mut App, &str)) {
    for (view, name) in VIEWS.iter().enumerate() {
        check(&mut App::new(view), name);
    }
}

#[test]
fn it_is_for_the_item_under_the_pointer_which_is_chosen() {
    each(|app, name| {
        let at = app.place(2);
        assert_eq!(app.open(at), Some(2), "{name}");
        assert_eq!(app.chosen, Some(2), "{name}");
        let row = app.menu().unwrap().1;
        for input in [vec![Event::PointerMoved(row)], button(row, true), button(row, false)] {
            app.frame(input);
        }
        assert_eq!((app.copied, app.menu()), (Some(2), None), "{name}: it closes once something is chosen in it");
    });
}

#[test]
fn it_stays_with_its_item_while_others_come_and_go() {
    each(|app, name| {
        let at = app.place(2);
        app.open(at);
        app.items.extend(4..8);
        assert_eq!(app.menu().map(|m| m.0), Some(2), "{name}: when others come");
        app.items.remove(0);
        app.dropped += 1;
        assert_eq!(app.menu().map(|m| m.0), Some(2), "{name}: when others go");
        app.items.retain(|item| *item != 2);
        assert_eq!(app.menu(), None, "{name}: when it goes itself");
        app.items.push(2);
        assert_eq!(app.menu(), None, "{name}: it does not open again by itself");
    });
}

#[test]
fn beside_the_items_there_is_none_and_the_choice_stays() {
    each(|app, name| {
        app.chosen = Some(1);
        let beside = [pos2(500.0, 90.0), pos2(800.0, 15.0), pos2(20.0, 200.0), pos2(500.0, 280.0), pos2(500.0, 280.0)][app.view];
        assert_eq!(app.open(beside), None, "{name}");
        assert_eq!(app.chosen, Some(1), "{name}");
        // Also when that of an item is open.
        let at = app.place(2);
        assert_eq!(app.open(at), Some(2), "{name}");
        assert_eq!(app.open(beside), None, "{name}");
    });
}

#[test]
fn it_moves_on_to_another_item() {
    each(|app, name| {
        let (first, second) = (app.place(0), app.place(3));
        assert_eq!(app.open(first), Some(0), "{name}");
        // The first click may only close the one that is open, as it can be in front.
        let opened = app.open(second).or_else(|| app.open(second));
        assert_eq!(opened, Some(3), "{name}");
    });
}

#[test]
fn without_one_a_click_with_the_secondary_button_changes_nothing() {
    each(|app, name| {
        (app.menus, app.chosen) = (false, Some(1));
        let at = app.place(2);
        assert_eq!((app.open(at), app.chosen), (None, Some(1)), "{name}");
    });
}

#[test]
fn it_opens_in_a_view_where_nothing_can_be_chosen_and_for_the_most_serious_of_several() {
    let (ctx, mut time, mut opened) = (with(Theme::default()), 0.0, None);
    let events = Events::new(40, |i| (Span::moment(500 + i as i128 % 4), (i == 20).then_some(viewr::Status::Error)));
    let lanes = [Lane::new("", &events)];
    for input in [vec![], vec![]].into_iter().chain(secondary(pos2(6.0, 15.0))).chain([vec![], vec![]]) {
        time += 0.05;
        _ = frame(&ctx, time, input, |ui| {
            _ = Timeline::new(&lanes).whole(0..100_000).menu(|_, event| opened = Some(*event)).show(ui);
        });
    }
    assert_eq!(opened, Some(20));
}

/// Clicks there with the secondary button in a view that is given a place to note what its menu was for. Returns that, also a while later.
fn asked<K: Clone + PartialEq + std::fmt::Debug>(at: Pos2, mut draw: impl FnMut(&mut Ui, &mut dyn FnMut(&K))) -> Option<K> {
    let ctx = with(Theme::default());
    let mut opened = None;
    for (i, input) in [vec![], vec![]].into_iter().chain(secondary(at)).chain([vec![], vec![]]).enumerate() {
        opened = None;
        _ = frame(&ctx, i as f64 * 0.05, input, |ui| draw(ui, &mut |key: &K| opened = Some(key.clone())));
    }
    opened
}

#[test]
fn that_of_a_cell_chooses_it() {
    let mut chosen = None;
    let mut at = |at| {
        asked(at, |ui, note| {
            _ = Matrix::new(3, 5, |_, _| 1.0).select(&mut chosen).menu(|_, cell| note(cell)).show(ui);
        })
    };
    assert_eq!(at(pos2(80.0, 30.0)), Some((1, 1)));
    assert_eq!(at(pos2(900.0, 30.0)), None, "beside them");
    assert_eq!(chosen, Some((1, 1)));
}

#[test]
fn that_of_a_moment_chooses_it() {
    let lines = [Line::new("", 11, |i| (i as i128 * 100, 1.0))];
    let mut chosen = None;
    let moment = asked(pos2(600.0, 80.0), |ui, note| {
        _ = LineChart::new(&lines).side(0.0).select(&mut chosen).menu(|_, moment| note(moment)).show(ui);
    });
    assert_eq!((moment, chosen), (Some(600), Some(600)));
    let moment = asked(pos2(600.0, 80.0), |ui, note| _ = LineChart::new(&lines).side(0.0).menu(|_, moment| note(moment)).show(ui));
    assert_eq!(moment, Some(600), "also where none can be chosen");
}

#[test]
fn that_of_a_bar_is_for_what_it_covers_and_leaves_the_range_alone() {
    let mut range = Some(Span::new(100, 300));
    let with_range = asked(pos2(450.0, 20.0), |ui, note| {
        _ = ActivityBar::new(0..1000, 10, |_| 1.0).range(&mut range).menu(|_, bar| note(bar)).show(ui);
    });
    let without = asked(pos2(450.0, 20.0), |ui, note| _ = ActivityBar::new(0..1000, 10, |_| 1.0).menu(|_, bar| note(bar)).show(ui));
    assert_eq!((with_range, without, range), (Some(Span::new(400, 500)), Some(Span::new(400, 500)), Some(Span::new(100, 300))));
    let below = asked(pos2(450.0, 50.0), |ui, note| _ = ActivityBar::new(0..1000, 10, |_| 1.0).menu(|_, bar| note(bar)).show(ui));
    assert_eq!(below, None);
}

#[test]
fn that_of_bytes_is_for_those_that_are_chosen_or_the_one_under_the_pointer() {
    let regions = [Region::new(0x1000..0x1010, "header"), Region::new(0x1004..0x1008, "length")];
    let ask = |at: Pos2, mut chosen: Option<Span>| {
        let bytes = asked(at, |ui, note| {
            let hex = HexView::new(64, |i| Some(i as u8)).start(0x1000).regions(&regions);
            _ = hex.select(&mut chosen).menu(|_, bytes| note(bytes)).show(ui);
        });
        assert!(bytes.is_none() || bytes == chosen, "{bytes:?} {chosen:?}");
        bytes
    };
    let first = (0..200).map(|x| pos2(x as f32, 10.0)).find(|at| ask(*at, None) == Some(Span::new(0x1000, 0x1001))).unwrap();
    let (all, others) = (Span::new(0x1000, 0x1020), Span::new(0x1010, 0x1012));
    assert_eq!(ask(first, Some(all)), Some(all));
    assert_eq!(ask(first, Some(others)), Some(Span::new(0x1000, 0x1001)));
    assert_eq!(ask(pos2(990.0, 10.0), Some(others)), Some(Span::new(0x1000, 0x1010)), "by the name of a region");
    assert_eq!(ask(pos2(first.x, 390.0), Some(others)), None, "below the last row");
}

#[test]
fn one_that_is_open_goes_with_what_it_is_for() {
    let ctx = with(Theme::default());
    let (mut time, mut opened) = (0.0, 0);
    let mut draw = |rows: usize, input: Vec<Event>| {
        time += 0.05;
        opened = 0;
        _ = frame(&ctx, time, input, |ui| _ = Matrix::new(rows, 5, |_, _| 1.0).menu(|_, _| opened += 1).show(ui));
        opened > 0
    };
    draw(3, vec![]);
    secondary(pos2(80.0, 55.0)).into_iter().for_each(|input| _ = draw(3, input));
    assert!(draw(3, vec![]));
    assert!(!draw(2, vec![]) && !draw(3, vec![]), "its row is gone");
}
