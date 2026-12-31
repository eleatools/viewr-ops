//! The views. Each finds its theme by itself, is drawn with `show`, and knows of no other.

/// Gives a view the methods that change its theme and, in the first form, its id.
macro_rules! view {
    (id [$($generics:tt)*] $name:ident $(<$($args:tt),*>)?) => {
        view!([$($generics)*] $name $(<$($args),*>)?);
        impl<$($generics)*> $name $(<$($args),*>)? {
            /// Keeps the scroll position and zoom under this name. By default they go by the view's place among other components, and are
            /// lost when something before it comes or goes.
            pub fn id(mut self, id: impl std::hash::Hash + std::fmt::Debug) -> Self {
                self.over.id = Some(viewr::egui::Id::unique(("viewr-ops", stringify!($name), id)));
                self
            }
        }
    };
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
mod graph;
mod hex_view;
mod line_chart;
mod matrix;
mod stream;
mod timeline;
mod tree_table;

pub use activity_bar::ActivityBar;
pub use graph::Graph;
#[cfg(test)]
pub(crate) use graph::{LINKED, placed};
pub use hex_view::{HexView, Region};
pub use line_chart::{Extremes, Line, LineChart, LineChartResponse, Threshold};
pub use matrix::Matrix;
pub use stream::Stream;
pub use timeline::{Events, Lane, Link, Timeline, TimelineResponse};
pub use tree_table::{TreeRow, TreeTable, TreeTableResponse};

use std::sync::Arc;
use viewr::{
    Palette, Style, Theme,
    egui::{Color32, Id, Ui},
    theme, theme_scope,
};

/// What the user did in a view in which something can be chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct ViewResponse<K> {
    /// The user chose something else, or nothing.
    pub selected: bool,
    /// What was double-clicked, or what was chosen when Enter was pressed.
    pub opened: Option<K>,
}

/// What one view changes about the theme around it, and the name it goes by.
#[derive(Debug, Default, Clone)]
struct Overrides {
    style: Option<Style>,
    palette: Option<Palette>,
    accent: Option<Color32>,
    id: Option<Id>,
}

impl Overrides {
    /// Draws a view with its theme and id, as a section of its own when its theme differs from the one around it.
    fn section<R>(self, ui: &mut Ui, draw: impl FnOnce(&mut Ui, &Arc<Theme>, Id) -> R) -> R {
        let around = theme(ui);
        let Self { style, palette, accent, id } = self;
        let id = id.unwrap_or_else(|| ui.next_auto_id());
        if style.is_none() && palette.is_none() && accent.is_none() {
            // Of its own too, so that what it draws in one frame but not in the next does not rename the components after it.
            return ui.scope(|ui| draw(ui, &around, id)).inner;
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
            draw(ui, &t, id)
        })
    }
}
