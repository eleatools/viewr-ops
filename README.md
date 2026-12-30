# viewr-ops

viewr-ops is a set of views for [egui](https://github.com/emilk/egui), the Rust GUI library, that show what happened, when, and what was involved. They are drawn in the themes of [viewr](https://github.com/eleatools/viewr), and look at home beside its components.

```rust
// How much happened when. Dragging on it chooses a range, which your app keeps.
let bar = ActivityBar::new(recorded, counts.len(), |i| counts[i])
    .axis(Axis::clock())
    .range(&mut shown)
    .show(ui);
```

## Getting started

An app needs viewr-ops, viewr and [eframe](https://crates.io/crates/eframe), which opens the window:

```toml
[dependencies]
eframe = "0.38"
viewr = "0.2"
viewr-ops = "0.1"
```

- **Your app keeps the data.** A view is given a count and a function that returns what is at a place. It only draws: it does not collect, read or work out anything.
- **Ranges are whole numbers,** exact to the nanosecond and to the last address of 64 bits. An `Axis` says what they are: a clock, time that has passed, positions or addresses.
- **Your app keeps the range that is shown,** and can set it at any time. The response tells when the user changed it.

## Views

- **`ActivityBar`**: how much happened when, as a thin strip to choose a range on.
- **`Timeline`**: events in lanes, as bars and marks, with arrows for what led to what. Events that share a pixel are drawn as one mark in the colour of the most serious.
- **`LineChart`**: values over time, with thresholds and gaps. A short peak is seen however far out you zoom.
- **`Stream`**: lines that keep coming, such as those of a log. It follows the newest until the user looks at something else.
- **`TreeTable`**: a table whose rows are inside each other, such as processes under those that started them.
- **`HexView`**: the bytes of a file, of memory or of a packet, with named regions.
- **`Matrix`**: how much there is for each row and column, as colours, such as failed logins by day and hour.
- **`Graph`**: things and the links between them, such as which host talks to which.

Each works on its own. To make some of them move together, give them the same range, and to show the same choice in several, give them the same selection.

`DataColors` gives colours that tell sets of data apart, or that show how much there is of something. They come from the theme and stand out in dark and light palettes.

## Much data

Views ask only for what is on the screen. Two need some preparation for that, which your app does once and keeps beside its data: `Events` for the lanes of a `Timeline`, and `Extremes` for a `LineChart` with very long lines. Both can be added to while data comes in.

## Times and zones

`Axis::clock()` takes nanoseconds since the start of 1970 in UTC, and writes them in UTC. For another zone, your app says how many seconds it is ahead of UTC at a moment, which any time library can answer. That way the hour is right on both sides of a change to daylight saving. The view shows which zone it is in.

## Data that keeps coming

To follow the newest data, set the range in every frame, and stop when the user chooses another:

```rust
if live {
    shown = Some(Span::new(now - FIVE_MINUTES, now));
}
let bar = ActivityBar::new(recorded, counts.len(), |i| counts[i]).axis(Axis::clock()).range(&mut shown).show(ui);
if bar.changed() {
    live = false;
}
```

`Timeline` and `LineChart` say `moved` in their response for the same purpose. `Stream` follows by itself.

## Examples

    cargo run --example metrics

- [`metrics`](examples/metrics.rs): a live system, with charts of its load, its processes and what its services say.
- [`investigation`](examples/investigation.rs): what happened in a week in which someone guessed a password.
- [`packets`](examples/packets.rs): a list of packets, the parts of the chosen one, and its bytes.
- [`activity`](examples/activity.rs): the bar over live events, over a night when the clocks change and over memory, and the colours for data in every palette.

All of their data is made up.

## Where it runs

viewr-ops needs only viewr and draws only through egui, so it goes where they go: Windows, macOS, Linux and the web. It builds with Rust 1.96 or newer.

It leaves out viewr's `fonts` feature, which bundles typefaces, so that your app decides. An app that depends on `viewr` as above has it on.

## Licence

viewr-ops is under the [MIT](LICENSE-MIT) or the [Apache 2.0](LICENSE-APACHE) licence, whichever you prefer.
