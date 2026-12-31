//! The menu of an item, such as a line or a node.

use viewr::{
    Menu,
    egui::{Pos2, Response, Ui},
};

/// Fills the menu of the item with this key.
pub(crate) type Items<'a, K> = Box<dyn FnMut(&mut Ui, &K) + 'a>;

/// Where the user asked for a menu in `view`, if its items have one.
pub(crate) fn asked<K>(view: &Response, items: &Option<Items<'_, K>>) -> Option<Pos2> {
    view.interact_pointer_pos().filter(|_| view.secondary_clicked() && items.is_some())
}

/// Shows the menu of the item that was clicked with the secondary button in `view`, which is the one `under` the pointer. The menu stays
/// with that item by its key, as others can take its place on the screen, and closes when the item is no longer `there`.
pub(crate) fn menu<K: Clone + Send + Sync + 'static>(
    ui: &Ui,
    view: &Response,
    under: Option<K>,
    there: impl FnOnce(&K) -> bool,
    items: &mut Option<Items<'_, K>>,
) {
    let (Some(items), id) = (items, view.id.with("menu")) else { return };
    let opens = view.secondary_clicked();
    if opens {
        ui.data_mut(|d| d.insert_temp(id, under));
    }
    let Some(key) = ui.data(|d| d.get_temp::<Option<K>>(id)).flatten() else { return };
    // One that is not asked for closes by itself.
    let open = there(&key) && Menu::context(ui, view, |ui| items(ui, &key)).is_some();
    if !open && !opens {
        ui.data_mut(|d| d.insert_temp::<Option<K>>(id, None));
    }
}
