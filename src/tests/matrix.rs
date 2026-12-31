use super::*;

type Cell = Option<(usize, usize)>;

/// What is written, and what the user did.
fn show(
    ctx: &Context,
    time: f64,
    chosen: &mut Cell,
    input: Vec<Event>,
    change: impl Fn(Matrix<'_>) -> Matrix<'_>,
) -> (Vec<String>, ViewResponse<(usize, usize)>) {
    let mut out = None;
    let shapes = frame(ctx, time, input, |ui| {
        let matrix =
            Matrix::new(5, 10, |row, column| row * 100 + column).rows(|row| format!("row {row}")).columns(|column| format!("c{column}"));
        out = Some(change(matrix).select(chosen).show(ui));
    });
    (texts(&shapes), out.unwrap())
}

#[test]
fn names_and_amounts_are_written_and_a_click_chooses_a_cell() {
    let ctx = with(Theme::default());
    let mut chosen = None;
    let (texts, _) = show(&ctx, 0.0, &mut chosen, vec![], |m| m);
    assert!(["row 4", "c9", "0", "307", "409"].iter().all(|t| texts.contains(&(*t).to_owned())), "{texts:?}");
    let at = pos2(150.0, 100.0);
    show(&ctx, 1.0, &mut chosen, button(at, true), |m| m);
    let (_, out) = show(&ctx, 1.05, &mut chosen, button(at, false), |m| m);
    assert!(out.selected && chosen.is_some(), "{chosen:?}");
    let (row, column) = chosen.unwrap();
    show(&ctx, 2.0, &mut chosen, vec![], |m| m);
    for (i, k) in [Key::ArrowRight, Key::ArrowDown, Key::ArrowLeft, Key::ArrowLeft].into_iter().enumerate() {
        show(&ctx, 3.0 + i as f64, &mut chosen, key(k, Modifiers::NONE), |m| m);
    }
    assert_eq!(chosen, Some((row + 1, column.saturating_sub(1))));
    let (_, out) = show(&ctx, 9.0, &mut chosen, key(Key::Enter, Modifiers::NONE), |m| m);
    assert_eq!(out.opened, chosen);
}

#[test]
fn a_cell_that_the_app_chose_is_scrolled_into_view() {
    let ctx = with(Theme::default());
    let mut chosen = None;
    let (texts, _) = show(&ctx, 0.0, &mut chosen, vec![], |m| m.height(110.0));
    assert!(!texts.contains(&"row 4".to_owned()));
    chosen = Some((4, 9));
    show(&ctx, 1.0, &mut chosen, vec![], |m| m.height(110.0));
    let (texts, out) = show(&ctx, 2.0, &mut chosen, vec![], |m| m.height(110.0));
    assert!(texts.contains(&"row 4".to_owned()) && !out.selected, "{texts:?}");
}

#[test]
fn an_amount_that_is_unknown_is_not_drawn_as_nothing() {
    let ctx = with(Theme::default());
    let shapes = frame(&ctx, 0.0, vec![], |ui| _ = Matrix::new(1, 3, |_, column| [0.0, f64::NAN, 5.0][column]).show(ui));
    let outlined = shapes.iter().filter(|s| matches!(&s.shape, Shape::Rect(r) if r.stroke.width > 0.0)).count();
    assert_eq!(outlined, 1);
    assert!(texts(&shapes).contains(&"0".to_owned()));
}

#[test]
fn only_the_cells_in_view_are_asked_for_when_the_ends_are_given() {
    let ctx = with(Theme::default());
    let asked = std::cell::Cell::new(0);
    let amount = |_, _| {
        asked.set(asked.get() + 1);
        1.0
    };
    frame(&ctx, 0.0, vec![], |ui| _ = Matrix::new(1_000_000, 1_000_000, amount).between(0.0, 2.0).height(300.0).show(ui));
    assert!((1..3000).contains(&asked.get()), "{}", asked.get());
}

#[test]
fn names_far_down_have_the_room_they_need() {
    let ctx = with(Theme::default());
    let mut chosen = Some((990, 0));
    let mut shapes = Vec::new();
    for i in 0..3 {
        shapes = frame(&ctx, f64::from(i), vec![], |ui| {
            let matrix = Matrix::new(1000, 3, |a, b| a + b).rows(|row| if row < 500 { "a" } else { "a much longer name" });
            _ = matrix.select(&mut chosen).height(200.0).show(ui);
        });
    }
    let cut: Vec<_> = shapes.iter().filter_map(|s| if let Shape::Text(t) = &s.shape { Some(&t.galley) } else { None }).collect();
    assert!(cut.iter().any(|g| g.text().starts_with("a much")) && cut.iter().all(|g| !g.elided));
}

#[test]
fn the_keyboard_is_seen_also_when_a_cell_is_chosen() {
    let ctx = with(Theme::default());
    let mut chosen = Some((1, 1));
    let mut ringed = |time: f64, input: Vec<Event>| {
        let shapes = frame(&ctx, time, input, |ui| _ = Matrix::new(3, 3, |a, b| a + b).select(&mut chosen).show(ui));
        any_rect(&shapes, |r| r.stroke == crate::shared::draw::ring(&Theme::default()))
    };
    ringed(0.0, vec![]);
    assert!(!ringed(1.0, vec![]));
    ringed(2.0, key(Key::Tab, Modifiers::NONE));
    assert!(ringed(3.0, vec![]));
}
