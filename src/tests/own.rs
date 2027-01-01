//! What an app changes about how a view looks and works.

use super::*;
use viewr::{Column, Status, egui::Color32};

const RED: Color32 = Color32::from_rgb(250, 1, 2);
const FAR: &str = "a name that is long enough to need more than all of the room that there is for it";

/// Everything that is drawn after the pointer has been here for a while.
fn look(at: Pos2, mut draw: impl FnMut(&mut Ui)) -> Vec<String> {
    let ctx = with(Theme::default());
    let mut out = vec![];
    for (time, input) in [(0.0, vec![]), (0.1, vec![Event::PointerMoved(at)]), (1.5, vec![]), (3.0, vec![]), (4.0, vec![])] {
        out = frame(&ctx, time, input, &mut draw);
    }
    out.iter().map(|s| format!("{:?} {:?}", s.clip_rect, s.shape)).collect()
}

/// The text that is said about what is here.
fn said(at: Pos2, draw: impl FnMut(&mut Ui)) -> Vec<String> {
    let ctx = with(Theme::default());
    let mut draw = draw;
    let before = texts(&frame(&ctx, 0.0, vec![], &mut draw)).len();
    let mut out = vec![];
    for (time, input) in [(0.1, vec![Event::PointerMoved(at)]), (1.5, vec![]), (3.0, vec![]), (4.0, vec![])] {
        out = texts(&frame(&ctx, time, input, &mut draw));
    }
    out.split_off(before.min(out.len()))
}

/// Whether something is drawn in this colour.
fn drawn_in(color: Color32, draw: impl FnMut(&mut Ui)) -> bool {
    let color = format!("{color:?}");
    look(pos2(-50.0, -50.0), draw).iter().any(|s| s.contains(&color))
}

/// Checks that each size changes what is drawn in one of these pictures, and that one that cannot be used does not.
macro_rules! every_size_counts {
    ($sizes:ident { $($size:ident)* } $at:expr, $($draw:expr),+) => {{
        let draws: Vec<Box<dyn Fn(&mut Ui, &dyn Fn(&mut $sizes))>> = vec![$(Box::new($draw)),+];
        let all = |change: &dyn Fn(&mut $sizes)| draws.iter().map(|draw| look($at, |ui| draw(ui, change))).collect::<Vec<_>>();
        let usual = all(&|_| {});
        $(
            let what = concat!(stringify!($sizes), ".", stringify!($size));
            assert_ne!(all(&|s| s.$size = s.$size * 1.7 + 1.0), usual, "{what}");
            for not in [f32::NAN, -1.0, f32::NEG_INFINITY] {
                assert_eq!(all(&|s| s.$size = not), usual, "{what} {not}");
            }
            for extreme in [0.0, f32::MAX, f32::INFINITY] {
                all(&|s| s.$size = extreme);
            }
        )*
    }};
}

#[test]
fn every_size_changes_what_is_drawn() {
    every_size_counts!(ActivityBarSizes { gap edge } pos2(300.0, 20.0), |ui, change| {
        _ = ActivityBar::new(0..100, 20, |i| i as f64).range(&mut Some(Span::new(20, 50))).sizes(change).show(ui);
    });
    let near = Events::new(9, |i| (Span::moment([0, 200, 206, 212, 218, 500, 500, 700, 1000][i]), None));
    let long = Events::new(2, |i| (Span::new(i as i128 * 500, i as i128 * 500 + 200), None));
    let lanes = [Lane::new(FAR, &near), Lane::new("", &long).key(|i| 100 + i)];
    let links = [Link::new((1, 0), (1, 1))];
    every_size_counts!(TimelineSizes { row bar lane apart moment beside names chosen arrow } pos2(-9.0, -9.0), |ui, change| {
        _ = Timeline::new(&lanes).links(&links).select(&mut Some(101)).sizes(change).show(ui);
    });
    let lines =
        [Line::new("one", 5, |i| (i as i128 * 10, [1.0, f64::NAN, 2.0, 8.0, 3.0][i])), Line::new("two", 5, |i| (i as i128 * 10, 5.0))];
    let limits = [Threshold::new(7.0, "limit")];
    every_size_counts!(LineChartSizes { line dot point swatch beside between marks_apart dash dash_gap } pos2(700.0, 60.0), |ui, change| {
        _ = LineChart::new(&lines).thresholds(&limits).sizes(change).show(ui);
    });
    every_size_counts!(StreamSizes { line_gap between side sources } pos2(-9.0, -9.0), |ui, change| {
        _ = Stream::new(9, |i| i.to_string()).source(|_| FAR).sizes(change).show(ui);
    });
    let sequence = |participants: &'static [&'static str]| {
        move |ui: &mut Ui, change: &dyn Fn(&mut SequenceSizes)| {
            let sequence = Sequence::new(participants, 5, |i| (i % 3, i % 2)).label(|_| "text").at(Axis::positions(), |i| i as i128);
            _ = sequence.status(|_| Some(Status::Error)).sizes(change).show(ui);
        }
    };
    every_size_counts!(
        SequenceSizes { participant row_gap side between line arrow status }
        pos2(-9.0, -9.0), sequence(&["a", "b", "c"]), sequence(&["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"])
    );
    every_size_counts!(DiffSizes { line_gap between side } pos2(-9.0, -9.0), |ui, change| {
        _ = Diff::new(5, |i| (Some(i), (i % 2 == 0).then_some(i))).texts(|_| "old", |_| "new").sizes(change).show(ui);
    });
    let columns = [Column::new("Name")];
    every_size_counts!(TreeTableSizes { indent arrow_room arrow arrow_line } pos2(-9.0, -9.0), |ui, change| {
        TreeTable::new(&columns, 3, |i| i).closed(&mut Default::default()).sizes(change).show(ui, |row| row.text("text"));
    });
    let regions = [Region::new(2..5, "header")];
    every_size_counts!(HexViewSizes { row_gap side between group_gap underline } pos2(-9.0, -9.0), |ui, change| {
        _ = HexView::new(99, |i| Some(i as u8)).regions(&regions).sizes(change).show(ui);
    });
    let matrix = |columns: usize| {
        move |ui: &mut Ui, change: &dyn Fn(&mut MatrixSizes)| {
            let matrix = Matrix::new(3, columns, |row, column| (row * column) as f64).rows(|_| FAR).columns(|_| FAR);
            _ = matrix.select(&mut Some((1, 1))).sizes(change).show(ui);
        }
    };
    every_size_counts!(
        MatrixSizes { narrowest widest cell_height gap beside names turned scale_width scale_height chosen }
        pos2(-9.0, -9.0), matrix(2), matrix(300)
    );
    every_size_counts!(GraphSizes { node status name_width name_gap edges arrow line chosen } pos2(-9.0, -9.0), |ui, change| {
        let graph = Graph::new(4, |i| format!("{i} {FAR}")).links(2, |i| (i, i + 1)).status(|i| (i == 3).then_some(Status::Warn));
        _ = graph.select(&mut Some(0)).sizes(change).show(ui);
    });
}

#[test]
fn the_sizes_start_from_those_of_the_density() {
    let of = |density| {
        let (ctx, mut row) = (with(Theme::default().density(density)), 0.0);
        frame(&ctx, 0.0, vec![], |ui| _ = Timeline::<usize>::new(&[]).sizes(|s| row = s.row).show(ui));
        row
    };
    assert!(of(viewr::Density::Compact) < of(viewr::Density::Comfortable));
}

#[test]
fn the_ends_of_a_range_are_taken_hold_of_from_as_far_as_the_app_says() {
    let start = |grab: f32| {
        let (ctx, mut range) = (with(Theme::default()), Some(Span::new(300, 700)));
        let (from, to) = (pos2(320.0, 20.0), pos2(220.0, 20.0));
        for (i, input) in [vec![], button(from, true), vec![Event::PointerMoved(to)], button(to, false)].into_iter().enumerate() {
            frame(&ctx, i as f64, input, |ui| {
                _ = ActivityBar::new(0..1000, 10, |_| 1.0).range(&mut range).sizes(|s| s.grab = grab).show(ui);
            });
        }
        range.unwrap()
    };
    // The end alone, or the whole range.
    assert_eq!((start(40.0).end(), start(6.0).end()), (700, 600));
}

#[test]
fn an_item_can_have_a_colour_of_its_own_and_the_others_keep_theirs() {
    let own = |i: usize| (i == 1).then_some(RED);
    let none = |_: usize| None;
    for (some, color) in [(true, &own as &dyn Fn(usize) -> Option<Color32>), (false, &none)] {
        let stream = |ui: &mut Ui| _ = Stream::new(3, |i| i.to_string()).color(color).show(ui);
        assert_eq!(drawn_in(RED, stream), some, "a line");
        let calls = |ui: &mut Ui| _ = Sequence::new(&["a", "b"], 3, |_| (0, 1)).color(color).status(|_| Some(Status::Ok)).show(ui);
        assert_eq!(drawn_in(RED, calls), some, "a message");
        let hex = |ui: &mut Ui| _ = HexView::new(3, |i| Some(i as u8)).byte_color(|i| color(i as usize)).show(ui);
        assert_eq!(drawn_in(RED, hex), some, "a byte");
        let nodes = |ui: &mut Ui| _ = Graph::new(3, |i| i.to_string()).kinds(&["a"], |_| 0).color(color).show(ui);
        assert_eq!(drawn_in(RED, nodes), some, "a node");
        // One that belongs to the chosen node is not see-through, or it would be another colour here.
        let links = |ui: &mut Ui| {
            let graph = Graph::new(3, |i| i.to_string()).links(2, |i| (i, i + 1)).link_status(|_| Some(Status::Error));
            _ = graph.link_color(color).show(ui);
        };
        assert_eq!(drawn_in(RED.gamma_multiply(0.8), links), some, "a link");
        let cells = |ui: &mut Ui| _ = Matrix::new(1, 3, |_, i| i as f64).color(|v| color(v as usize)).between(0.0, 100.0).show(ui);
        assert_eq!(drawn_in(RED, cells), some, "a cell");
    }
    let limit = |limit: Threshold| {
        move |ui: &mut Ui| _ = LineChart::new(&[Line::new("", 1, |_| (0, 1.0))]).thresholds(std::slice::from_ref(&limit)).show(ui)
    };
    assert!(drawn_in(RED, limit(Threshold::new(1.0, "").color(RED).status(Status::Ok))));
    assert!(!drawn_in(RED, limit(Threshold::new(1.0, "").status(Status::Ok))));
}

#[test]
fn the_scale_of_a_matrix_goes_through_every_amount_and_all_of_them_are_numbers() {
    for (low, high) in [(0.0, 23.0), (f64::MIN, f64::MAX), (-1.0, 1.0)] {
        let asked = std::cell::RefCell::new(Vec::new());
        let color = |v: f64| {
            asked.borrow_mut().push(v);
            None
        };
        look(pos2(-9.0, -9.0), |ui| _ = Matrix::new(1, 4, |_, _| f64::NAN).between(low, high).color(color).show(ui));
        let asked = asked.into_inner();
        assert!(asked.iter().all(|v| (low..=high).contains(v)), "{asked:?}");
        assert!(asked.contains(&low) && asked.contains(&high), "{asked:?}");
        assert!(asked.chunks(24).all(|scale| scale.is_sorted()), "{asked:?}");
    }
}

#[test]
fn an_app_can_say_something_else_about_an_item_or_nothing() {
    let events = Events::new(1, |_| (Span::new(100, 900), None));
    for (own, expected) in [("mine", vec!["mine".to_owned()]), ("", vec![])] {
        let bar = |ui: &mut Ui| _ = ActivityBar::new(0..10, 10, |_| 1.0).tooltip(|_| own).show(ui);
        assert_eq!(said(pos2(300.0, 20.0), bar), expected, "a bar");
        let lanes = [Lane::new("", &events).label(|_| "label").text(|_| "text").tooltip(|_| own)];
        assert_eq!(said(pos2(500.0, 15.0), |ui| _ = Timeline::new(&lanes).whole(0..1000).show(ui)), expected, "an event");
        let stream = |ui: &mut Ui| _ = Stream::new(3, |i| i.to_string()).tooltip(|_| own).show(ui);
        assert_eq!(said(pos2(300.0, 10.0), stream), expected, "a line");
        let calls = |ui: &mut Ui| _ = Sequence::new(&["a", "b"], 3, |_| (0, 1)).tooltip(|_| own).show(ui);
        assert_eq!(said(pos2(300.0, 40.0), calls), expected, "a message");
        let diff = |ui: &mut Ui| _ = Diff::new(3, |i| (Some(i), None)).tooltip(|_| own).show(ui);
        assert_eq!(said(pos2(300.0, 10.0), diff), expected, "a row");
        let hex = |ui: &mut Ui| _ = HexView::new(99, |i| Some(i as u8)).tooltip(|_| own).show(ui);
        assert_eq!(said(pos2(200.0, 10.0), hex), expected, "a byte");
        let cells = |ui: &mut Ui| _ = Matrix::new(2, 2, |_, _| 1.0).tooltip(|_, _| own).show(ui);
        assert_eq!(said(pos2(20.0, 10.0), cells), expected, "a cell");
        let node = |ui: &mut Ui| _ = Graph::new(1, |_| "node").tooltip(|_| own).show(ui);
        assert_eq!(said(pos2(500.0, 160.0), node), expected, "a node");
        // To itself, as a loop above the only node.
        let link = |own: &'static str| {
            move |ui: &mut Ui| _ = Graph::new(1, |_| "node").links(1, |_| (0, 0)).link_text(|_| "text").link_tooltip(move |_| own).show(ui)
        };
        let at = (110..150).map(|y| pos2(500.0, y as f32)).find(|at| said(*at, link("here")) == ["here"]).unwrap();
        assert_eq!(said(at, link(own)), expected, "a link");
    }
}

#[test]
fn a_mark_that_stands_for_several_still_says_how_many() {
    let events = Events::new(40, |_| (Span::moment(500), None));
    let lanes = [Lane::new("", &events).tooltip(|_| "mine")];
    let said = said(pos2(501.0, 15.0), |ui| _ = Timeline::new(&lanes).whole(0..1000).show(ui)).concat();
    assert!(said.contains("× 40") && said.ends_with("\n\nmine"), "{said}");
}

/// What the user changed in the views that have [`Controls`].
#[derive(Debug, Default, Clone, PartialEq)]
struct Changed {
    range: Option<Span>,
    item: Option<usize>,
    cell: Option<(usize, usize)>,
    moment: Option<i128>,
    bytes: Option<Span>,
    opened: bool,
}

/// One of the views, and what is done in it.
struct App<'a> {
    ctx: Context,
    time: f64,
    view: usize,
    controls: &'a dyn Fn(&mut Controls),
    now: Changed,
}

const VIEWS: [&str; 9] = ["ActivityBar", "Timeline", "LineChart", "Stream", "HexView", "Matrix", "Sequence", "Diff", "Graph"];
/// A place in each view where there is something, and one beside it.
const ON: [Pos2; 9] = [
    pos2(450.0, 20.0),
    pos2(500.0, 15.0),
    pos2(500.0, 60.0),
    pos2(300.0, 10.0),
    pos2(200.0, 10.0),
    pos2(100.0, 10.0),
    pos2(300.0, 40.0),
    pos2(300.0, 10.0),
    pos2(500.0, 160.0),
];

impl<'a> App<'a> {
    fn new(view: usize, controls: &'a dyn Fn(&mut Controls)) -> Self {
        let now = Changed { range: Some(Span::new(400, 600)), ..Default::default() };
        let mut app = Self { ctx: with(Theme::default()), time: 0.0, view, controls, now };
        app.frame(vec![]);
        app
    }
    fn frame(&mut self, input: Vec<Event>) {
        self.time += 0.05;
        let (view, change, now) = (self.view, self.controls, &mut self.now);
        let shapes = frame(&self.ctx, self.time, input, |ui| match view {
            0 => _ = ActivityBar::new(0..1000, 10, |_| 1.0).range(&mut now.range).controls(change).show(ui),
            1 => {
                let events = Events::new(3, |i| (Span::moment(i as i128 * 100 + 400), None));
                let lanes = [Lane::new("", &events)];
                let timeline = Timeline::new(&lanes).whole(0..1000).range(&mut now.range).select(&mut now.item);
                now.opened |= timeline.controls(change).show(ui).opened.is_some();
            }
            2 => {
                let lines = [Line::new("", 11, |i| (i as i128 * 100, 1.0))];
                _ = LineChart::new(&lines).range(&mut now.range).select(&mut now.moment).controls(change).show(ui);
            }
            3 => now.opened |= Stream::new(9, |i| i.to_string()).select(&mut now.item).controls(change).show(ui).opened.is_some(),
            4 => _ = HexView::new(999, |_| None).select(&mut now.bytes).controls(change).show(ui),
            5 => now.opened |= Matrix::new(3, 9, |_, _| 1.0).select(&mut now.cell).controls(change).show(ui).opened.is_some(),
            6 => {
                let sequence = Sequence::new(&["a"], 9, |_| (0, 0)).select(&mut now.item).controls(change);
                now.opened |= sequence.show(ui).opened.is_some();
            }
            7 => now.opened |= Diff::new(9, |i| (Some(i), None)).select(&mut now.item).controls(change).show(ui).opened.is_some(),
            _ => now.opened |= Graph::new(1, |_| "").select(&mut now.item).controls(change).show(ui).opened.is_some(),
        });
        assert!(!shapes.is_empty());
    }
    fn click(&mut self, times: usize) {
        for _ in 0..times {
            self.frame(button(ON[self.view], true));
            self.frame(button(ON[self.view], false));
        }
    }
    fn focused(&self) -> bool {
        self.ctx.memory(|m| m.focused()).is_some()
    }
    /// What changes after some input, from where everything is now.
    fn after(&mut self, input: Vec<Vec<Event>>) -> bool {
        let before = self.now.clone();
        input.into_iter().for_each(|input| self.frame(input));
        before != self.now
    }
}

#[test]
fn dragging_can_be_switched_off() {
    // In a graph, it moves what the app does not see.
    for (view, name) in VIEWS.iter().enumerate().filter(|(view, _)| [0, 1, 2, 4].contains(view)) {
        for on in [true, false] {
            let change = |c: &mut Controls| c.drag = on;
            let (mut app, from) = (App::new(view, &change), ON[view]);
            let to = from + vec2(70.0, 0.0);
            let input = vec![button(from, true), vec![Event::PointerMoved(from + vec2(20.0, 0.0))], vec![Event::PointerMoved(to)]];
            assert_eq!(app.after(input), on, "{name}");
            assert!(!app.after(vec![button(to, false)]), "{name}");
        }
    }
}

#[test]
fn zooming_can_be_switched_off() {
    for (view, name) in VIEWS.iter().enumerate().take(3) {
        for on in [true, false] {
            let change = |c: &mut Controls| c.zoom = on;
            let mut app = App::new(view, &change);
            app.click(1);
            app.time += 1.0;
            assert_eq!(app.after(vec![vec![Event::Zoom(1.5)]]), on, "{name}");
            assert_eq!(app.after(vec![key(Key::Plus, Modifiers::NONE)]), on, "{name}");
            assert!(app.after(vec![key(Key::ArrowLeft, Modifiers::NONE)]), "{name}: the other keys still work");
        }
    }
}

#[test]
fn double_clicking_can_be_switched_off() {
    for (view, name) in VIEWS.iter().enumerate().filter(|(view, _)| *view != 4) {
        for on in [true, false] {
            let change = |c: &mut Controls| c.double_click = on;
            let mut app = App::new(view, &change);
            app.click(2);
            let shows_everything = matches!(view, 0 | 2);
            assert_eq!(if shows_everything { app.now.range.is_none() } else { app.now.opened }, on, "{name}");
        }
    }
}

#[test]
fn without_the_keyboard_a_view_is_passed_by_and_the_mouse_still_works() {
    for (view, name) in VIEWS.iter().enumerate() {
        for on in [true, false] {
            let change = |c: &mut Controls| c.keyboard = on;
            let mut app = App::new(view, &change);
            app.frame(key(Key::Tab, Modifiers::NONE));
            app.frame(vec![]);
            assert_eq!(app.focused(), on, "{name}: Tab");
            let mut app = App::new(view, &change);
            app.click(1);
            app.frame(vec![]);
            assert_eq!(app.focused(), on, "{name}: a click");
            assert!(on || !app.after(vec![key(Key::ArrowRight, Modifiers::NONE), key(Key::ArrowDown, Modifiers::NONE)]), "{name}");
            assert!(view == 0 || app.now != App::new(view, &change).now, "{name}: a click chooses");
        }
    }
}

#[test]
fn a_view_that_has_the_keyboard_lets_go_of_it_when_that_is_switched_off() {
    for (view, name) in VIEWS.iter().enumerate() {
        let on = std::cell::Cell::new(true);
        let change = |c: &mut Controls| c.keyboard = on.get();
        let mut app = App::new(view, &change);
        app.click(1);
        app.frame(vec![]);
        assert!(app.focused(), "{name}");
        on.set(false);
        assert!(!app.after(vec![key(Key::ArrowRight, Modifiers::NONE), vec![]]) && !app.focused(), "{name}");
    }
}

#[test]
fn other_keys_can_be_chosen_also_digits_that_need_shift() {
    let change = |c: &mut Controls| {
        (c.left, c.right) = (vec![], vec![Key::Num1, Key::L]);
        (c.up, c.down) = (vec![], vec![Key::Num1, Key::L]);
        c.everything = vec![Key::Num0];
    };
    for (view, name) in VIEWS.iter().enumerate().take(8) {
        let mut app = App::new(view, &change);
        app.click(1);
        for modifiers in [Modifiers::NONE, Modifiers::SHIFT] {
            assert!(app.after(vec![key(Key::Num1, modifiers)]), "{name}");
        }
        assert!(app.after(vec![key(Key::L, Modifiers::NONE)]), "{name}: any of them");
        assert!(!app.after(vec![key(Key::ArrowLeft, Modifiers::NONE)]), "{name}: an empty list is none");
        if view < 3 {
            app.frame(key(Key::Home, Modifiers::NONE));
            assert!(app.now.range.is_some(), "{name}");
            app.frame(key(Key::Num0, Modifiers::SHIFT));
            assert!(app.now.range.is_none(), "{name}");
        }
    }
}

#[test]
fn the_key_of_a_view_is_given_after_or_before_what_the_app_changes() {
    let red = |_: usize| Some(RED);
    let graph = |ui: &mut Ui| _ = Graph::new(2, |_| "").color(red).sizes(|s| s.node = 33.0).key(|i| i + 5).show(ui);
    let after = |ui: &mut Ui| _ = Graph::new(2, |_| "").key(|i| i + 5).color(red).sizes(|s| s.node = 33.0).show(ui);
    assert_eq!(look(Pos2::ZERO, graph), look(Pos2::ZERO, after));
    let stream = |ui: &mut Ui| _ = Stream::new(2, |_| "x").color(red).sizes(|s| s.side = 33.0).key(|i| i + 5).show(ui);
    let after = |ui: &mut Ui| _ = Stream::new(2, |_| "x").key(|i| i + 5).color(red).sizes(|s| s.side = 33.0).show(ui);
    assert_eq!(look(Pos2::ZERO, stream), look(Pos2::ZERO, after));
}
