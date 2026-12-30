//! The views. Each finds its theme by itself, is drawn with `show`, and knows of no other.

/// Gives a view the methods that change its theme.
macro_rules! view {
    ([$($generics:tt)*] $name:ident $(<$($args:tt),*>)?) => {
        impl<$($generics)*> $name $(<$($args),*>)? {
            /// Draws this one in another style.
            pub fn style(mut self, style: viewr::Style) -> Self {
                self.over.style = Some(style);
                self
            }
            /// Draws this one with another palette.
            pub fn palette(mut self, palette: viewr::Palette) -> Self {
                self.over.palette = Some(palette);
                self
            }
            /// Draws this one with another accent.
            pub fn accent(mut self, accent: viewr::egui::Color32) -> Self {
                self.over.accent = Some(accent);
                self
            }
        }
    };
}

mod activity_bar;

pub use activity_bar::ActivityBar;

use std::sync::Arc;
use viewr::{
    Palette, Style, Theme,
    egui::{Color32, Ui},
    theme, theme_scope,
};

/// What one view changes about the theme around it.
#[derive(Debug, Default, Clone)]
struct Overrides {
    style: Option<Style>,
    palette: Option<Palette>,
    accent: Option<Color32>,
}

impl Overrides {
    /// Draws a view with its theme, as a section of its own when that differs from the theme around it.
    fn section<R>(self, ui: &mut Ui, draw: impl FnOnce(&mut Ui, &Arc<Theme>) -> R) -> R {
        let around = theme(ui);
        let Self { style, palette, accent } = self;
        if style.is_none() && palette.is_none() && accent.is_none() {
            return draw(ui, &around);
        }
        let change = |mut t: Theme| {
            t.style = style.unwrap_or(t.style);
            t.palette = palette.unwrap_or(t.palette);
            match accent {
                Some(accent) => t.accent(accent),
                None => t,
            }
        };
        theme_scope(ui, change, |ui| {
            let t = theme(ui);
            draw(ui, &t)
        })
    }
}

/// A length made for text of the usual size, beside text of this size.
fn scaled(t: &Theme, length: f32) -> f32 {
    length * t.text_size / Theme::default().text_size
}

/// A length that can be drawn with, no longer than any screen.
fn usable(length: f32) -> Option<f32> {
    const LONGEST: f32 = 10_000.0;
    (length >= 0.0).then(|| length.min(LONGEST))
}
