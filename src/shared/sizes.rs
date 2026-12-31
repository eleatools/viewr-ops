//! The sizes of what a view draws, which an app can change.

/// How an app changes the sizes of a view.
pub(crate) type Change<'a, S> = Option<Box<dyn FnOnce(&mut S) + 'a>>;

/// Makes the sizes of a view, each with what it is by default: for a comfortable theme and, where that differs, for a compact one.
macro_rules! sizes {
    ($(#[$about:meta])* $name:ident { $($(#[$what:meta])* $size:ident: $comfortable:literal $(/ $compact:literal)?,)* }) => {
        $(#[$about])*
        ///
        /// In points beside text of the usual size, unless it says otherwise. One that is not a number, or is below 0, counts as the
        /// default.
        #[derive(Debug, Clone, Copy, PartialEq)]
        #[non_exhaustive]
        pub struct $name {
            $($(#[$what])* pub $size: f32,)*
        }

        impl $name {
            /// Those that go with a theme, after what the app changed.
            fn of(t: &viewr::Theme, change: crate::shared::sizes::Change<'_, Self>) -> Self {
                let usual = |sizes: &[f32]| if t.density == viewr::Density::Compact { sizes[sizes.len() - 1] } else { sizes[0] };
                let usual = Self { $($size: usual(&[$comfortable $(, $compact)?]),)* };
                let mut own = usual;
                if let Some(change) = change {
                    change(&mut own);
                }
                $(own.$size = crate::shared::draw::usable(own.$size).unwrap_or(usual.$size);)*
                own
            }
        }
    };
}
pub(crate) use sizes;
