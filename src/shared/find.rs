//! Where the item with a key is, so that it is not looked for in every frame.

use std::ops::Range;
use viewr::egui::{Id, Ui};

/// The place of the item with this key among these. One that was found is quick to find again while it stays there. One that is missing is
/// looked for everywhere each time, as it can come back at any place.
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
