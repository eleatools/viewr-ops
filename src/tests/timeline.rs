use super::*;
use viewr::Status;
use viewr_kit::Scale;

/// Numbers that look random and are the same in every run.
struct Dice(u64);

impl Dice {
    fn below(&mut self, most: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % most
    }
    fn status(&mut self) -> Option<Status> {
        [None, None, None, Some(Status::Ok), Some(Status::Info), Some(Status::Warn), Some(Status::Error)][self.below(7) as usize]
    }
}

fn severity(status: Option<Status>) -> usize {
    crate::shared::draw::severity(status)
}

const LEFT: f32 = 0.0;

fn scale(from: i128, to: i128) -> Scale {
    Scale { span: Span::new(from, to), left: LEFT, right: 200.0 }
}

#[test]
fn an_event_that_began_long_before_and_still_goes_on_is_drawn() {
    // One that lasts all along, among many short ones that end long before what is shown.
    let events = Events::new(100_000, |i| {
        let at = i as i128 * 10;
        if i == 3 { (Span::new(at, 2_000_000), Some(Status::Warn)) } else { (Span::new(at, at + 5), None) }
    });
    let found: Vec<_> = (0..events.rows()).flat_map(|row| events.found(row, scale(1_500_000, 1_500_100), 4.0)).collect();
    assert_eq!(found.iter().map(|f| (f.event, f.count)).collect::<Vec<_>>(), [(3, 1)]);
}

#[test]
fn what_is_found_is_what_going_through_all_of_them_finds() {
    let mut dice = Dice(7);
    for round in 0..300 {
        let count = dice.below(400) as usize;
        let list: Vec<_> = (0..count)
            .map(|_| {
                let from = i128::from(dice.below(1000));
                let most = [900, 30, 30, 30, 30, 30, 1, 1][dice.below(8) as usize];
                let len = i128::from(dice.below(most));
                (Span::new(from, from + len), dice.status())
            })
            .collect();
        // Half of them made at once, and half with the rest added one by one.
        let first = if round % 2 == 0 { count } else { count / 2 };
        let mut events = Events::new(first, |i| list[i]);
        list[first..].iter().for_each(|(span, status)| events.push(*span, *status));

        let from = i128::from(dice.below(1000));
        let scale = scale(from, from + 1 + i128::from(dice.below(600)));
        // The last mark holds all that belong to it, also those just beyond the edge.
        let cell = (scale.span.len() as f64 * f64::from(4.0_f32 / 200.0)).ceil() as i128;
        let end = (scale.span.end().div_euclid(cell) + 1) * cell;
        let in_view = |s: Span| s.start() < end && (s.end() > scale.span.start() || s.start() >= scale.span.start());
        let mut counted = 0;
        for row in 0..events.rows() {
            let found = events.found(row, scale, 4.0);
            assert!(found.windows(2).all(|f| f[0].span.start() <= f[1].span.start()), "from left to right");
            for f in &found {
                assert_eq!(severity(list[f.event].1), f.severity);
                assert!(f.span.covers(list[f.event].0) || f.span.end() >= list[f.event].0.end());
            }
            counted += found.iter().map(|f| f.count).sum::<usize>();
            // The worst of a row that can be seen is drawn as such.
            let seen = |i: &usize| events.row_of(*i) == row && in_view(list[*i].0);
            let worst = (0..count).filter(seen).map(|i| severity(list[i].1)).max();
            assert_eq!(found.iter().map(|f| f.severity).max(), worst, "round {round}, row {row}");
        }
        let seen = list.iter().filter(|(s, _)| in_view(*s)).count();
        assert_eq!(counted, seen, "round {round}: every one is counted");
        let whole = list.iter().map(|(s, _)| *s).reduce(|a, b| Span::new(a.start().min(b.start()), a.end().max(b.end())));
        assert_eq!(events.whole(), whole);
    }
}

#[test]
fn events_on_a_row_do_not_overlap_until_the_rows_run_out() {
    let events = Events::new(5, |i| (Span::new(i as i128, 10 + i as i128), None));
    assert_eq!((0..5).map(|i| events.row_of(i)).collect::<Vec<_>>(), [0, 1, 2, 3, 4]);
    let many = Events::new(50, |i| (Span::new(i as i128, 100), None));
    assert_eq!(many.rows(), 6);
    assert_eq!(many.found(5, scale(0, 10_000), 4.0)[0].count, 45, "the last row takes the rest, and says so");
    let apart = Events::new(5, |i| (Span::new(10 * i as i128, 10 + 10 * i as i128), None));
    assert_eq!(apart.rows(), 1);
}

#[test]
fn the_most_serious_of_many_on_a_pixel_is_what_is_shown() {
    let events = Events::new(1_000_000, |i| (Span::moment(i as i128), (i == 654_321).then_some(Status::Error)));
    let found = events.found(0, scale(0, 1_000_000), 4.0);
    assert!(found.len() <= 52, "{}", found.len());
    assert_eq!(found.iter().map(|f| f.count).sum::<usize>(), 1_000_000);
    let serious: Vec<_> = found.iter().filter(|f| f.severity > 0).map(|f| f.event).collect();
    assert_eq!(serious, [654_321], "it is the one that a click chooses");
}

#[test]
fn the_same_events_share_a_mark_while_the_view_moves() {
    let mut dice = Dice(3);
    let places: Vec<_> = (0..500).map(|_| i128::from(dice.below(10_000))).collect();
    let events = Events::new(500, |i| (Span::moment(places[i]), None));
    let starts = |by: i128| {
        let found = events.found(0, scale(2_000 + by, 6_000 + by), 4.0);
        // Those at the ends come and go.
        found.into_iter().map(|f| (f.event, f.count)).filter(|(e, _)| (2_300..5_700).contains(&places[*e])).collect::<Vec<_>>()
    };
    assert_eq!(starts(0), starts(37));
}

/// An app with a timeline of a hundred moments, ten apart, each a point wide.
struct App {
    ctx: Context,
    time: f64,
    events: Events,
    range: Option<Span>,
    chosen: Option<usize>,
    last: Option<TimelineResponse<usize>>,
}

impl App {
    fn new(count: usize) -> Self {
        let events = Events::new(count, |i| (Span::moment(i as i128 * 100 + 50), (i == 7).then_some(Status::Error)));
        let mut app = Self { ctx: with(Theme::default()), time: 0.0, events, range: None, chosen: None, last: None };
        app.frame(vec![]);
        app.frame(vec![]);
        app
    }
    fn frame(&mut self, events: Vec<Event>) -> Vec<ClippedShape> {
        self.time += 1.0;
        self.at(self.time, events)
    }
    fn at(&mut self, time: f64, input: Vec<Event>) -> Vec<ClippedShape> {
        let Self { events, range, chosen, last, .. } = self;
        frame(&self.ctx, time, input, |ui| {
            let lanes = [Lane::new("", events).label(|i| format!("event {i}"))];
            *last = Some(Timeline::new(&lanes).whole(0..1000).range(range).select(chosen).show(ui));
        })
    }
    fn click(&mut self, x: f32, times: usize) {
        let at = pos2(x, 15.0);
        self.frame(vec![Event::PointerMoved(at)]);
        self.time += 1.0;
        for i in 0..times {
            let time = self.time + 0.1 * i as f64;
            self.at(time, button(at, true));
            self.at(time + 0.05, button(at, false));
        }
    }
    fn key(&mut self, pressed: Key) {
        self.frame(key(pressed, Modifiers::NONE));
    }
    fn last(&self) -> TimelineResponse<usize> {
        self.last.unwrap()
    }
}

#[test]
fn a_click_chooses_an_event_and_one_beside_them_none() {
    let mut app = App::new(10);
    app.click(350.0, 1);
    assert_eq!((app.chosen, app.last().selected, app.last().moved), (Some(3), true, false));
    app.frame(vec![]);
    assert!(!app.last().selected, "told once");
    app.click(400.0, 1);
    assert_eq!((app.chosen, app.last().selected), (None, true));
}

#[test]
fn a_double_click_opens_an_event_and_shows_everything_beside_them() {
    let mut app = App::new(10);
    app.click(350.0, 2);
    assert_eq!(app.last().opened, Some(3));
    app.range = Some(Span::new(200, 700));
    app.click(500.0, 2);
    assert!(app.range.is_some(), "on the one at 450");
    app.click(600.0, 2);
    assert_eq!((app.range, app.last().moved), (None, true));
}

#[test]
fn the_keyboard_goes_from_event_to_event_and_brings_them_into_view() {
    let mut app = App::new(10);
    app.range = Some(Span::new(200, 400));
    app.click(500.0, 1);
    app.frame(vec![]);
    app.key(Key::ArrowDown);
    assert_eq!(app.chosen, Some(2), "the first in view, when none was chosen");
    app.key(Key::ArrowDown);
    app.key(Key::ArrowDown);
    assert!(app.last().selected && app.last().moved && app.chosen == Some(4));
    assert!(app.range.unwrap().contains(450), "{:?}", app.range);
    app.key(Key::ArrowUp);
    app.key(Key::Enter);
    assert_eq!((app.last().opened, app.chosen), (Some(3), Some(3)));
    app.key(Key::Home);
    assert_eq!(app.range, None);
}

#[test]
fn dragging_moves_and_tells_an_app_that_follows_live_data() {
    let mut app = App::new(10);
    app.range = Some(Span::new(200, 700));
    for (at, pressed) in [(600.0, true), (400.0, true)] {
        app.frame(if at == 600.0 { button(pos2(at, 15.0), pressed) } else { vec![Event::PointerMoved(pos2(at, 15.0))] });
    }
    assert!(app.last().moved && app.range == Some(Span::new(300, 800)), "{:?}", app.range);
    app.frame(button(pos2(400.0, 15.0), false));
    app.frame(vec![]);
    // The app moves it along: that is not the user.
    app.range = Some(Span::new(400, 900));
    app.frame(vec![]);
    assert!(!app.last().moved && app.range == Some(Span::new(400, 900)));
}

#[test]
fn a_mark_says_how_many_it_stands_for_and_a_double_click_zooms_in_on_them() {
    let ctx = with(Theme::default());
    let events = Events::new(40, |i| (Span::moment(500 + i as i128 % 4), (i == 20).then_some(Status::Error)));
    let (mut range, mut time) = (None, 0.0);
    let mut draw = |range: &mut Option<Span>, input: Vec<Event>| {
        time += 0.05;
        texts(&frame(&ctx, time, input, |ui| {
            let lanes = [Lane::new("", &events)];
            _ = Timeline::new(&lanes).whole(0..100_000).range(range).show(ui);
        }))
    };
    draw(&mut range, vec![]);
    assert!(draw(&mut range, vec![]).contains(&"× 40".to_owned()));
    let at = pos2(6.0, 15.0);
    for pressed in [true, false, true, false] {
        draw(&mut range, button(at, pressed));
    }
    assert!(range.is_some_and(|r| r.len() < 100 && r.contains(500) && r.contains(503)), "{range:?}");
}

#[test]
fn an_event_that_is_gone_is_not_chosen_and_one_that_comes_is_found() {
    let ctx = with(Theme::default());
    let (mut chosen, mut time) = (Some(105), 0.0);
    let mut say = |count: usize, chosen: &mut Option<i32>| {
        let events = Events::new(count, |i| (Span::moment(i as i128 * 10), None));
        let mut opened = None;
        for (i, input) in [vec![Event::PointerMoved(pos2(500.0, 300.0))], vec![]].into_iter().enumerate() {
            time += i as f64;
            frame(&ctx, time, input, |ui| {
                let lanes = [Lane::new("", &events).key(|i| 100 + i as i32)];
                opened = Timeline::new(&lanes).select(chosen).show(ui).opened;
            });
        }
        opened
    };
    say(3, &mut chosen);
    assert_eq!(chosen, Some(105), "it stays the choice of the app");
    say(10, &mut chosen);
    assert_eq!(chosen, Some(105));
}

#[test]
fn a_chosen_event_is_found_when_as_many_others_are_replaced() {
    let ctx = with(Theme::default());
    let mut chosen = Some(105);
    let mut time = 0.0;
    // Ten events at the same moments each time, known by other numbers.
    let events = Events::new(10, |i| (Span::moment(i as i128 * 10), None));
    let mut marked = |first: i32| {
        let mut shapes = Vec::new();
        for _ in 0..2 {
            time += 1.0;
            shapes = frame(&ctx, time, vec![], |ui| {
                let lanes = [Lane::new("", &events).key(|i| first + i as i32)];
                _ = Timeline::new(&lanes).select(&mut chosen).show(ui);
            });
        }
        any_rect(&shapes, |r| r.stroke.width > 0.0 && r.stroke.color == Theme::default().palette.text)
    };
    assert!(!marked(0));
    assert!(marked(100));
    assert!(!marked(200));
}

#[test]
fn an_event_that_the_app_chose_is_brought_into_the_range_once() {
    let mut app = App::new(10);
    app.range = Some(Span::new(0, 300));
    app.frame(vec![]);
    app.chosen = Some(8);
    app.frame(vec![]);
    assert!(app.range.unwrap().contains(850) && app.range.unwrap().len() == 300, "{:?}", app.range);
    assert!(app.last().moved && !app.last().selected);
    app.range = Some(Span::new(0, 300));
    app.frame(vec![]);
    assert!(!app.last().moved && app.range == Some(Span::new(0, 300)), "the user can go on");
    // One that can be seen moves nothing.
    app.chosen = Some(1);
    app.frame(vec![]);
    assert_eq!(app.range, Some(Span::new(0, 300)));
}

#[test]
fn a_chosen_event_does_not_pull_the_user_back_when_others_come() {
    let ctx = with(Theme::default());
    let (mut chosen, mut time) = (Some(2000), 0.0);
    let mut shown = |new: usize, input: Vec<Event>| {
        time += 1.0;
        let events = Events::new(5 + new, |i| (Span::moment(i as i128), None));
        let shapes = frame(&ctx, time, input, |ui| {
            // Those that are new come before the others, and have numbers of their own.
            let lane =
                |lane: usize| Lane::new(format!("lane {lane}"), &events).key(move |i| lane * 100 + if i < new { 50 + i } else { i - new });
            let lanes: Vec<_> = (0..30).map(lane).collect();
            _ = Timeline::new(&lanes).select(&mut chosen).height(150.0).show(ui);
        });
        texts(&shapes).into_iter().filter(|t| t.starts_with("lane")).collect::<Vec<_>>()
    };
    shown(0, vec![Event::PointerMoved(pos2(500.0, 60.0))]);
    assert!(shown(0, vec![]).contains(&"lane 20".to_owned()));
    shown(0, wheel(2000.0));
    (0..20).for_each(|_| _ = shown(0, vec![]));
    let away = shown(0, vec![]);
    assert!(away.contains(&"lane 0".to_owned()));
    shown(1, vec![]);
    assert_eq!(shown(1, vec![]), away);
}

#[test]
fn events_that_come_late_end_up_where_they_would_have_been() {
    let mut dice = Dice(11);
    for round in 0..200 {
        let count = 1 + dice.below(700) as usize;
        let list: Vec<_> = (0..count)
            .map(|i| {
                let from = i as i128 * 3 - i128::from(dice.below(if i % 5 == 0 { 200 } else { 1 }));
                (Span::new(from, from + i128::from(dice.below(12))), dice.status())
            })
            .collect();
        let mut pushed = Events::default();
        list.iter().for_each(|(span, status)| pushed.push(*span, *status));
        let whole = Events::new(count, |i| list[i]);
        assert_eq!((pushed.rows(), pushed.whole()), (whole.rows(), whole.whole()));
        assert!((0..count).all(|i| pushed.row_of(i) == whole.row_of(i)), "round {round}");
        for (from, to) in [(0, 2000), (100, 160), (900, 1300)] {
            for row in 0..whole.rows() {
                assert_eq!(pushed.found(row, scale(from, to), 4.0), whole.found(row, scale(from, to), 4.0), "round {round}");
            }
        }
    }
}

#[test]
fn nested_events_are_on_the_row_of_their_depth_however_they_come() {
    let mut dice = Dice(5);
    for round in 0..200 {
        let count = dice.below(500) as usize;
        let list: Vec<_> = (0..count)
            .map(|_| {
                let from = i128::from(dice.below(1000));
                (Span::new(from, from + i128::from(dice.below(60))), dice.status(), dice.below(80) as usize)
            })
            .collect();
        let whole = Events::nested(count, |i| list[i]);
        assert!((0..count).all(|i| whole.row_of(i) == list[i].2.min(63)));
        assert_eq!(whole.rows(), list.iter().map(|e| e.2.min(63) + 1).max().unwrap_or(1), "empty rows between them count");
        let mut pushed = Events::default();
        list.iter().for_each(|(span, status, depth)| pushed.push_nested(*span, *status, *depth));
        assert_eq!((pushed.rows(), pushed.whole()), (whole.rows(), whole.whole()));
        for row in 0..whole.rows() {
            let found = whole.found(row, scale(200, 500), 4.0);
            assert_eq!(pushed.found(row, scale(200, 500), 4.0), found, "round {round}");
            let all = whole.found(row, scale(0, 1100), 4.0);
            let own = || list.iter().filter(|e| e.2.min(63) == row);
            assert_eq!(all.iter().map(|f| f.count).sum::<usize>(), own().count(), "round {round}");
            assert_eq!(all.iter().map(|f| f.severity).max(), own().map(|e| severity(e.1)).max(), "an error is seen, however deep");
        }
        // The keys go through all of them, each once.
        let mut at = whole.from(i128::MIN);
        let mut gone = 0;
        while let Some(event) = at {
            (at, gone) = (whole.beside(event, true), gone + 1);
            assert!(at.is_none_or(|next| whole.beside(next, false) == Some(event)));
        }
        assert_eq!(gone, count);
    }
}

#[test]
fn what_is_inside_comes_after_what_it_is_in_also_when_it_is_added_first() {
    let mut events = Events::nested(0, |_| unreachable!());
    events.push_nested(Span::new(0, 10), None, 1);
    events.push_nested(Span::new(0, 100), None, 0);
    assert_eq!((events.from(0), events.beside(1, true), events.beside(0, false)), (Some(1), Some(0), Some(1)));
    // Without a depth it is beside the others, and what was not nested stays where it was.
    events.push(Span::new(20, 30), None);
    assert_eq!(events.row_of(2), 0);
    let mut mixed = Events::new(2, |_| (Span::new(0, 10), None));
    mixed.push_nested(Span::new(5, 6), None, 4);
    assert_eq!([0, 1, 2].map(|i| mixed.row_of(i)), [0, 1, 4]);
}

#[test]
fn a_chosen_event_deep_in_a_tall_lane_is_brought_into_view() {
    let ctx = with(Theme::default());
    let events = Events::nested(40, |i| (Span::new(i as i128, 100), None, i));
    let (mut chosen, mut time) = (Some(0), 0.0);
    let mut shown = |choose: Option<usize>, input: Vec<Event>| {
        time += 1.0;
        chosen = choose.or(chosen);
        let shapes = frame(&ctx, time, input, |ui| {
            let lanes = [Lane::new("lane", &events).label(|i| format!("event {i}"))];
            _ = Timeline::new(&lanes).select(&mut chosen).height(150.0).show(ui);
        });
        (texts(&shapes).into_iter().filter(|t| t.starts_with("event")).collect::<Vec<_>>(), chosen)
    };
    let has = |texts: &[String], i: usize| texts.contains(&format!("event {i}"));
    assert!(has(&shown(None, vec![]).0, 0));
    for i in [30, 39, 2] {
        shown(Some(i), vec![]);
        assert!(has(&shown(None, vec![]).0, i), "event {i}");
    }
    // The keys go into what is inside.
    shown(None, key(Key::Tab, Modifiers::NONE));
    shown(None, vec![]);
    for _ in 0..10 {
        shown(None, key(Key::ArrowDown, Modifiers::NONE));
    }
    let (texts, chosen) = shown(None, vec![]);
    assert!(chosen == Some(12) && has(&texts, 12), "{chosen:?} {texts:?}");
}

/// How long a frame takes with a million nested events, 64 deep.
#[test]
#[ignore = "it measures rather than checks"]
fn a_million_nested_events() {
    let ctx = with(Theme::default());
    let start = std::time::Instant::now();
    let events = Events::nested(1_000_000, |i| {
        let (at, depth) = ((i / 64) as i128 * 1000, i % 64);
        (Span::new(at + depth as i128, at + 900 - depth as i128), (i % 999 == 0).then_some(Status::Error), depth)
    });
    println!("a million nested events: {:?} to prepare once", start.elapsed());
    for shown in [None, Some(Span::new(5_000_000, 5_003_000))] {
        let mut range = shown;
        let start = std::time::Instant::now();
        for i in 0..50 {
            frame(&ctx, f64::from(i), vec![], |ui| {
                let lanes = [Lane::new("Everything", &events).label(|i| i.to_string())];
                _ = Timeline::new(&lanes).range(&mut range).height(1500.0).show(ui);
            });
        }
        println!("{shown:?}: {:?} a frame", start.elapsed() / 50);
    }
}

/// How long a frame takes with a million events in one lane, of which one lasts all along.
#[test]
#[ignore = "it measures rather than checks"]
fn a_million_events() {
    let ctx = with(Theme::default());
    let mut dice = Dice(1);
    let dice: Vec<_> = (0..1_000_000).map(|_| (i128::from(dice.below(3000)), dice.status())).collect();
    let start = std::time::Instant::now();
    let events = Events::new(1_000_000, |i| {
        let at = i as i128 * 1000;
        (Span::new(at, if i == 0 { 1_000_000_000 } else { at + dice[i].0 }), dice[i].1)
    });
    println!("a million events: {:?} to prepare once", start.elapsed());
    let mut late = events.clone();
    let start = std::time::Instant::now();
    late.push(Span::moment(999_990_000), None);
    println!("one that comes a little late: {:?}", start.elapsed());
    for shown in [None, Some(Span::new(500_000_000, 501_000_000)), Some(Span::new(999_990_000, 1_000_000_000))] {
        let (mut range, mut chosen) = (shown, Some(999_999));
        let start = std::time::Instant::now();
        for i in 0..50 {
            frame(&ctx, f64::from(i), vec![], |ui| {
                let lanes = [Lane::new("Everything", &events).label(|i| i.to_string())];
                _ = Timeline::new(&lanes).range(&mut range).select(&mut chosen).show(ui);
            });
        }
        println!("{shown:?}: {:?} a frame", start.elapsed() / 50);
    }
}
