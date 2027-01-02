# viewr-ops

[![Version on crates.io](https://img.shields.io/crates/v/viewr-ops)](https://crates.io/crates/viewr-ops) [![Documentation](https://img.shields.io/docsrs/viewr-ops)](https://docs.rs/viewr-ops)

viewr-ops is a set of [egui](https://github.com/emilk/egui) views for tools that monitor and investigate systems: log viewers, monitoring dashboards, security and incident analysis, packet and file inspectors, and debuggers.

It has timelines, metric charts, live logs, sequence diagrams, process trees, diffs, hex views, heat maps and network graphs. They handle millions of events, work together, and are built on [viewr](https://github.com/eleatools/viewr), a set of components for forms, tables, menus and windows.

**[Try every view in your browser](https://eleatools.github.io/viewr-ops/)**: change its options and its theme, and copy the code.

```rust
// An overview of a whole log. Dragging on it chooses the range that the timeline shows.
ActivityBar::new(recorded, counts.len(), |i| counts[i]).axis(Axis::clock()).range(&mut shown).show(ui);
Timeline::new(&lanes).axis(Axis::clock()).range(&mut shown).select(&mut chosen).show(ui);
```

## Views

| View | Shows | For example |
|---|---|---|
| `ActivityBar` | An overview to choose a range on | Events per minute over a day |
| `Timeline` | Events in lanes, also inside each other, with arrows for what led to what | Logins, sessions, processes, the calls of a request |
| `LineChart` | Metrics with thresholds and gaps | CPU load, traffic |
| `Stream` | A live log that follows the newest line and marks what a search found | Messages of services |
| `Sequence` | Messages between participants, in order | The packets of a connection, calls between services |
| `TreeTable` | A table of nested rows, of which one or several can be chosen | A process tree, the fields of a packet |
| `Diff` | What changed between two versions of a text, side by side | A configuration before and after, the output of two hosts |
| `HexView` | Bytes with named regions | A file, memory, a packet |
| `Matrix` | A heat map by row and column | Failed logins by day and hour |
| `Graph` | Nodes and the links between them | Which host talks to which |

Errors and short peaks stay visible at any zoom, also when thousands of events share a pixel.

## Getting started

An app needs viewr-ops, viewr and [eframe](https://crates.io/crates/eframe), which opens the window:

```toml
[dependencies]
eframe = "0.38"
viewr = "0.2"
viewr-ops = "0.2"
```

- **Your app keeps the data.** A view takes a count and a function that returns the item at an index. It only draws: collecting and parsing are up to your app.
- **Your app keeps the range and the selection.** Views that are given the same ones move together and show the same choice.
- **Your app fills the menus.** Every view opens them on a right-click, and says which item they are for.
- **Everything has a default that your app can change:** `sizes`, the `color` and `tooltip` of an item, how an axis writes dates, and with `controls` what the mouse and the keys do.
- **An `Axis` says what values are:** a clock, elapsed time, positions or addresses. They are whole numbers, exact to the nanosecond and to the last 64-bit address.

## Built on viewr

The theme of your app is that of the views too: its style, palette, accent, density, fonts and text size, and light or dark like the system. Set it once, with viewr:

```rust
let light = Theme::new(Style::SOFT, Palette::TEAL_LIGHT);
let dark = Theme::new(Style::SOFT, Palette::TEAL_DARK);
viewr::follow_system(ctx, light, dark);
```

Everything else in viewr works beside the views: put them in a `Card` or a `Split`, and add its buttons, forms, menus and dialogs. Its `DataColors` gives colours for series and amounts that suit the theme.

## Large data

Text, bytes and cells are read only where they are on the screen, so a million items take a few milliseconds a frame. For a `Timeline`, your app prepares `Events` once and keeps them beside its data. `Extremes` does the same for very long lines in a `LineChart`. Both can be added to as data comes in. A `Graph` suits a few thousand nodes.

## Live data

Set the range in every frame to follow the newest data, and stop when the user chooses another:

```rust
if live {
    shown = Some(Span::new(now - FIVE_MINUTES, now));
}
let bar = ActivityBar::new(recorded, counts.len(), |i| counts[i]).axis(Axis::clock()).range(&mut shown).show(ui);
if bar.changed() {
    live = false;
}
```

With `Timeline` and `LineChart`, check `moved` instead. `Stream` follows by itself.

## Time zones

`Axis::clock()` takes nanoseconds since 1970 in UTC, and writes times in UTC. For another zone, `offset` gives its distance from UTC at a moment, which any time library can answer, so changes to and from daylight saving are right. The view shows the zone.

## Examples

    cargo run --example investigation

- [`hello`](examples/hello.rs): the smallest app.
- [`investigation`](examples/investigation.rs): a security investigation, from failed logins to the hosts involved and what was changed on them.
- [`metrics`](examples/metrics.rs): a monitoring dashboard with load, processes and messages.
- [`packets`](examples/packets.rs): a packet inspector with fields and bytes.
- [`activity`](examples/activity.rs): `ActivityBar` over live events, a clock change and memory, and the data colours in every palette.

All of their data is made up.

## Platforms

Windows, macOS, Linux and the web, with Rust 1.96 or newer. It depends on viewr and on [viewr-kit](https://github.com/eleatools/viewr-kit), the parts that the views are made of, which you can also build your own with. The `fonts` feature of viewr, which bundles typefaces, is left for your app to choose; depending on `viewr` as above turns it on.

## Licence

[MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), whichever you prefer.
