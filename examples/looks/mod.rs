//! What the examples share: a choice of style and palette, and opening a window.

use eframe::egui;
use viewr::{Dropdown, Palette, Style, Theme, install};

/// The style and the palette that the user chose.
pub struct Looks {
    style: Style,
    palette: Palette,
}

impl Looks {
    pub fn new(theme: &Theme) -> Self {
        Self { style: theme.style.clone(), palette: theme.palette.clone() }
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        let before = (self.style.clone(), self.palette.clone());
        Dropdown::new(&mut self.style, &Style::ALL, |s| s.name.to_string()).width(140.0).show(ui);
        Dropdown::new(&mut self.palette, &Palette::ALL, |p| p.name.to_string()).width(140.0).show(ui);
        if before != (self.style.clone(), self.palette.clone()) {
            install(ui.ctx(), Theme::new(self.style.clone(), self.palette.clone()));
        }
    }
}

/// Opens a window for an app.
pub fn run<A: eframe::App + 'static>(title: &str, size: [f32; 2], app: impl FnOnce(&Theme) -> A) -> eframe::Result {
    let start = |cc: &eframe::CreationContext<'_>| {
        let theme = Theme::new(Style::SOFT, Palette::TEAL_DARK);
        let app = app(&theme);
        install(&cc.egui_ctx, theme);
        Ok(Box::new(app) as Box<dyn eframe::App>)
    };
    let viewport = egui::ViewportBuilder::default().with_inner_size(size);
    eframe::run_native(title, eframe::NativeOptions { viewport, ..Default::default() }, Box::new(start))
}

/// Numbers that look random, and are the same in every run.
pub fn noise(i: u64) -> f64 {
    let mixed = (i.wrapping_add(1)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    let mixed = (mixed ^ (mixed >> 29)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    (mixed >> 40) as f64 / (1_u64 << 24) as f64
}
