//! The smallest app: a bar over ten minutes, to choose a range on.
//!
//!     cargo run --example hello

use eframe::egui;
use viewr::{Page, Palette, Style, Theme};
use viewr_ops::{ActivityBar, Axis, Span};

const SECOND: i128 = 1_000_000_000;

struct Hello {
    counts: Vec<u32>,
    shown: Option<Span>,
}

impl eframe::App for Hello {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        Page::new().show(ui, |ui| {
            let counts = &self.counts;
            ActivityBar::new(Span::new(0, 600 * SECOND), counts.len(), |i| counts[i]).axis(Axis::elapsed()).range(&mut self.shown).show(ui);
            match self.shown {
                Some(range) => ui.label(format!("{} seconds", range.len() / SECOND as u128)),
                None => ui.label("Drag over the bars to choose a range"),
            };
        });
    }
}

fn main() -> eframe::Result {
    let start = |cc: &eframe::CreationContext<'_>| {
        viewr::install(&cc.egui_ctx, Theme::new(Style::SOFT, Palette::TEAL_DARK));
        let counts = (0..120).map(|i| i * 37 % 19 + if i > 80 { 20 } else { 0 }).collect();
        Ok(Box::new(Hello { counts, shown: None }) as Box<dyn eframe::App>)
    };
    eframe::run_native("Hello", eframe::NativeOptions::default(), Box::new(start))
}
