# Changelog

What changes for apps that use viewr-ops, the newest version first. Versions follow [Semantic Versioning](https://semver.org): before 1.0, a new second number (0.1 to 0.2) can need changes in your app, and a new third number does not.

## Unreleased

The keys that an app gives a `TreeTable` now have to be `Hash` and `Debug` too. Numbers and texts are, and other types can derive them. Nothing else needs changes.

- **Menus:** `Stream`, `Timeline` and `Graph` have `menu`, which opens when an item is clicked with the secondary button. Your app fills it, and is given the key of the item.
- **Searching:** `Stream` has `highlight`, which marks parts of a line, such as what a search found.
- **Choosing several rows:** `TreeTable` has `select_many`, with Shift, Ctrl and Ctrl+A.
- **Rows that move:** in a `TreeTable`, an open menu or a field in a cell stays with its row when others come before it.
- **Density:** every view takes less room in a compact theme. Before, only `TreeTable` did.
- **Style:** the rows of `Stream` and `HexView` have the stripes or lines of the style, `Stream` shows a status with the symbols of viewr, and its button to the newest line is one of viewr's.
- **Scroll bars:** they look like those of egui, and follow `spacing.scroll` in its style.
- **Fixed:** a view that was scrolled out of sight could make components after it lose what they keep, such as the keyboard.
- **Fixed:** the Tab key no longer stops at scroll bars, and those of a very narrow `Matrix` no longer get in each other's way.
- **viewr:** 0.2.4 or newer, which can be light or dark like the system. The views follow.

## 0.1.0 (2026-12-31)

The first version, for viewr 0.2.2 and Rust 1.96 or newer.

- **Time:** `ActivityBar` for an overview to choose a range on, `Timeline` for events in lanes, and `LineChart` for metrics with thresholds.
- **Details:** `Stream` for live logs, `TreeTable` for nested rows, and `HexView` for bytes.
- **Relations:** `Matrix` for heat maps, and `Graph` for networks.
- **Ranges and axes:** `Span` is exact to the nanosecond and to 64-bit addresses. `Axis` writes a clock in any zone, elapsed time, positions or addresses.
- **Colours:** `DataColors` gives colours for data that suit the theme.
- **Site:** [every view to try in a browser](https://eleatools.github.io/viewr-ops/), with its options and the code to copy.
