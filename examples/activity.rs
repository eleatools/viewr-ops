//! The activity bar over live events, over a night when the clocks change and over memory, and the colours for data in every palette.
//!
//!     cargo run --example activity

use eframe::egui::{self, Rect, Sense, pos2, vec2};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use viewr::{Card, DataColors, Dropdown, Page, Palette, Style, Switch, Theme, install};
use viewr_ops::{ActivityBar, Axis, Span};

const SECOND: i128 = 1_000_000_000;
const MINUTE: i128 = 60 * SECOND;
const HOUR: i128 = 60 * MINUTE;

/// The live bar covers an hour, in bars of ten seconds, and follows the last five minutes.
const BAR: i128 = 10 * SECOND;
const BARS: usize = 360;
const FOLLOWED: i128 = 5 * MINUTE;

/// 2026-10-25 01:00 UTC, when clocks in most of Europe went from 03:00 back to 02:00.
const CLOCKS_CHANGE: i128 = 1_792_890_000 * SECOND;
const SUMMER: i32 = 2 * 3600;
const WINTER: i32 = 3600;

/// The size of a sample of a colour, and the steps that heat is shown in.
const SAMPLE: egui::Vec2 = vec2(26.0, 22.0);
const HEAT_STEPS: usize = 12;

struct App {
    style: Style,
    palette: Palette,
    /// Whether the range follows the newest events.
    live: bool,
    recent: Option<Span>,
    night: Option<Span>,
    memory: Option<Span>,
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        Page::new().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                self.looks(ui);
                self.live(ui);
                self.night(ui);
                self.memory(ui);
                colors(ui);
            });
        });
    }
}

impl App {
    fn looks(&mut self, ui: &mut egui::Ui) {
        let before = (self.style.clone(), self.palette.clone());
        ui.horizontal(|ui| {
            Dropdown::new(&mut self.style, &Style::ALL, |s| s.name.to_string()).width(160.0).show(ui);
            Dropdown::new(&mut self.palette, &Palette::ALL, |p| p.name.to_string()).width(160.0).show(ui);
        });
        if before != (self.style.clone(), self.palette.clone()) {
            install(ui.ctx(), Theme::new(self.style.clone(), self.palette.clone()));
        }
    }

    /// The app sets the range in every frame while it follows, and stops when the user chooses another.
    fn live(&mut self, ui: &mut egui::Ui) {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos() as i128);
        // The bars stay in place until the next one begins.
        let end = (now.div_euclid(BAR) + 1) * BAR;
        let whole = Span::new(end - BARS as i128 * BAR, end);
        let counts: Vec<u32> = (0..BARS as i128).map(|i| events(whole.start() / BAR + i)).collect();
        if self.live {
            self.recent = Some(Span::new(now - FOLLOWED, now));
        }

        Card::new("The last hour").show(ui, |ui| {
            Switch::new(&mut self.live, "Follow the last 5 minutes").show(ui);
            let bar = ActivityBar::new(whole, counts.len(), |i| counts[i])
                .axis(Axis::clock())
                .range(&mut self.recent)
                .text(|i| format!("{} events", counts[i]))
                .name("Events")
                .show(ui);
            if bar.changed() {
                self.live = false;
            }
            // Whatever else the app shows can go by the same range.
            let shown = self.recent.unwrap_or(whole);
            let inside = (0..BARS).filter(|i| shown.contains(whole.start() + *i as i128 * BAR));
            ui.label(format!("{} events in this range", inside.map(|i| counts[i]).sum::<u32>()));
        });
        ui.request_repaint_after(Duration::from_secs(1));
    }

    fn night(&mut self, ui: &mut egui::Ui) {
        let whole = Span::new(CLOCKS_CHANGE - 5 * HOUR, CLOCKS_CHANGE + 5 * HOUR);
        let offset = |moment| if moment < CLOCKS_CHANGE { SUMMER } else { WINTER };
        Card::new("The night when 02:00 came twice").show(ui, |ui| {
            ActivityBar::new(whole, 120, |i| events(i as i128)).axis(Axis::clock().offset(offset)).range(&mut self.night).show(ui);
        });
    }

    fn memory(&mut self, ui: &mut egui::Ui) {
        Card::new("The last 64 KiB of a 64-bit address space").show(ui, |ui| {
            let whole = Span::from(u64::MAX - 0xffff..=u64::MAX);
            // Pages that are in use, and how much of each.
            let used = |i: usize| if i % 23 < 14 { 40 + events(i as i128) % 60 } else { 0 };
            ActivityBar::new(whole, 256, used)
                .axis(Axis::addresses())
                .range(&mut self.memory)
                .text(|i| format!("{} % in use", used(i)))
                .show(ui);
        });
    }
}

/// The colours of series and of heat, on the panel of each palette.
fn colors(ui: &mut egui::Ui) {
    Card::new("Colours for data").show(ui, |ui| {
        for palette in Palette::ALL {
            let colors = DataColors::new(&Theme::default().palette(palette.clone()));
            let series = (0..DataColors::SERIES).map(|i| colors.series(i));
            let heat = (0..HEAT_STEPS).map(|i| colors.heat(i as f32 / (HEAT_STEPS - 1) as f32));
            let count = DataColors::SERIES + 1 + HEAT_STEPS;
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2((count + 1) as f32 * SAMPLE.x, SAMPLE.y + 12.0), Sense::hover());
                ui.painter().rect_filled(rect, 4.0, palette.panel);
                let place = |i: usize| {
                    let left = rect.left() + (i as f32 + 0.5) * SAMPLE.x;
                    Rect::from_min_size(pos2(left, rect.center().y - SAMPLE.y / 2.0), SAMPLE)
                };
                for (i, color) in series.enumerate() {
                    ui.painter().rect_filled(place(i).shrink2(vec2(2.0, 0.0)), 3.0, color);
                }
                for (i, color) in heat.enumerate() {
                    ui.painter().rect_filled(place(DataColors::SERIES + 1 + i), 0.0, color);
                }
                ui.label(palette.name.as_ref());
            });
        }
    });
}

/// Made-up events: a steady number that goes up and down, with a burst now and then.
fn events(i: i128) -> u32 {
    let noise = (i as u32).wrapping_mul(2_654_435_761) >> 24;
    let wave = ((i as f64 / 17.0).sin() * 20.0 + 25.0) as u32;
    wave + noise / 12 + if i.rem_euclid(97) < 3 { 90 } else { 0 }
}

fn main() -> eframe::Result {
    let theme = Theme::new(Style::SOFT, Palette::TEAL_DARK);
    let app = App { style: theme.style.clone(), palette: theme.palette.clone(), live: true, recent: None, night: None, memory: None };
    let run = |cc: &eframe::CreationContext<'_>| {
        install(&cc.egui_ctx, theme);
        Ok(Box::new(app) as Box<dyn eframe::App>)
    };
    let viewport = egui::ViewportBuilder::default().with_inner_size([960.0, 980.0]);
    eframe::run_native("Activity", eframe::NativeOptions { viewport, ..Default::default() }, Box::new(run))
}
