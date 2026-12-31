//! What the mouse and the keys do in a view.

use super::draw::keep_arrows;
use viewr::egui::{InputState, Key, Modifiers, Response, Sense, Ui};

/// What a user can do in a view with the mouse and the keys. Everything is on by default, and a view uses what applies to it.
///
/// ```
/// # fn draw(ui: &mut viewr::egui::Ui, lanes: &[viewr_ops::Lane<'_>]) {
/// use viewr::egui::Key;
/// use viewr_ops::Timeline;
///
/// Timeline::new(lanes)
///     .controls(|c| {
///         c.double_click = false;
///         c.left.push(Key::H);
///         c.right.push(Key::L);
///     })
///     .show(ui);
/// # }
/// ```
///
/// Keys are named by the character they give, so a digit is one on every keyboard, with or without Shift. A key works in the view that has
/// the keyboard, and an empty list switches off what it does.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Controls {
    /// Dragging, which moves what is shown, or chooses in a [`HexView`](crate::HexView) and an [`ActivityBar`](crate::ActivityBar).
    pub drag: bool,
    /// Zooming, with Ctrl and the wheel, with two fingers or with the keys.
    pub zoom: bool,
    /// What a double-click does beyond a click: opening an item, or showing everything.
    pub double_click: bool,
    /// The keyboard. Without it, the Tab key passes the view by.
    pub keyboard: bool,
    /// Moves to the left, or chooses what is there.
    pub left: Vec<Key>,
    /// Moves to the right, or chooses what is there.
    pub right: Vec<Key>,
    /// Goes to what is above.
    pub up: Vec<Key>,
    /// Goes to what is below.
    pub down: Vec<Key>,
    /// Goes up by as much as can be seen.
    pub page_up: Vec<Key>,
    /// Goes down by as much as can be seen.
    pub page_down: Vec<Key>,
    /// Goes to the first line or byte.
    pub first: Vec<Key>,
    /// Goes to the last line or byte.
    pub last: Vec<Key>,
    /// Shows less, but larger.
    pub zoom_in: Vec<Key>,
    /// Shows more, but smaller.
    pub zoom_out: Vec<Key>,
    /// Shows everything.
    pub everything: Vec<Key>,
    /// Opens what is chosen.
    pub open: Vec<Key>,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            drag: true,
            zoom: true,
            double_click: true,
            keyboard: true,
            left: vec![Key::ArrowLeft],
            right: vec![Key::ArrowRight],
            up: vec![Key::ArrowUp],
            down: vec![Key::ArrowDown],
            page_up: vec![Key::PageUp],
            page_down: vec![Key::PageDown],
            first: vec![Key::Home],
            last: vec![Key::End],
            // + and = share a key on many keyboards, so both count, with or without Shift.
            zoom_in: vec![Key::Plus, Key::Equals],
            zoom_out: vec![Key::Minus],
            everything: vec![Key::Home],
            open: vec![Key::Enter],
        }
    }
}

impl Controls {
    /// What a view senses in which something can be clicked and, when it `drags`, dragged.
    pub(crate) fn sense(&self, drags: bool) -> Sense {
        let mut sense = Sense::CLICK;
        sense.set(Sense::DRAG, drags && self.drag);
        sense.set(Sense::FOCUSABLE, self.keyboard);
        sense
    }
    /// Gives a view the keyboard.
    pub(crate) fn focus(&self, view: &Response) {
        if self.keyboard {
            view.request_focus();
        }
    }
    /// Whether a view has the keyboard. It then keeps the arrows that it uses, rather than letting them go to the next component.
    pub(crate) fn focused(&self, ui: &Ui, view: &Response, sideways: bool, upwards: bool) -> bool {
        if !view.has_focus() {
            return false;
        }
        if !self.keyboard {
            view.surrender_focus();
            return false;
        }
        let lists = [(sideways, &self.left), (sideways, &self.right), (upwards, &self.up), (upwards, &self.down)];
        let used = |arrows: [Key; 2]| lists.iter().any(|(on, keys)| *on && keys.iter().any(|key| arrows.contains(key)));
        keep_arrows(ui, view.id, used([Key::ArrowLeft, Key::ArrowRight]), used([Key::ArrowUp, Key::ArrowDown]));
        true
    }
    /// Whether a view was double-clicked, where that does something.
    pub(crate) fn double_clicked(&self, view: &Response) -> bool {
        self.double_click && view.double_clicked()
    }
}

/// How often one of these keys was pressed, alone or with Shift.
pub(crate) fn pressed(i: &mut InputState, keys: &[Key]) -> usize {
    keys.iter().map(|key| i.count_and_consume_key(Modifiers::NONE, *key)).sum()
}

/// How often keys were pressed that go one way, less how often those that go the other way were.
pub(crate) fn steps(i: &mut InputState, on: &[Key], back: &[Key]) -> i32 {
    pressed(i, on) as i32 - pressed(i, back) as i32
}
