#[derive(Clone)]
pub struct Process {
    pub id: u32,
    pub parent: u32,
    pub depth: usize,
    pub name: &'static str,
    pub cpu: f64,
    pub megabytes: u32,
}

/// Made-up processes, each followed by those it started.
pub fn processes() -> Vec<Process> {
    let list = [
        (1, 0, 0, "init", 0.3, 12),
        (210, 1, 1, "web", 0.4, 84),
        (211, 210, 2, "web worker 1", 11.2, 312),
        (212, 210, 2, "web worker 2", 8.7, 298),
        (300, 1, 1, "database", 6.6, 1480),
        (301, 300, 2, "checkpointer", 1.3, 96),
        (303, 300, 2, "connection from web", 10.4, 220),
        (400, 1, 1, "scheduler", 0.1, 58),
        (431, 400, 2, "report builder", 17.9, 640),
        (432, 431, 3, "compressor", 4.2, 38),
    ];
    let process = |(id, parent, depth, name, cpu, megabytes)| Process { id, parent, depth, name, cpu, megabytes };
    list.into_iter().map(process).collect()
}
