use super::*;

/// The last page of 64-bit memory.
const START: u64 = u64::MAX - 0xfff;

struct App {
    ctx: Context,
    time: f64,
    chosen: Option<Span>,
    changed: bool,
    regions: Vec<Region>,
    shapes: Vec<ClippedShape>,
    copied: Option<String>,
}

fn at(from: u64, to: u64) -> Option<Span> {
    Some(Span::from(START + from..=START + to))
}

impl App {
    fn new() -> Self {
        let regions = vec![
            Region::new(START..START + 0x20, "header"),
            Region::new(START + 4..START + 8, "length"),
            Region::new(START + 0x30..START + 0x32, "flags"),
        ];
        let mut app = Self { ctx: with(Theme::default()), time: 0.0, chosen: None, changed: false, regions, shapes: vec![], copied: None };
        app.frame(vec![]);
        app.frame(vec![]);
        app
    }
    fn frame(&mut self, input: Vec<Event>) {
        self.time += 1.0;
        self.at(self.time, input);
    }
    fn at(&mut self, time: f64, mut events: Vec<Event>) {
        let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(WIDTH, HEIGHT)));
        // As a window does, which tells of the keys that are held.
        let modifiers = events.iter().find_map(|e| match e {
            Event::Key { modifiers, .. } | Event::PointerButton { modifiers, .. } => Some(*modifiers),
            _ => None,
        });
        events.insert(0, Event::ModifiersChanged(modifiers.unwrap_or_default()));
        let input = RawInput { screen_rect, time: Some(time), events, ..Default::default() };
        let Self { chosen, changed, regions, .. } = self;
        let mut out = self.ctx.run_ui(input, |ui| {
            let view = HexView::new(0x1000, |i| (i != 5).then_some(i as u8)).start(START).regions(regions).per_row(16);
            *changed = view.select(chosen).height(200.0).show(ui).changed();
        });
        out.textures_delta.clear();
        self.shapes = out.shapes;
        self.copied = out.platform_output.commands.iter().find_map(|c| match c {
            viewr::egui::OutputCommand::CopyText(text) => Some(text.clone()),
            _ => None,
        });
    }
    /// Where a byte is on the screen, from where its row is drawn.
    fn place(&self, place: u64) -> Pos2 {
        let row = format!("{:016x}", START + place / 16 * 16);
        let mut found = None;
        for (i, s) in self.shapes.iter().enumerate() {
            if let Shape::Text(t) = &s.shape
                && t.galley.text() == row
                && let Shape::Text(bytes) = &self.shapes[i + 1].shape
            {
                let column = place as usize % 16;
                let glyph = bytes.galley.rows[0].glyphs[column * 3 + column / 8];
                found = Some(bytes.pos + glyph.pos.to_vec2() + vec2(4.0, -2.0));
            }
        }
        found.unwrap_or_else(|| panic!("{row} is not shown: {:?}", texts(&self.shapes)))
    }
    fn press(&mut self, place: u64, pressed: bool, modifiers: Modifiers) {
        let pos = self.place(place);
        self.frame(vec![Event::PointerMoved(pos), Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers }]);
    }
    fn click(&mut self, place: u64, modifiers: Modifiers) {
        let pos = self.place(place);
        self.press(place, true, modifiers);
        self.at(self.time + 0.05, vec![Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, modifiers }]);
    }
    fn key(&mut self, pressed: Key, modifiers: Modifiers) {
        self.frame(key(pressed, modifiers));
    }
}

#[test]
fn a_click_chooses_a_byte_and_shift_goes_on_from_it() {
    let mut app = App::new();
    app.click(0x23, Modifiers::NONE);
    assert_eq!((app.chosen, app.changed), (at(0x23, 0x23), true));
    app.click(0x41, Modifiers::SHIFT);
    assert_eq!(app.chosen, at(0x23, 0x41));
    app.click(0x11, Modifiers::SHIFT);
    assert_eq!(app.chosen, at(0x11, 0x23), "back past where it began");
}

#[test]
fn dragging_chooses_either_way() {
    let mut app = App::new();
    app.press(0x38, true, Modifiers::NONE);
    let to = app.place(0x15);
    app.frame(vec![Event::PointerMoved(to)]);
    app.frame(vec![]);
    assert_eq!(app.chosen, at(0x15, 0x38));
    app.frame(button(to, false));
    app.frame(vec![]);
    assert_eq!((app.chosen, app.changed), (at(0x15, 0x38), false));
}

#[test]
fn a_double_click_chooses_the_innermost_region() {
    let mut app = App::new();
    let pos = app.place(6);
    let time = app.time;
    for (after, pressed) in [(1.0, true), (1.05, false), (1.1, true), (1.15, false)] {
        app.at(time + after, button(pos, pressed));
    }
    assert_eq!(app.chosen, at(4, 7));
    assert!(texts(&app.shapes).contains(&"flags".to_owned()));
}

#[test]
fn the_keyboard_moves_extends_and_stops_at_the_last_address() {
    let mut app = App::new();
    app.click(0x10, Modifiers::NONE);
    app.frame(vec![]);
    app.key(Key::ArrowDown, Modifiers::NONE);
    app.key(Key::ArrowRight, Modifiers::NONE);
    assert_eq!(app.chosen, at(0x21, 0x21));
    app.key(Key::ArrowRight, Modifiers::SHIFT);
    app.key(Key::ArrowDown, Modifiers::SHIFT);
    assert_eq!(app.chosen, at(0x21, 0x32));
    app.key(Key::End, Modifiers::NONE);
    assert_eq!(app.chosen, at(0xfff, 0xfff));
    app.key(Key::ArrowDown, Modifiers::NONE);
    app.key(Key::ArrowRight, Modifiers::NONE);
    assert_eq!(app.chosen, at(0xfff, 0xfff));
    app.frame(vec![]);
    app.place(0xfff);
    app.key(Key::Home, Modifiers::NONE);
    app.key(Key::ArrowUp, Modifiers::NONE);
    assert_eq!(app.chosen, at(0, 0));
    app.key(Key::A, Modifiers::COMMAND);
    assert_eq!(app.chosen.unwrap().len(), 0x1000);
}

#[test]
fn bytes_that_cannot_be_read_are_shown_and_copied_as_such() {
    let mut app = App::new();
    app.click(3, Modifiers::NONE);
    app.chosen = at(3, 6);
    app.frame(vec![]);
    app.frame(vec![Event::Copy]);
    assert_eq!(app.copied.as_deref(), Some("03 04 ?? 06"));
}

#[test]
fn what_the_app_chooses_is_brought_into_view_once() {
    let mut app = App::new();
    app.chosen = at(0x800, 0x803);
    app.frame(vec![]);
    app.place(0x800);
    assert!(!app.changed);
}

#[test]
fn a_file_of_any_size_is_scrolled_to_its_last_byte() {
    let ctx = with(Theme::default());
    const LEN: u64 = 1 << 56;
    let mut chosen = Some(Span::from(LEN - 1..LEN));
    let asked = std::cell::Cell::new(0);
    let mut shown = Vec::new();
    for i in 0..2 {
        asked.set(0);
        shown = texts(&frame(&ctx, f64::from(i), vec![], |ui| {
            let byte = |_| {
                asked.set(asked.get() + 1);
                0_u8
            };
            HexView::new(LEN, byte).select(&mut chosen).height(200.0).show(ui);
        }));
    }
    assert!(shown.iter().any(|t| t.starts_with("ffffffffffff")), "{shown:?}");
    assert!(asked.get() < 1000, "only what is on the screen: {}", asked.get());
}
