//! The first page: what viewr-ops is, and how to start with it.

use crate::{
    app::code_card,
    demos::{Demo, Look},
};
use viewr::{
    Badge, Button, Card, Fonts, Grid, Palette, Status, Style,
    egui::{FontId, Rect, RichText, Sense, Ui, Vec2, pos2},
    theme,
};

const MANIFEST: &str = include_str!("../../Cargo.toml");
const HELLO: &str = include_str!("../../examples/hello.rs");

/// The narrowest a card of this page gets.
const CARD: f32 = 340.0;
/// The size of the name and of the line under it, as a part of ordinary text.
const TITLE: f32 = 4.5;
const LEAD: f32 = 1.35;
/// The widest that line gets.
const LEAD_WIDTH: f32 = 680.0;
/// The weight of the name.
const BOLD: f32 = 700.0;

/// The name of viewr-ops, in this size and the same font whatever the theme has.
pub fn name(size: f32) -> RichText {
    RichText::new("viewr-ops").font(FontId::new(size, Fonts::plex().text)).variation(b"wght", BOLD).strong()
}

/// The icon in the colours of the theme, as high as this: the bars of an activity bar. The browser shows the same from `web/icon.svg`, on
/// whose square of 32 the lengths here are.
pub fn icon(ui: &mut Ui, size: f32) {
    let (palette, unit) = (&theme(ui).palette, size / 32.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 8.0 * unit, palette.accent);
    for (left, width, top) in [(6.0, 4.0, 18.0), (12.0, 4.0, 12.0), (18.0, 4.0, 7.0), (24.0, 3.0, 15.0)] {
        let bar = Rect::from_min_max(pos2(left, top), pos2(left + width, 25.0));
        let bar = Rect::from_min_size(rect.min + bar.min.to_vec2() * unit, bar.size() * unit);
        painter.rect_filled(bar, 0.0, palette.on_accent);
    }
}

/// The version of the library that is shown.
pub fn version() -> &'static str {
    in_manifest("version = \"")
}

/// The version without its last number, as it is written in Cargo.toml.
pub fn short(version: &str) -> &str {
    version.rsplit_once('.').map_or(version, |(short, _)| short)
}

fn in_manifest(start: &str) -> &'static str {
    MANIFEST.lines().find_map(|line| line.strip_prefix(start)?.split('"').next()).unwrap_or_default()
}

/// The commands that make an app with everything it needs, and the same as the lines of its Cargo.toml.
fn commands() -> [String; 2] {
    let (ops, eframe, viewr) = (short(version()), in_manifest("eframe = \""), short(in_manifest("viewr = { version = \"")));
    [
        "cargo new my-app\ncd my-app\ncargo add viewr-ops viewr eframe\n".into(),
        format!("[dependencies]\neframe = \"{eframe}\"\nviewr = \"{viewr}\"\nviewr-ops = \"{ops}\"\n"),
    ]
}

/// The smallest example, without what it says of itself as an example.
fn hello() -> String {
    let lines = HELLO.lines().skip_while(|line| line.starts_with("//!") || line.is_empty());
    lines.map(|line| format!("{line}\n")).collect()
}

pub fn show(ui: &mut Ui, look: &mut Look, together: &mut dyn Demo) {
    let t = theme(ui);
    ui.horizontal_wrapped(|ui| {
        ui.label(name(t.text_size * TITLE));
        Badge::new(version()).status(Status::Info).show(ui);
    });
    ui.scope(|ui| {
        ui.set_max_width(LEAD_WIDTH.min(ui.available_width()));
        let lead = "egui views for tools that monitor and investigate systems: log viewers, monitoring dashboards, security and incident analysis, packet and file inspectors, and debuggers.";
        ui.label(RichText::new(lead).size(t.text_size * LEAD));
    });
    ui.weak("Each view has a page with its options and the code to copy. All data is made up.");
    ui.add_space(t.gap());

    Card::new("Someone guessed a password").show(ui, |ui| together.show(ui));
    Card::new("Choose a look").show(ui, |ui| looks(ui, look));
    let [new, dependencies] = commands();
    Grid::new().min_width(CARD).show(ui, |grid| {
        grid.cell(|ui| code_card(ui, "Make an app", &new));
        grid.cell(|ui| code_card(ui, "Or add these to yours, in Cargo.toml", &dependencies));
    });
    ui.weak(
        "eframe opens the window, and egui comes with it. viewr has the themes, and the forms, tables, menus and windows around the views.",
    );
    ui.add_space(t.gap());
    code_card(ui, "The smallest app, in src/main.rs", &hello());
}

/// Every style and palette, each on a button that is drawn with it.
fn looks(ui: &mut Ui, look: &mut Look) {
    ui.horizontal_wrapped(|ui| {
        for style in Style::ALL {
            let on = style == look.style;
            if Button::new(style.name.clone()).style(style.clone()).pressed(on).show(ui).clicked() {
                look.style = style;
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        for palette in Palette::ALL {
            if Button::new(palette.name.clone()).primary().palette(palette.clone()).show(ui).clicked() {
                look.palette = palette;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_found() {
        assert_eq!(version().split('.').count(), 3);
        assert_eq!(short("1.2.3"), "1.2");
        assert_eq!(commands()[1].matches(char::is_numeric).count(), 7, "{:?}", commands());
        assert!(hello().starts_with("use eframe") && hello().contains("fn main"));
    }
}
