//! A page for each view.

/// Gives a view what it has of its own, and writes that in its code.
macro_rules! own {
    ($view:ident, $code:ident, $own:expr) => {
        crate::code::with!($view, $code;
            $own.style.is_some() => style($own.style() => $own.style_code());
            $own.accent => accent($crate::demos::ACCENT => $crate::demos::ACCENT_CODE);
        );
    };
}

/// The code of samples: the same files that the page draws.
macro_rules! samples {
    ($($name:literal),*) => { [$(crate::code::sample(include_str!(concat!("../samples/", $name, ".rs")))),*].join("\n") };
}

mod activity_bar;
mod diff;
mod graph;
mod hex_view;
mod line_chart;
mod look;
mod matrix;
mod parts;
mod sequence;
mod stream;
mod timeline;
mod together;
mod tree_table;

pub use look::Look;
pub use parts::{GROUPS, PARTS};

use viewr::{
    Dropdown, FormField, Slider, Style, Switch,
    egui::{Color32, Key, Response, Ui},
};
use viewr_ops::{Axis, Controls};

/// A view with its options.
pub trait Demo {
    /// Draws the view as the options have it, and returns the code that does.
    fn show(&mut self, ui: &mut Ui) -> String;
    /// Draws the options.
    fn options(&mut self, ui: &mut Ui);
}

/// What every view can have of its own, whatever the theme around it.
#[derive(Clone, Default)]
pub struct Own {
    style: Option<Style>,
    accent: bool,
}

/// The accent of a view with its own, and how it is written.
const ACCENT: Color32 = Color32::from_rgb(214, 112, 48);
const ACCENT_CODE: &str = "Color32::from_rgb(214, 112, 48)";

impl Own {
    fn options(&mut self, ui: &mut Ui) {
        let styles: Vec<Option<Style>> = [None].into_iter().chain(Style::ALL.map(Some)).collect();
        let name = |style: &Option<Style>| style.as_ref().map_or("Like the app".into(), |s| s.name.to_string());
        field(ui, "Its own style", |ui| Dropdown::new(&mut self.style, &styles, name).show(ui));
        Switch::new(&mut self.accent, "Its own accent").show(ui);
    }
    fn style(&self) -> Style {
        self.style.clone().unwrap_or(Style::SOFT)
    }
    fn style_code(&self) -> String {
        constant("Style", &self.style().name)
    }
    #[cfg(test)]
    fn some(on: bool) -> Self {
        if on { Self { style: Some(Style::TECHNICAL), accent: true } } else { Self::default() }
    }
}

/// How a built-in style or palette is written: `Teal dark` is `Palette::TEAL_DARK`.
fn constant(of: &str, name: &str) -> String {
    format!("{of}::{}", name.to_uppercase().replace(' ', "_"))
}

/// What a demo changes about how its view looks and works.
#[derive(Clone, Default)]
struct Changes {
    sizes: bool,
    colors: bool,
    tooltips: bool,
    controls: bool,
}

impl Changes {
    /// Draws an option for each that has a label.
    fn options(&mut self, ui: &mut Ui, [sizes, colors, tooltips, controls]: [&str; 4]) {
        for (on, label) in
            [(&mut self.sizes, sizes), (&mut self.colors, colors), (&mut self.tooltips, tooltips), (&mut self.controls, controls)]
        {
            if !label.is_empty() {
                Switch::new(on, label).show(ui);
            }
        }
    }
    #[cfg(test)]
    fn all(on: bool) -> Self {
        Self { sizes: on, colors: on, tooltips: on, controls: on }
    }
}

/// How that is said where it is the same in several demos.
const TOOLTIPS: &str = "Its own tooltips";
const STILL: &str = "No dragging or zooming";
const WALKS: &str = "Also moves with J and K";
const WALKS_CODE: &str = "|c| {
            c.up.push(Key::K);
            c.down.push(Key::J);
        }";

/// Lets J and K do what the arrows down and up do.
fn walks(c: &mut Controls) {
    c.up.push(Key::K);
    c.down.push(Key::J);
}

fn field(ui: &mut Ui, label: &str, component: impl FnOnce(&mut Ui) -> Response) {
    FormField::new(label).show(ui, component);
}

/// A clock in UTC, or two hours ahead of it.
fn clock(ahead: bool) -> Axis<'static> {
    if ahead { Axis::clock().offset(|_| 2 * 3600) } else { Axis::clock() }
}

fn clock_code(ahead: bool) -> &'static str {
    if ahead { "Axis::clock().offset(|_| 2 * 3600)" } else { "Axis::clock()" }
}

fn clock_option(ui: &mut Ui, ahead: &mut bool) {
    Switch::new(ahead, "Two hours ahead of UTC").show(ui);
}

/// One for each way in which this many questions can be answered.
#[cfg(test)]
fn each<D>(questions: u32, make: impl Fn(&dyn Fn(u32) -> bool) -> D) -> Vec<D> {
    (0..1u32 << questions).map(|bits| make(&|question| bits >> question & 1 == 1)).collect()
}

/// A height that a view has only when it is switched on.
#[derive(Clone)]
struct Height {
    on: bool,
    points: f32,
}

impl Height {
    fn option(&mut self, ui: &mut Ui, range: std::ops::RangeInclusive<f32>) {
        Switch::new(&mut self.on, "Its own height").show(ui);
        if self.on {
            Slider::new(&mut self.points, range).step(10.0).show(ui);
        }
    }
}

/// How long there is between two new items, in seconds.
const PAUSE: f64 = 0.7;

/// Items that keep coming while it is switched on.
struct Live {
    on: bool,
    /// When the last one came, in seconds.
    last: f64,
}

impl Live {
    fn new(on: bool) -> Self {
        Self { on, last: 0.0 }
    }
    /// Whether it is time for another one.
    fn comes(&mut self, ui: &Ui) -> bool {
        if !self.on {
            return false;
        }
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(PAUSE));
        let now = ui.input(|i| i.time);
        let comes = now - self.last >= PAUSE;
        if comes {
            self.last = now;
        }
        comes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::Path, process::Command};
    use viewr::egui::{Context, RawInput};

    /// Draws this, and returns its code.
    fn code(ctx: &Context, mut demo: Box<dyn Demo>) -> String {
        let mut code = String::new();
        let mut out = ctx.run_ui(RawInput::default(), |ui| {
            code = demo.show(ui);
            demo.options(ui);
        });
        out.textures_delta.clear();
        code
    }

    /// The code beside a view is copied into programs, so all of it has to build, without a warning.
    #[test]
    fn code_builds() {
        let ctx = Context::default();
        viewr::install(&ctx, viewr::Theme::default());
        let mut all: Vec<String> = Look::all().into_iter().map(|look| code(&ctx, Box::new(look))).collect();
        for part in &PARTS {
            let codes: Vec<String> = (part.all)().into_iter().map(|demo| code(&ctx, demo)).collect();
            assert!(!codes.is_empty(), "{} has none", part.name);
            all.extend(codes);
        }
        all.sort_unstable();
        all.dedup();
        assert!(all.len() > 200, "only {} kinds of code", all.len());

        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let dir = root.join("target/shown-code");
        fs::create_dir_all(dir.join("src")).unwrap();
        let manifest = "[package]\nname = \"shown-code\"\nedition = \"2024\"\n\n[workspace]\n\n[dependencies]\nviewr = \"0.2.7\"\nviewr-ops = { path = \"../../..\" }\n";
        fs::write(dir.join("Cargo.toml"), manifest).unwrap();
        fs::copy(root.join("Cargo.lock"), dir.join("Cargo.lock")).unwrap();
        let modules: String = all.iter().enumerate().map(|(i, code)| format!("pub mod code_{i} {{\n{code}}}\n")).collect();
        // The functions are for the program to call.
        fs::write(dir.join("src/lib.rs"), format!("#![deny(warnings)]\n#![allow(dead_code)]\n{modules}")).unwrap();
        let cargo = Command::new(env!("CARGO")).args(["check", "--quiet", "--offline"]).current_dir(&dir).output().unwrap();
        assert!(cargo.status.success(), "{}", String::from_utf8_lossy(&cargo.stderr));
    }
}
