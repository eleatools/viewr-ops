use super::processes::Process;
use viewr::Sort;

/// Sorts the processes, and keeps each before those it started.
pub fn sort_tree(processes: &mut Vec<Process>, sort: Sort) {
    fn below(all: &[Process], parent: u32, sort: Sort, sorted: &mut Vec<Process>) {
        let mut children: Vec<&Process> = all.iter().filter(|p| p.parent == parent).collect();
        children.sort_by(|a, b| {
            sort.order(match sort.column {
                0 => a.name.cmp(b.name),
                1 => a.cpu.total_cmp(&b.cpu),
                _ => a.megabytes.cmp(&b.megabytes),
            })
        });
        for child in children {
            sorted.push(child.clone());
            below(all, child.id, sort, sorted);
        }
    }
    let mut sorted = Vec::new();
    below(processes, 0, sort, &mut sorted);
    *processes = sorted;
}
