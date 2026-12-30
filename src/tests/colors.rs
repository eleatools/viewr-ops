use super::*;
use viewr::egui::Color32;

/// How protanopia and deuteranopia change colours, by Machado, Oliveira and Fernandes (2009), on amounts of light.
const BLIND: [[[f32; 3]; 3]; 2] = [
    [[0.152_286, 1.052_583, -0.204_868], [0.114_503, 0.786_281, 0.099_216], [-0.003_882, -0.048_116, 1.051_998]],
    [[0.367_322, 0.860_646, -0.227_968], [0.280_085, 0.672_501, 0.047_413], [-0.011_820, 0.042_940, 0.968_881]],
];
/// The least distances between neighbours in Oklab: to everyone, and to the colour-blind.
const APART: f32 = 0.15;
const APART_BLIND: f32 = 0.08;

fn distance(a: Color32, b: Color32) -> f32 {
    let (a, b) = (oklab(a), oklab(b));
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}

fn seen(c: Color32, by: &[[f32; 3]; 3]) -> Color32 {
    let light = [c.r(), c.g(), c.b()].map(|v| {
        let v = f32::from(v) / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    });
    let [r, g, b] = by.map(|row| {
        let v = row.iter().zip(light).map(|(m, v)| m * v).sum::<f32>().clamp(0.0, 1.0);
        let v = if v <= 0.003_130_8 { 12.92 * v } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
        (v * 255.0).round() as u8
    });
    Color32::from_rgb(r, g, b)
}

/// The built-in palettes, and some that an app could make.
fn palettes() -> Vec<Palette> {
    let own = [(0x00, 0xff, 0xff), (0xff, 0x00, 0xff), (0x30, 0xe0, 0x60), (0xe0, 0x20, 0x20)]
        .map(|(bg, text, accent)| Palette::new("Own", Color32::from_gray(bg), Color32::from_gray(text), Color32::from_rgb(accent, 0, 90)));
    Palette::ALL.into_iter().chain(own).collect()
}

#[test]
fn series_stand_out_from_every_background_and_from_their_neighbours() {
    let mut wrong = Vec::new();
    for palette in palettes() {
        let colors = DataColors::new(&Theme::default().palette(palette.clone()));
        let series: Vec<_> = (0..DataColors::SERIES).map(|i| colors.series(i)).collect();
        for (i, color) in series.iter().enumerate() {
            for back in [palette.bg, palette.panel, palette.raised] {
                let found = contrast(*color, back);
                if found < 3.0 {
                    wrong.push(format!("{} {i}: contrast {found:.2}", palette.name));
                }
            }
            // The last and the first are neighbours too, as the order can start anywhere.
            let next = series[(i + 1) % series.len()];
            let (all, blind) =
                (distance(*color, next), BLIND.map(|by| distance(seen(*color, &by), seen(next, &by))).into_iter().fold(1.0, f32::min));
            if all < APART || blind < APART_BLIND {
                wrong.push(format!("{} {i} to the next: {all:.3}, blind {blind:.3} {color:?} {next:?}", palette.name));
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn the_colours_follow_the_theme() {
    let of = |palette: Palette| DataColors::new(&Theme::default().palette(palette));
    assert_ne!(of(Palette::TEAL_DARK).series(0), of(Palette::BRICK_DARK).series(0));
    assert_ne!(of(Palette::TEAL_DARK).series(0), of(Palette::TEAL_LIGHT).series(0));
    let colors = of(Palette::TEAL_DARK);
    assert_eq!(colors.series(1), colors.series(1 + DataColors::SERIES));
    colors.series(usize::MAX);
}

#[test]
fn more_heat_always_stands_out_more() {
    for palette in palettes() {
        let colors = DataColors::new(&Theme::default().palette(palette.clone()));
        let light = |t: f32| oklab(colors.heat(t))[0];
        let steps: Vec<_> = (0..=10).map(|i| light(i as f32 / 10.0)).collect();
        assert!(steps.windows(2).all(|s| if palette.dark { s[1] > s[0] } else { s[1] < s[0] }), "{} {steps:?}", palette.name);
        assert!((steps[10] - steps[0]).abs() > 0.3, "{} {steps:?}", palette.name);
        assert_eq!((colors.heat(-1.0), colors.heat(9.0), colors.heat(f32::NAN)), (colors.heat(0.0), colors.heat(1.0), colors.heat(0.0)));
    }
}
