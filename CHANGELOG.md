# Changelog

What changes for apps that use viewr-ops, the newest version first. Versions follow [Semantic Versioning](https://semver.org): before 1.0, a new second number (0.1 to 0.2) can need changes in your app, and a new third number does not.

## Unreleased

Apps made for 0.1.0 need no changes.

- **viewr:** 0.2.3 or newer, which can be light or dark like the system. The views follow.

## 0.1.0 (2026-12-31)

The first version, for viewr 0.2.2 and Rust 1.96 or newer.

- **Time:** `ActivityBar` for an overview to choose a range on, `Timeline` for events in lanes, and `LineChart` for metrics with thresholds.
- **Details:** `Stream` for live logs, `TreeTable` for nested rows, and `HexView` for bytes.
- **Relations:** `Matrix` for heat maps, and `Graph` for networks.
- **Ranges and axes:** `Span` is exact to the nanosecond and to 64-bit addresses. `Axis` writes a clock in any zone, elapsed time, positions or addresses.
- **Colours:** `DataColors` gives colours for data that suit the theme.
- **Site:** [every view to try in a browser](https://eleatools.github.io/viewr-ops/), with its options and the code to copy.
