use super::{ACCENT, Changes, Demo, Height, Own, TOOLTIPS, WALKS, WALKS_CODE, walks};
use crate::{
    code::{Chain, function, with},
    samples::failures::{DAYS, failures},
};
use viewr::{MenuItem, Status, Switch, egui::Ui, notify};
use viewr_ops::Matrix;

const MENU: &str = "|ui, (day, hour)| {
            if MenuItem::new(\"Copy\").show(ui).clicked() {
                ui.ctx().copy_text(format!(\"{}, {hour:02}:00\", DAYS[*day]));
            }
        }";

#[derive(Clone)]
pub struct MatrixDemo {
    failures: Vec<[u32; 24]>,
    names: bool,
    selects: bool,
    chosen: Option<(usize, usize)>,
    between: bool,
    height: Height,
    menu: bool,
    changes: Changes,
    own: Own,
}

impl Default for MatrixDemo {
    fn default() -> Self {
        Self {
            failures: failures(),
            names: true,
            selects: true,
            chosen: None,
            between: false,
            height: Height { on: false, points: 160.0 },
            menu: true,
            changes: Changes::default(),
            own: Own::default(),
        }
    }
}

impl Demo for MatrixDemo {
    fn show(&mut self, ui: &mut Ui) -> String {
        let failures = &self.failures;
        let mut matrix = Matrix::new(failures.len(), 24, |day, hour| failures[day][hour]);
        let mut code = Chain::new("Matrix::new(failures.len(), 24, |day, hour| failures[day][hour])");
        with!(matrix, code;
            self.names => rows(|day| DAYS[day] => "|day| DAYS[day]");
            self.names => columns(|hour| format!("{hour:02}") => "|hour| format!(\"{hour:02}\")");
            self.between => between(0.0, 50.0);
            self.selects => select(&mut self.chosen => "chosen");
            self.height.on => height(self.height.points);
            self.menu => menu(|ui, (day, hour)| {
                if MenuItem::new("Copy").show(ui).clicked() {
                    ui.ctx().copy_text(format!("{}, {hour:02}:00", DAYS[*day]));
                }
            } => MENU);
            self.changes.sizes => sizes(|s| (s.cell_height, s.gap) = (34.0, 6.0) => "|s| (s.cell_height, s.gap) = (34.0, 6.0)");
            self.changes.colors => color(|failures| (failures >= 30.0).then_some(ACCENT) => "|failures| (failures >= 30.0).then_some(Color32::from_rgb(214, 112, 48))");
            self.changes.tooltips => tooltip(|day, hour| format!("{} at {hour}: {}", DAYS[day], failures[day][hour]) => "|day, hour| format!(\"{} at {hour}: {}\", DAYS[day], failures[day][hour])");
            self.changes.controls => controls(walks => WALKS_CODE);
        );
        own!(matrix, code, self.own);
        if let Some((day, hour)) = matrix.show(ui).opened {
            notify(ui.ctx(), Status::Info, format!("Opened: {}, {hour:02}:00", DAYS[day]));
        }

        let mut parameters = vec!["ui: &mut egui::Ui", "failures: &[[u32; 24]]"];
        let body = if self.selects {
            parameters.push("chosen: &mut Option<(usize, usize)>");
            code.statement(4, "let matrix = ", ".show(ui)", ";")
                + "    if let Some((day, hour)) = matrix.opened {\n        // Double-clicked, or Enter was pressed.\n"
                + "        println!(\"{}, {hour:02}:00\", DAYS[day]);\n    }\n"
        } else {
            code.statement(4, "", ".show(ui)", ";")
        };
        function(&samples!("failures"), "draw", &parameters, &body)
    }

    fn options(&mut self, ui: &mut Ui) {
        Switch::new(&mut self.names, "Names").show(ui);
        Switch::new(&mut self.selects, "Can choose a cell").show(ui);
        Switch::new(&mut self.between, "Strongest colour from 50 on").show(ui);
        Switch::new(&mut self.menu, "A menu on right-click").show(ui);
        self.changes.options(ui, ["Larger cells", "Orange from 30 on", TOOLTIPS, WALKS]);
        self.height.option(ui, 120.0..=400.0);
        self.own.options(ui);
    }
}

#[cfg(test)]
impl MatrixDemo {
    pub fn all() -> Vec<Self> {
        super::each(5, |on| Self {
            names: on(0),
            selects: on(1),
            between: on(2),
            height: Height { on: on(3), points: 160.0 },
            menu: on(4),
            changes: Changes::all(on(4)),
            own: Own::some(on(4)),
            ..Self::default()
        })
    }
}
