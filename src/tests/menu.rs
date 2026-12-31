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

const VIEWS: [&str; 3] = ["Stream", "Timeline", "Graph"];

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
        let beside = [pos2(500.0, 90.0), pos2(800.0, 15.0), pos2(20.0, 200.0)][app.view];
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
