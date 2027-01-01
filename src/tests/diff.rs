use super::*;
use viewr::Status;

const OLD: [&str; 4] = ["listen 443", "root /srv/www", "deny all", "index"];
const NEW: [&str; 4] = ["listen 443", "root /srv/tmp", "autoindex on", "index"];
type Lines = (Option<usize>, Option<usize>);
const ROWS: [Lines; 5] = [(Some(0), Some(0)), (Some(1), Some(1)), (None, Some(2)), (Some(2), None), (Some(3), Some(3))];

/// An app with a small difference.
struct App {
    ctx: Context,
    time: f64,
    width: f32,
    chosen: Option<usize>,
    last: Option<ViewResponse<usize>>,
    copied: String,
}

impl App {
    fn new() -> Self {
        let mut app = Self { ctx: with(Theme::default()), time: 0.0, width: WIDTH, chosen: None, last: None, copied: String::new() };
        app.frame(vec![]);
        app
    }
    fn frame(&mut self, events: Vec<Event>) -> Vec<ClippedShape> {
        self.time += 1.0;
        let Self { ctx, width, chosen, last, .. } = self;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(WIDTH, HEIGHT))),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            ui.set_max_width(*width);
            let diff = Diff::new(ROWS.len(), |i| ROWS[i]).texts(|i| OLD[i], |i| NEW[i]).names("before", "after");
            *last = Some(diff.select(chosen).height(300.0).show(ui));
        });
        out.textures_delta.clear();
        for command in out.platform_output.commands {
            if let viewr::egui::OutputCommand::CopyText(text) = command {
                self.copied = text;
            }
        }
        out.shapes
    }
    fn press(&mut self, pressed: Key) {
        self.frame(key(pressed, Modifiers::NONE));
    }
}

/// Each text with the middle of its left edge, from the top and then from the left.
fn places(shapes: &[ClippedShape]) -> Vec<(String, Pos2)> {
    let text = |s: &ClippedShape| match &s.shape {
        Shape::Text(t) => Some((t.galley.text().to_owned(), t.pos + vec2(0.0, t.galley.size().y / 2.0))),
        _ => None,
    };
    let mut all: Vec<_> = shapes.iter().filter_map(text).collect();
    all.sort_by(|a, b| (a.1.y.round(), a.1.x).partial_cmp(&(b.1.y.round(), b.1.x)).unwrap());
    all
}

/// The texts of each row, with a bar between the two versions.
fn rows(shapes: &[ClippedShape]) -> Vec<String> {
    let mut out: Vec<(f32, String)> = Vec::new();
    for (text, at) in places(shapes) {
        let half = if at.x < WIDTH / 2.0 { "" } else { "|" };
        match out.last_mut().filter(|(y, _)| (*y - at.y).abs() < 4.0) {
            Some((_, row)) if row.contains('|') || half.is_empty() => *row += &format!(" {text}"),
            Some((_, row)) => *row += &format!(" | {text}"),
            None => out.push((at.y, if half.is_empty() { text } else { format!("| {text}") })),
        }
    }
    out.into_iter().map(|(_, row)| row).collect()
}

fn draw(count: usize, lines: impl Fn(usize) -> Lines) -> Vec<String> {
    let ctx = with(Theme::default());
    let text = |line: usize| format!("line {line}");
    rows(&frame(&ctx, 0.0, vec![], |ui| _ = Diff::new(count, &lines).texts(text, text).height(300.0).show(ui)))
}

#[test]
fn each_row_says_what_became_of_its_line() {
    let expected = [
        "before | after",
        "1 listen 443 | 1 listen 443",
        "2 − root /srv/www | 2 + root /srv/tmp",
        "| 3 + autoindex on",
        "3 − deny all",
        "4 index | 4 index",
    ];
    let mut app = App::new();
    let shapes = app.frame(vec![]);
    assert_eq!(rows(&shapes), expected);
    // Behind a line that was removed or added is its colour, on its own side.
    let t = Theme::default();
    let tinted = |color: viewr::egui::Color32| {
        let strong = |s: &ClippedShape| match &s.shape {
            Shape::Rect(r) if r.fill == color.gamma_multiply(0.14) => Some(r.rect.left() < WIDTH / 4.0),
            _ => None,
        };
        shapes.iter().filter_map(strong).collect::<Vec<_>>()
    };
    assert_eq!((tinted(Status::Error.color(&t)), tinted(Status::Ok.color(&t))), (vec![true; 2], vec![false; 2]));
}

#[test]
fn lines_that_are_left_out_are_counted_when_the_rows_around_them_tell() {
    let gap = |before: Option<Lines>, after: Option<Lines>| {
        let rows: Vec<Lines> = before.into_iter().chain([(None, None)]).chain(after).collect();
        draw(rows.len(), |i| rows[i]).into_iter().find(|row| row.contains('…')).unwrap().trim_start_matches("| ").to_owned()
    };
    let both = |line| Some((Some(line), Some(line)));
    assert_eq!(gap(both(4), both(1239)), "… 1 234 …");
    assert_eq!(gap(None, both(7)), "… 7 …", "from the first line on");
    assert_eq!(gap(Some((None, Some(2))), both(5)), "… 2 …", "by the new version");
    for (before, after) in [(both(4), None), (None, None), (Some((None, Some(2))), Some((Some(9), None)))] {
        assert_eq!(gap(before, after), "…", "{before:?} {after:?}");
    }
    // What makes no sense is no number either.
    for (before, after) in [(both(9), both(3)), (both(3), both(4)), (both(usize::MAX), both(usize::MAX)), (None, both(0))] {
        assert_eq!(gap(before, after), "…", "{before:?} {after:?}");
    }
}

#[test]
fn the_keys_choose_open_and_copy_a_row() {
    let mut app = App::new();
    app.press(Key::Tab);
    app.frame(vec![]);
    app.press(Key::ArrowDown);
    let mut copied = Vec::new();
    for _ in 0..5 {
        app.copied.clear();
        app.frame(vec![Event::Copy]);
        copied.push(app.copied.clone());
        app.press(Key::ArrowDown);
    }
    let first = copied.iter().position(|text| text == OLD[0] || text.contains('\n')).unwrap();
    assert!(first <= 1, "{copied:?}");
    assert!(copied.contains(&"root /srv/www\nroot /srv/tmp".to_owned()), "both of one that changed: {copied:?}");
    assert!(copied.contains(&"autoindex on".to_owned()) && copied.contains(&"deny all".to_owned()) && copied.contains(&"index".to_owned()));
    app.press(Key::Home);
    app.press(Key::Enter);
    assert_eq!((app.chosen, app.last.unwrap().opened), (Some(0), Some(0)));
    app.press(Key::End);
    assert_eq!(app.chosen, Some(4));
}

#[test]
fn one_click_opens_lines_that_are_left_out() {
    for selects in [true, false] {
        let ctx = with(Theme::default());
        let mut rows: Vec<Lines> = vec![(None, None), (Some(3), Some(3)), (Some(4), None)];
        let (mut chosen, mut time) = (None, 0.0);
        let mut click = |rows: &mut Vec<Lines>, y: f32, wait: f64| {
            let (mut opened, at) = (vec![], pos2(100.0, y));
            time += wait;
            for events in [vec![Event::PointerMoved(at)], button(at, true), button(at, false)] {
                time += 0.02;
                let shown = rows.clone();
                frame(&ctx, time, events, |ui| {
                    let diff = Diff::new(shown.len(), |i| shown[i]).texts(|i| i.to_string(), |i| i.to_string()).height(300.0);
                    let diff = if selects { diff.select(&mut chosen) } else { diff };
                    opened.extend(diff.show(ui).opened);
                });
                // As an app does it.
                if let Some(row) = opened.last().filter(|row| rows[**row] == (None, None)) {
                    rows.splice(*row..=*row, (0..3).map(|line| (Some(line), Some(line))));
                }
            }
            opened
        };
        frame(&ctx, 0.0, vec![], |_| ());
        click(&mut rows, 290.0, 0.0);
        assert_eq!(click(&mut rows, 5.0, 2.0), [0], "one click");
        assert_eq!(rows.len(), 5);
        assert_eq!(click(&mut rows, 5.0, 0.0), [0; 0], "the second click is not for the line that came there");
        assert_eq!(click(&mut rows, 5.0, 2.0), [0; 0], "one click on a line");
        assert_eq!(click(&mut rows, 5.0, 0.0), [0], "two clicks on a line");
    }
}

#[test]
fn only_the_rows_on_the_screen_are_read() {
    let ctx = with(Theme::default());
    let (read, marked) = (std::cell::Cell::new(0), std::cell::Cell::new(0));
    let mut chosen = Some(500_000);
    for time in 0..2 {
        read.set(0);
        marked.set(0);
        let shapes = frame(&ctx, f64::from(time), vec![], |ui| {
            let text = |line: usize| {
                read.set(read.get() + 1);
                format!("line {line}")
            };
            let parts = |_| {
                marked.set(marked.get() + 1);
                (vec![0..2, 2..4], vec![])
            };
            let diff = Diff::new(1_000_000, |i| (Some(i), Some(i))).texts(text, text).highlight(parts);
            _ = diff.select(&mut chosen).height(300.0).show(ui);
        });
        assert!(texts(&shapes).contains(&"line 500000".to_owned()));
        assert!(read.get() < 60 && marked.get() < 30, "{} {}", read.get(), marked.get());
    }
}

#[test]
fn what_is_cut_off_is_in_the_tooltip_of_its_own_side() {
    let (old, new) = (format!("old {}", "word ".repeat(80)), format!("new {}", "word ".repeat(80)));
    let said = |x: f32| {
        let ctx = with(Theme::default());
        let mut out = vec![];
        for (time, input) in [(0.0, vec![]), (0.1, vec![Event::PointerMoved(pos2(x, 10.0))]), (1.5, vec![]), (3.0, vec![]), (4.0, vec![])] {
            out = texts(&frame(&ctx, time, input, |ui| _ = Diff::new(1, |_| (Some(0), Some(0))).texts(|_| &old, |_| &new).show(ui)));
        }
        out.last().unwrap()[..3].to_owned()
    };
    assert_eq!((said(300.0), said(800.0)), ("old".to_owned(), "new".to_owned()));
}

#[test]
fn each_side_stays_on_its_side_in_any_width() {
    let ctx = with(Theme::default());
    let mut narrow = 0;
    for (time, width) in [1000.0, 400.0, 130.0, 10.0].into_iter().enumerate() {
        let shapes = frame(&ctx, time as f64, vec![], |ui| {
            ui.set_max_width(width);
            // The largest numbers there are, which take more than half of a narrow view.
            let lines = |i| if i == 0 { (Some(usize::MAX), None) } else { (None, Some(usize::MAX)) };
            _ = Diff::new(2, lines).texts(|_| "the old text", |_| "the new text").height(300.0).show(ui);
        });
        let split = shapes.iter().find_map(|s| match &s.shape {
            Shape::LineSegment { points: [a, b], .. } if a.x == b.x => Some(a.x),
            _ => None,
        });
        let split = split.unwrap();
        for s in &shapes {
            if let Shape::Text(t) = &s.shape {
                let whole = Rect::from_min_size(t.pos, t.galley.size());
                let seen = s.clip_rect.intersect(whole);
                // The row of the old version is the first.
                let old = whole.center().y < 15.0;
                assert!(
                    !seen.is_positive() || if old { seen.right() <= split + 0.5 } else { seen.left() >= split - 0.5 },
                    "{width}: {seen:?}"
                );
                narrow += usize::from(old && whole.right() > split);
            }
        }
    }
    assert!(narrow > 0, "some would have been too wide");
}

/// How long a frame takes with a million rows. Run it with `cargo test --release -- --ignored --nocapture`.
#[test]
#[ignore = "it measures rather than checks"]
fn a_million_rows_of_a_diff() {
    let ctx = with(Theme::default());
    let mut chosen = Some(999_999);
    let start = std::time::Instant::now();
    for i in 0..50 {
        frame(&ctx, f64::from(i), vec![], |ui| {
            let diff = Diff::new(1_000_000, |i| (Some(i), (i % 3 > 0).then_some(i))).texts(|i| format!("old {i}"), |i| format!("new {i}"));
            _ = diff.select(&mut chosen).show(ui);
        });
    }
    println!("a million rows: {:?} a frame", start.elapsed() / 50);
}
