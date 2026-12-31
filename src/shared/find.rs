//! Finding items, and keeping which one is chosen.

use std::ops::Range;
use viewr::egui::{Id, Ui};

/// The place of the item with this key among these. The last place is tried first; a missing one is looked for everywhere, as it can come
/// back anywhere.
pub(crate) fn find<K: PartialEq>(ui: &Ui, id: Id, key: &K, places: Range<usize>, key_at: impl Fn(usize) -> K) -> Option<usize> {
    let id = id.with("found");
    let is_it = |at: &usize| key_at(*at) == *key;
    let known = ui.data(|d| d.get_temp::<usize>(id)).filter(|at| places.contains(at) && is_it(at));
    if known.is_some() {
        return known;
    }
    let at = places.into_iter().find(is_it)?;
    ui.data_mut(|d| d.insert_temp(id, at));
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
