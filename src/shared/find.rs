//! Finding items, and keeping which one is chosen.

use std::ops::Range;
use viewr::egui::{Id, Ui};

/// The place for which this holds. The last one is tried first; a missing one is searched for in every frame, as it can come back anywhere.
pub(crate) fn find<P: Clone + Send + Sync + 'static>(
    ui: &Ui,
    id: Id,
    is_it: impl Fn(&P) -> bool,
    search: impl FnOnce() -> Option<P>,
) -> Option<P> {
    let id = id.with("found");
    let known = ui.data(|d| d.get_temp::<P>(id)).filter(is_it);
    if known.is_some() {
        return known;
    }
    let at = search()?;
    ui.data_mut(|d| d.insert_temp(id, at.clone()));
    Some(at)
}

/// The first of these places for which this no longer holds, when it holds for all before that.
pub(crate) fn first(places: Range<usize>, holds: impl Fn(usize) -> bool) -> usize {
    let (mut low, mut high) = (places.start, places.end);
    while low < high {
        let middle = low + (high - low) / 2;
        if holds(middle) { low = middle + 1 } else { high = middle }
    }
    low
}

/// Chooses something, or nothing, where the app lets the user choose. Returns whether that is something else.
pub(crate) fn choose<K: PartialEq>(key: Option<K>, selected: &mut Option<&mut Option<K>>) -> bool {
    let Some(selected) = selected else { return false };
    let other = **selected != key;
    **selected = key;
    other
}
