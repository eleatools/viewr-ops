use super::{Demo, constant, field, graph::GraphDemo, line_chart::LineChartDemo, matrix::MatrixDemo};
use crate::code::{Chain, function, with};
use viewr::{
    Density, Dropdown, Fonts, Palette, Slider, Style, Switch, Theme,
    egui::{Color32, Context, Ui},
    follow_system, install, theme,
};

/// The theme of the whole page, which is a page of its own too.
pub struct Look {
    pub style: Style,
    pub palette: Palette,
    pub compact: bool,
    /// Light or dark like the system, in place of what the palette is.
    system: bool,
    accent: Option<Color32>,
    corner: Option<f32>,
    fonts: Fonts,
    text_size: f32,
    /// What stands beside the options to show the theme: views with many colours for data.
    samples: [Box<dyn Demo>; 3],
}

impl Default for Look {
    fn default() -> Self {
        let Theme { style, palette, fonts, text_size, .. } = Theme::default();
        let samples: [Box<dyn Demo>; 3] =
            [Box::new(LineChartDemo::default()), Box::new(MatrixDemo::default()), Box::new(GraphDemo::default())];
        Self { style, palette, compact: false, system: false, accent: None, corner: None, fonts, text_size, samples }
    }
}

impl Look {
    /// Has the app look like this, unless it does.
    pub fn install(&self, ctx: &Context, installed: &mut Option<[Theme; 2]>) {
        let wanted = self.palettes().map(|palette| self.build(palette).0);
        if installed.as_ref() != Some(&wanted) {
            let [light, dark] = wanted.clone();
            if self.system {
                follow_system(ctx, light, dark)
            } else {
                install(ctx, light)
            }
            *installed = Some(wanted);
        }
    }

    /// The palette for when the system is light, and the one for when it is dark.
    fn palettes(&self) -> [Palette; 2] {
        let family = |palette: &Palette| palette.name.split(' ').next().map(String::from);
        [false, true].map(|dark| {
            let same = |p: &Palette| self.system && p.dark == dark && family(p) == family(&self.palette);
            Palette::ALL.into_iter().find(same).unwrap_or_else(|| self.palette.clone())
        })
    }

    fn build(&self, palette: Palette) -> (Theme, Chain) {
        let style = self.style.clone().with(|s| s.corner = self.corner.unwrap_or(s.corner));
        let mut shape = constant("Style", &self.style.name);
        if let Some(corner) = self.corner {
            shape += &format!(".with(|s| s.corner = {corner:?})");
        }
        let start = format!("Theme::new({shape}, {})", constant("Palette", &palette.name));
        let accent = self.accent.unwrap_or(palette.accent);
        let (mut theme, mut code) = (Theme::new(style, palette), Chain::new(start));
        let accent_code = format!("Color32::from_rgb({}, {}, {})", accent.r(), accent.g(), accent.b());
        let fonts = if self.fonts == Fonts::EGUI { "Fonts::EGUI" } else { "Fonts::atkinson()" };
        let usual = Theme::default();
        with!(theme, code;
            self.accent.is_some() => accent(accent => accent_code);
            self.compact => density(Density::Compact => "Density::Compact");
            self.fonts != usual.fonts => fonts(self.fonts.clone() => fonts);
            self.text_size != usual.text_size => text_size(self.text_size);
        );
        (theme, code)
    }
}

impl Demo for Look {
    fn show(&mut self, ui: &mut Ui) -> String {
        for sample in &mut self.samples {
            sample.show(ui);
            ui.add_space(theme(ui).gap());
        }
        let [light, dark] = self.palettes().map(|palette| self.build(palette).1);
        let mut body = String::from("    // Once, at start, and again whenever it changes.\n");
        if self.system {
            body += &light.statement(4, "let light = ", "", ";");
            body += &dark.statement(4, "let dark = ", "", ";");
            body += "    viewr::follow_system(ctx, light, dark);\n";
        } else {
            body += &light.statement(4, "let theme = ", "", ";");
            body += "    viewr::install(ctx, theme);\n";
        }
        function("", "set_theme", &["ctx: &egui::Context"], &body)
    }

    fn options(&mut self, ui: &mut Ui) {
        field(ui, "Style", |ui| Dropdown::new(&mut self.style, &Style::ALL, |s| s.name.to_string()).show(ui));
        field(ui, "Palette", |ui| Dropdown::new(&mut self.palette, &Palette::ALL, |p| p.name.to_string()).show(ui));
        Switch::new(&mut self.system, "Light or dark like the system").show(ui);
        ui.horizontal(|ui| {
            let mut own = self.accent.is_some();
            if Switch::new(&mut own, "Its own accent").show(ui).changed() {
                self.accent = own.then_some(self.palette.accent);
            }
            if let Some(accent) = &mut self.accent {
                let mut rgb = [accent.r(), accent.g(), accent.b()];
                if ui.color_edit_button_srgb(&mut rgb).changed() {
                    *accent = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                }
            }
        });
        let mut own = self.corner.is_some();
        if Switch::new(&mut own, "Its own corners").show(ui).changed() {
            self.corner = own.then_some(self.style.corner);
        }
        if let Some(corner) = &mut self.corner {
            Slider::new(corner, 0.0..=20.0).step(1.0).show(ui);
        }
        Switch::new(&mut self.compact, "Compact").show(ui);
        let fonts = [Fonts::plex(), Fonts::atkinson(), Fonts::EGUI];
        field(ui, "Fonts", |ui| Dropdown::new(&mut self.fonts, &fonts, |f| f.name.to_string()).show(ui));
        field(ui, "Text size", |ui| Slider::new(&mut self.text_size, 11.0..=18.0).step(0.5).show(ui));
    }
}

#[cfg(test)]
impl Look {
    pub fn all() -> Vec<Self> {
        let mut all = vec![];
        for (i, style) in Style::ALL.into_iter().enumerate() {
            for (j, palette) in Palette::ALL.into_iter().enumerate() {
                let bits = i * Palette::ALL.len() + j;
                let on = |bit: usize| bits >> bit & 1 == 1;
                all.push(Self {
                    style: style.clone(),
                    palette,
                    compact: on(0),
                    system: j % 3 == 0,
                    accent: on(1).then_some(Color32::from_rgb(1, 2, 3)),
                    corner: on(2).then_some(7.0),
                    fonts: [Fonts::plex(), Fonts::atkinson(), Fonts::EGUI][bits % 3].clone(),
                    text_size: if on(3) { 15.0 } else { Theme::default().text_size },
                    ..Self::default()
                });
            }
        }
        all
    }
}
