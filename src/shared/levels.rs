//! Summaries of long lists, so that a part of one can be judged without going through it.

/// A summary of some items, which can be joined with that of others.
pub(crate) trait Fold: Copy {
    /// The summary of no items.
    const NONE: Self;
    fn with(self, other: Self) -> Self;
}

/// How many items one summary is for, on every level.
const WIDE: usize = 16;

/// Summaries of a list in several levels: the first has one for each few items, the next one for each few of those, and so on. The owner
/// of the items gives their summaries as `leaf`.
#[derive(Debug, Clone)]
pub(crate) struct Levels<T> {
    count: usize,
    levels: Vec<Vec<T>>,
}

impl<T> Default for Levels<T> {
    fn default() -> Self {
        Self { count: 0, levels: Vec::new() }
    }
}

impl<T: Fold> Levels<T> {
    pub fn len(&self) -> usize {
        self.count
    }

    /// Adds an item at the end.
    pub fn push(&mut self, item: T) {
        let mut at = self.count;
        self.count += 1;
        for k in 0.. {
            at /= WIDE;
            if k == self.levels.len() {
                let all = if k == 0 { item } else { self.levels[k - 1].iter().fold(T::NONE, |a, b| a.with(*b)) };
                self.levels.push(vec![all]);
                return;
            }
            let level = &mut self.levels[k];
            match level.get_mut(at) {
                Some(summary) => *summary = summary.with(item),
                None => level.push(item),
            }
            if level.len() == 1 {
                return;
            }
        }
    }

    /// Takes away all but the first so many items.
    pub fn truncate(&mut self, count: usize, leaf: impl Fn(usize) -> T) {
        self.count = count.min(self.count);
        let mut below = self.count;
        if below == 0 {
            self.levels.clear();
        }
        for k in 0..self.levels.len() {
            let len = below.div_ceil(WIDE);
            // The last one was for more than there is now.
            let last = ((len - 1) * WIDE..below).map(|i| self.get(k, i, &leaf)).fold(T::NONE, T::with);
            self.levels[k].truncate(len);
            self.levels[k][len - 1] = last;
            if len == 1 {
                return self.levels.truncate(k + 1);
            }
            below = len;
        }
    }

    fn get(&self, level: usize, at: usize, leaf: &impl Fn(usize) -> T) -> T {
        if level == 0 { leaf(at) } else { self.levels[level - 1][at] }
    }

    /// The summary of the items from one place up to another.
    pub fn fold(&self, from: usize, to: usize, leaf: impl Fn(usize) -> T) -> T {
        let (mut a, mut b, mut out) = (from, to.min(self.count), T::NONE);
        for level in 0.. {
            while a < b && !a.is_multiple_of(WIDE) {
                out = out.with(self.get(level, a, &leaf));
                a += 1;
            }
            while a < b && !b.is_multiple_of(WIDE) {
                b -= 1;
                out = out.with(self.get(level, b, &leaf));
            }
            if a >= b {
                break;
            }
            (a, b) = (a / WIDE, b / WIDE);
        }
        out
    }

    /// The first item from one place up to another that `holds`, which must also hold for any summary that includes such an item.
    pub fn first(&self, from: usize, to: usize, leaf: impl Fn(usize) -> T, holds: impl Fn(T) -> bool) -> Option<usize> {
        let (mut at, to, mut level) = (from, to.min(self.count), self.levels.len());
        while at < to {
            // As many items at once as start here.
            let mut wide = WIDE.pow(level as u32);
            while !at.is_multiple_of(wide) {
                level -= 1;
                wide /= WIDE;
            }
            if !holds(self.get(level, at / wide, &leaf)) {
                at += wide;
                level = self.levels.len();
            } else if level == 0 {
                return Some(at);
            } else {
                level -= 1;
            }
        }
        None
    }
}
