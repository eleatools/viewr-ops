//! A stretch of time or of positions.

use std::ops::{Range, RangeInclusive};

/// From one value up to another, which is not in it itself.
///
/// The values are whole numbers: nanoseconds for times, or positions such as those of bytes in a file or in memory. They have 128
/// bits, so that neither a moment to the nanosecond nor the last address of 64 bits is ever rounded.
///
/// ```
/// use viewr_ops::Span;
///
/// let minute = Span::new(0, 60_000_000_000);
/// let file = Span::from(0..4096_u64);
/// // Up to and including the last address, which a range of `u64` could not go past.
/// let memory = Span::from(0..=u64::MAX);
/// assert_eq!(memory.len(), 1 << 64);
/// ```
///
/// An app keeps the range that its views show as an `Option<Span>`, in which `None` is everything there is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Span {
    start: i128,
    end: i128,
}

impl Span {
    /// From `start` up to `end`. The two are swapped when they are the wrong way round.
    pub fn new(start: i128, end: i128) -> Self {
        Self { start: start.min(end), end: start.max(end) }
    }
    /// A single moment or place, at which it both starts and ends.
    pub fn moment(at: i128) -> Self {
        Self { start: at, end: at }
    }
    /// The first value.
    pub fn start(self) -> i128 {
        self.start
    }
    /// The first value after it.
    pub fn end(self) -> i128 {
        self.end
    }
    /// How many values there are from the start to the end.
    pub fn len(self) -> u128 {
        self.start.abs_diff(self.end)
    }
    /// Whether it starts where it ends.
    pub fn is_empty(self) -> bool {
        self.start == self.end
    }
    /// Whether this value is in it.
    pub fn contains(self, value: i128) -> bool {
        (self.start..self.end).contains(&value)
    }
    /// Whether all of `other` is in it.
    pub(crate) fn covers(self, other: Self) -> bool {
        self.start <= other.start && other.end <= self.end
    }
}

impl<T: Into<i128>> From<Range<T>> for Span {
    fn from(range: Range<T>) -> Self {
        Self::new(range.start.into(), range.end.into())
    }
}

impl<T: Into<i128> + Copy> From<RangeInclusive<T>> for Span {
    fn from(range: RangeInclusive<T>) -> Self {
        Self::new((*range.start()).into(), (*range.end()).into().saturating_add(1))
    }
}
