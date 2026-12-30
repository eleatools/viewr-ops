# Changelog

What changes for apps that use viewr-ops, the newest version first. Versions follow [Semantic Versioning](https://semver.org): before 1.0, a new second number (0.1 to 0.2) can need changes in your app, and a new third number does not.

## Unreleased

The first version, for viewr 0.2.2 and Rust 1.96 or newer.

- **Time and positions:** `ActivityBar` shows how much happened when, and lets the user choose a range. `Timeline` shows events in lanes, and `LineChart` shows values with their thresholds.
- **Details:** `Stream` shows lines that keep coming, `TreeTable` rows that are inside each other, and `HexView` bytes.
- **Relations:** `Matrix` shows amounts by row and column, and `Graph` things and the links between them.
- **Ranges and axes:** `Span` holds times to the nanosecond and addresses of 64 bits, and `Axis` writes them as a clock in any zone, as time that has passed, as positions or as addresses.
- **Colours:** `DataColors` works out colours for data from the theme.
