# Changelog

What changes for apps that use viewr-ops, the newest version first. Versions follow [Semantic Versioning](https://semver.org): before 1.0, a new second number (0.1 to 0.2) can need changes in your app, and a new third number does not.

## 0.3.0 (2027-01-02)

Apps that use `viewr_ops::DataColors` have to take it from viewr. Nothing else needs changes.

- **`DataColors`:** it is in viewr now. Use `viewr::DataColors`, which is otherwise the same, in place of `viewr_ops::DataColors`.
- **viewr-kit:** what the views are made of, such as axes, zooming and summaries, is a crate of its own, [viewr-kit](https://github.com/eleatools/viewr-kit), to build your own views with.
- **viewr:** 0.2.8 or newer.

## 0.2.0 (2027-01-01)

The keys that an app gives a `TreeTable` now have to be `Hash` and `Debug` too. Numbers and texts are, and other types can derive them. Nothing else needs changes.

- **`Sequence`:** a new view, for messages between participants in order, such as the packets of a connection or the calls between services. It can follow new messages, as `Stream` does.
- **`Diff`:** a new view, for what changed between two versions of a text, side by side, such as a configuration before and after.
- **Nested events:** a `Timeline` shows events inside others, such as the calls that a request makes, each depth on a row of its own. Make them with `Events::nested`, and add to them with `push_nested`.
- **Names for screen readers:** each row of a `TreeTable` is named by the text of its first cell, or by `row.name` when that is filled with components.
- **Menus:** every view has `menu`, which opens when an item is clicked with the secondary button. Your app fills it, and is told which item it is for. In a `TreeTable`, each row has its own, with `row.menu`.
- **Sizes:** every view has `sizes`, which changes the size of what it draws, such as `Graph::new(…).sizes(|s| s.node = 12.0)`.
- **Colours:** `Stream`, `Matrix` and `Graph` have `color`, `HexView` has `byte_color`, and `Graph` has `link_color`, for items of your choice. `Threshold` has `color` too.
- **Tooltips:** `tooltip` replaces the whole text under the pointer, or shows none. A `Lane` has it for its events, and `Graph` also has `link_tooltip`.
- **Dates:** `Axis::write` writes dates and times your way, and is told what each is for.
- **Mouse and keys:** every view but `TreeTable` has `controls`, which switches off dragging, zooming, double-clicking or the keyboard, and sets the keys.
- **Searching:** `Stream` has `highlight`, which marks parts of a line, such as what a search found.
- **Choosing several rows:** `TreeTable` has `select_many`, with Shift, Ctrl and Ctrl+A.
- **Rows that move:** in a `TreeTable`, an open menu or a field in a cell stays with its row when others come before it.
- **Density:** every view takes less room in a compact theme. Before, only `TreeTable` did.
- **Style:** the rows of `Stream` and `HexView` have the stripes or lines of the style, `Stream` shows a status with the symbols of viewr, and its button to the newest line is one of viewr's.
- **Scroll bars:** they look like those of egui, and follow `spacing.scroll` in its style.
- **Fixed:** a `TreeTable` no longer stops the app when its scroll bar is pressed just as its last rows disappear.
- **Fixed:** a view that was scrolled out of sight could make components after it lose what they keep, such as the keyboard.
- **Fixed:** the names in a `Graph` no longer have a patch behind them that can be darker than what the graph is on. The links stop beside them instead.
- **Fixed:** the Tab key no longer stops at scroll bars, and those of a very narrow `Matrix` no longer get in each other's way.
- **viewr:** 0.2.7 or newer, which can be light or dark like the system. The views follow.

## 0.1.0 (2026-12-31)

The first version, for viewr 0.2.2 and Rust 1.96 or newer.

- **Time:** `ActivityBar` for an overview to choose a range on, `Timeline` for events in lanes, and `LineChart` for metrics with thresholds.
- **Details:** `Stream` for live logs, `TreeTable` for nested rows, and `HexView` for bytes.
- **Relations:** `Matrix` for heat maps, and `Graph` for networks.
- **Ranges and axes:** `Span` is exact to the nanosecond and to 64-bit addresses. `Axis` writes a clock in any zone, elapsed time, positions or addresses.
- **Colours:** `DataColors` gives colours for data that suit the theme.
- **Site:** [every view to try in a browser](https://eleatools.github.io/viewr-ops/), with its options and the code to copy.
