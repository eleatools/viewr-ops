//! The page around the views: what to choose from, and each with its code and its options.

use crate::{
    code::colored,
    demos::{Demo, GROUPS, Look, PARTS},
    intro,
};
use viewr::{
    Badge, Card, CopyButton, Dropdown, List, MenuBar, Page, Palette, Sidebar, Style, Switch, TextInput, Theme,
    egui::{self, Align, Hyperlink, Layout, ScrollArea, Sense, Ui},
    show_notices, theme,
};

/// Below this width the sidebar becomes a list at the top, and below the other the options go under the view.
const SIDEBAR_FROM: f32 = 860.0;
const BESIDE_FROM: f32 = 640.0;
const OPTIONS: f32 = 260.0;
/// The size of the icon beside the name in the bar, as a part of the name.
const ICON: f32 = 1.2;
/// The width of the fields for the style and the palette.
const LOOK: f32 = 130.0;

#[derive(Clone, Copy, PartialEq)]
enum Shown {
    Intro,
    Theme,
    /// One of `PARTS`.
    Part(usize),
}

impl Shown {
    fn all() -> impl Iterator<Item = Self> {
        [Self::Intro, Self::Theme].into_iter().chain((0..PARTS.len()).map(Self::Part))
    }
    fn name(self) -> &'static str {
        match self {
            Self::Intro => "Introduction",
            Self::Theme => "Theme",
            Self::Part(i) => PARTS[i].name,
        }
    }
    /// Whether it is found by this, in small letters. The names in the code count too.
    fn matches(self, find: &str) -> bool {
        let reference = if let Self::Part(i) = self { PARTS[i].reference } else { &[] };
        [self.name()].iter().chain(reference).any(|name| name.to_lowercase().contains(find))
    }
    /// What the address of its page ends in.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    fn address(self) -> String {
        format!("#{}", self.name().to_lowercase().replace(' ', "-"))
    }
}

pub struct Site {
    shown: Shown,
    find: String,
    look: Look,
    installed: Option<[Theme; 2]>,
    /// Those of `PARTS`.
    demos: Vec<Box<dyn Demo>>,
    /// The end of the address, as it was last seen or set.
    #[cfg(target_arch = "wasm32")]
    address: String,
}

impl Site {
    pub fn new(ctx: &egui::Context) -> Self {
        let (look, mut installed) = (Look::default(), None);
        look.install(ctx, &mut installed);
        Self {
            shown: Shown::Intro,
            find: String::new(),
            installed,
            look,
            demos: PARTS.iter().map(|part| (part.demo)()).collect(),
            #[cfg(target_arch = "wasm32")]
            address: String::new(),
        }
    }

    /// Follows the address of the page, so that each view has one, and Back returns to the one before.
    #[cfg(target_arch = "wasm32")]
    fn follow_address(&mut self, frame: &eframe::Frame) {
        let now = &frame.info().web_info.location.hash;
        if *now != self.address {
            self.address = now.clone();
            self.shown = Shown::all().find(|s| s.address() == *now).unwrap_or(Shown::Intro);
        }
    }
    #[cfg(target_arch = "wasm32")]
    fn set_address(&mut self) {
        if let Some(window) = web_sys::window() {
            _ = window.location().set_hash(&self.shown.address());
        }
    }

    fn bar(&mut self, ui: &mut Ui, wide: bool) {
        ui.spacing_mut().item_spacing.x = theme(ui).gap();
        let size = egui::TextStyle::Heading.resolve(ui.style()).size;
        intro::icon(ui, size * ICON);
        let name = ui.add(egui::Label::new(intro::name(size)).selectable(false).sense(Sense::click()));
        if name.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.shown = Shown::Intro;
        }
        if wide {
            Badge::new(intro::version()).show(ui);
            ui.add_space(theme(ui).gap());
            self.quick_look(ui);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = theme(ui).padding().x;
            link(ui, "GitHub", "https://github.com/eleatools/viewr-ops");
            link(ui, "crates.io", "https://crates.io/crates/viewr-ops");
            link(ui, "Documentation", "https://docs.rs/viewr-ops");
        });
    }

    fn sidebar(&mut self, ui: &mut Ui) {
        TextInput::new(&mut self.find).hint("Search").clear("Clear the search").show(ui);
        let find = self.find.trim().to_lowercase();
        let found: Vec<Shown> = Shown::all().filter(|s| s.matches(&find)).collect();
        if found.is_empty() {
            ui.weak("No view has that name");
        }
        let group = |shown: Shown| if let Shown::Part(i) = shown { PARTS[i].group } else { "" };
        for name in [""].into_iter().chain(GROUPS) {
            let these: Vec<Shown> = found.iter().copied().filter(|s| group(*s) == name).collect();
            if these.is_empty() {
                continue;
            }
            if !name.is_empty() {
                ui.add_space(theme(ui).gap());
                ui.weak(name);
            }
            // All names are ASCII, so the places in small letters are those in the name.
            let parts = |s: &Shown| match find.as_str() {
                "" => Vec::new(),
                find => s.name().to_ascii_lowercase().match_indices(find).map(|(at, part)| at..at + part.len()).collect(),
            };
            List::new(&mut self.shown, &these, |s| s.name().into()).highlight(parts).show(ui);
        }
    }

    /// The parts of the theme that are changed most, in a row that is in sight beside every view.
    fn quick_look(&mut self, ui: &mut Ui) {
        Dropdown::new(&mut self.look.style, &Style::ALL, |s| s.name.to_string()).width(LOOK).tooltip("Style").show(ui);
        Dropdown::new(&mut self.look.palette, &Palette::ALL, |p| p.name.to_string()).width(LOOK).tooltip("Palette").show(ui);
        Switch::new(&mut self.look.compact, "Compact").show(ui);
    }

    fn page(&mut self, ui: &mut Ui) {
        let shown = self.shown;
        let (about, reference, demo): (_, _, &mut dyn Demo) = match shown {
            Shown::Intro => return intro::show(ui, &mut self.look, self.demos[0].as_mut()),
            Shown::Theme => {
                let about = "The views follow the theme of viewr: a style, a palette, a density and fonts. Its DataColors has colours for data that suit it, such as those of the lines, cells and nodes here.";
                (about, &["viewr::struct.DataColors"][..], &mut self.look)
            }
            Shown::Part(i) => (PARTS[i].about, PARTS[i].reference, self.demos[i].as_mut()),
        };
        ui.heading(shown.name());
        ui.label(about);
        ui.horizontal_wrapped(|ui| {
            ui.weak("Reference:");
            for page in reference {
                let name = page.split('.').next_back().unwrap_or_default();
                let (of, page) = page.split_once("::").unwrap_or(("viewr_ops", page));
                link(ui, name, &format!("https://docs.rs/{}/latest/{of}/{page}.html", of.replace('_', "-")));
            }
        });
        ui.add_space(theme(ui).gap());

        // Each has its own places to scroll to and to type in.
        ui.push_id(shown.name(), |ui| {
            let (width, gap) = (ui.available_width(), theme(ui).gap());
            if width < BESIDE_FROM {
                let code = preview(ui, demo);
                Card::new("Options").show(ui, |ui| demo.options(ui));
                code_card(ui, "Code", &code);
                return;
            }
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(width - OPTIONS - gap);
                    let code = preview(ui, demo);
                    code_card(ui, "Code", &code);
                });
                ui.vertical(|ui| {
                    ui.set_width(OPTIONS);
                    Card::new("Options").show(ui, |ui| demo.options(ui));
                });
            });
        });
    }
}

/// Draws the view, and returns its code.
fn preview(ui: &mut Ui, demo: &mut dyn Demo) -> String {
    Card::new("Preview").show(ui, |ui| demo.show(ui))
}

/// Code with a button below it that copies it.
pub fn code_card(ui: &mut Ui, title: &str, code: &str) {
    Card::new(title).show(ui, |ui| {
        let text = egui::Label::new(colored(code.trim_end(), &theme(ui))).selectable(true).extend();
        ScrollArea::horizontal().id_salt(title).show(ui, |ui| ui.add(text));
        CopyButton::new(code).label("Copy code").show(ui);
    });
}

fn link(ui: &mut Ui, text: &str, to: &str) {
    ui.add(Hyperlink::from_label_and_url(text, to).open_in_new_tab(true));
}

impl eframe::App for Site {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        #[cfg(target_arch = "wasm32")]
        self.follow_address(_frame);
        #[cfg(target_arch = "wasm32")]
        let before = self.shown;

        self.draw(ui);

        #[cfg(target_arch = "wasm32")]
        if self.shown != before {
            self.set_address();
        }
    }
}

impl Site {
    fn draw(&mut self, ui: &mut Ui) {
        let wide = ui.available_width() >= SIDEBAR_FROM;
        MenuBar::new().docked().show(ui, |ui| self.bar(ui, wide));
        if wide {
            Sidebar::left("views").show(ui, |ui| self.sidebar(ui));
        }
        Page::new().show(ui, |ui| {
            if !wide {
                let all: Vec<Shown> = Shown::all().collect();
                Dropdown::new(&mut self.shown, &all, |s| s.name().into()).search("Search").show(ui);
                ui.horizontal_wrapped(|ui| self.quick_look(ui));
                ui.add_space(theme(ui).gap());
            }
            self.page(ui);
        });
        show_notices(ui);

        self.look.install(ui.ctx(), &mut self.installed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_page_has_an_address_and_a_group() {
        let addresses: BTreeSet<String> = Shown::all().map(Shown::address).collect();
        assert_eq!(addresses.len(), PARTS.len() + 2);
        assert!(PARTS.iter().all(|part| GROUPS.contains(&part.group)));
        assert!(Shown::all().any(|s| s.name() == "Graph" && s.matches("struct.graph")));
    }

    #[test]
    fn every_page_can_be_drawn_at_any_width() {
        let ctx = egui::Context::default();
        let mut site = Site::new(&ctx);
        for shown in Shown::all() {
            site.shown = shown;
            for width in [360.0, 860.0, 1400.0] {
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 800.0));
                for _ in 0..2 {
                    let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
                    let mut out = ctx.run_ui(input, |ui| site.draw(ui));
                    out.textures_delta.clear();
                    // egui writes on the screen when two components have the same id.
                    assert!(!format!("{:?}", out.shapes).contains("use of"), "{} at {width}", shown.name());
                }
            }
        }
    }
}
