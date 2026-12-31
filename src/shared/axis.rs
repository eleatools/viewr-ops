//! What the values of an axis are: where to mark them, and how to write them.

use super::Span;
use std::rc::Rc;

pub(crate) const MILLISECOND: i128 = 1_000_000;
pub(crate) const SECOND: i128 = 1000 * MILLISECOND;
pub(crate) const MINUTE: i128 = 60 * SECOND;
pub(crate) const HOUR: i128 = 60 * MINUTE;
pub(crate) const DAY: i128 = 24 * HOUR;
const TWO_DAYS: i128 = 2 * DAY;
const WEEK: i128 = 7 * DAY;
/// About how long months and years are, to choose between them. A month is a long one, so that a year has room for all twelve, and so is a
/// year.
const MONTH: i128 = 31 * DAY;
const YEAR: i128 = 366 * DAY;
/// 1970-01-01 was a Thursday, and weeks start on Monday.
const MONDAY: i128 = 4 * DAY;

/// How far apart marks can be from a second up to half a day, and in months.
const TIMES: [i128; 16] = [
    SECOND,
    2 * SECOND,
    5 * SECOND,
    10 * SECOND,
    15 * SECOND,
    30 * SECOND,
    MINUTE,
    2 * MINUTE,
    5 * MINUTE,
    10 * MINUTE,
    15 * MINUTE,
    30 * MINUTE,
    HOUR,
    2 * HOUR,
    3 * HOUR,
    6 * HOUR,
];
const HALF_DAY: i128 = 12 * HOUR;
const MONTHS: [i128; 3] = [1, 3, 6];
/// The number of marks that can be asked for.
const FEWEST: usize = 2;
const MOST: usize = 1000;
/// The digits of a second that its nanoseconds have.
const DIGITS: u32 = 9;
/// The most that a clock can differ from UTC, in seconds. More than that is a mistake.
const FURTHEST_OFFSET: i32 = 24 * 60 * 60;
/// A stretch of time is written with a unit up to a minute, and like a clock from there on.
const UNITS: [(i128, &str); 3] = [(1_000_000, "ms"), (1_000, "µs"), (1, "ns")];

type Write<'a> = Rc<dyn Fn(i128, AxisPart) -> String + 'a>;
type Offset<'a> = Rc<dyn Fn(i128) -> i32 + 'a>;

/// What the values along a view are: a clock, elapsed time, positions or addresses. It decides where marks go and how values are written.
///
/// ```
/// use viewr_ops::Axis;
///
/// let clock = Axis::clock();                       // moments, written in UTC
/// let local = Axis::clock().offset(|_| 2 * 3600);  // the same moments, two hours ahead of UTC
/// let since = Axis::elapsed();                     // time since something began
/// let bytes = Axis::positions();                   // places in a file
/// let memory = Axis::addresses();                  // places written in hexadecimal
/// let pages = Axis::positions().label(|at, _| format!("page {}", at / 4096));
/// ```
#[derive(Clone, Default)]
#[must_use = "an axis does nothing until it is given to a view"]
pub struct Axis<'a> {
    kind: Kind<'a>,
    write: Option<Write<'a>>,
}

#[derive(Clone, Default)]
enum Kind<'a> {
    #[default]
    Positions,
    Addresses,
    Elapsed,
    Clock(Option<Offset<'a>>),
}

/// What an [`Axis`] writes a value for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum AxisPart {
    /// A mark, this far from those beside it.
    Mark(i128),
    /// A value among others that are written this exactly, such as in a column. Its day is said elsewhere.
    Time(i128),
    /// The day that times beside it are of. Only a clock has these, and an empty text shows none.
    Day,
    /// A value on its own, written this exactly.
    Moment(i128),
}

/// A place that is marked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Tick {
    pub at: i128,
    pub label: String,
    /// Whether the label is the date of a day that starts among times of day.
    pub dated: bool,
}

/// How far apart marks are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// This far, counted from the second number.
    Even(i128, i128),
    /// In months of the calendar, 12 to a year.
    Months(i128),
}

impl Step {
    /// About how far that is.
    fn length(self) -> i128 {
        match self {
            Self::Even(by, _) => by,
            Self::Months(months) if months < 12 => months * MONTH,
            Self::Months(months) => (months / 12).saturating_mul(YEAR),
        }
    }
}

impl<'a> Axis<'a> {
    /// Dates and times of day. Values are nanoseconds since 1970-01-01 00:00:00 UTC, below 0 for earlier ones.
    ///
    /// They are written in UTC unless there is an [`offset`](Self::offset), and the view says which it is.
    pub fn clock() -> Self {
        Self { kind: Kind::Clock(None), write: None }
    }
    /// Time since a moment of your choice, such as the start of a recording, in nanoseconds.
    pub fn elapsed() -> Self {
        Self { kind: Kind::Elapsed, write: None }
    }
    /// Places counted from 0, such as those of bytes in a file. This is the default of every view.
    pub fn positions() -> Self {
        Self::default()
    }
    /// Places written in hexadecimal and marked in powers of two, as suits memory.
    pub fn addresses() -> Self {
        Self { kind: Kind::Addresses, write: None }
    }

    /// Writes a [`clock`](Self::clock) in another zone. `offset` is given a moment, in nanoseconds since 1970 in UTC, and returns how many
    /// seconds the zone is ahead of UTC then: 3600 for UTC+1, below 0 to the west.
    ///
    /// It is asked for each moment that is written, so changes to and from daylight saving are right. Any time library can answer. A zone
    /// without daylight saving needs none:
    ///
    /// ```
    /// let india = viewr_ops::Axis::clock().offset(|_moment| 5 * 3600 + 1800);
    /// ```
    ///
    /// The view shows the offset, such as “UTC+1”. Other kinds of axis ignore it.
    pub fn offset(mut self, offset: impl Fn(i128) -> i32 + 'a) -> Self {
        if let Kind::Clock(zone) = &mut self.kind {
            *zone = Some(Rc::new(offset));
        }
        self
    }
    /// Writes values in your own way. `label` is given a value and the distance between those around it, which says how exact to be. The
    /// marks stay where they are, and a clock no longer shows its zone.
    pub fn label(self, label: impl Fn(i128, i128) -> String + 'a) -> Self {
        self.write(move |value, part| match part {
            AxisPart::Mark(exact) | AxisPart::Time(exact) | AxisPart::Moment(exact) => label(value, exact),
            AxisPart::Day => String::new(),
        })
    }
    /// The same, given what each value is written for. With it, dates can be as your users know them, from any time library:
    ///
    /// ```
    /// use viewr_ops::{Axis, AxisPart};
    ///
    /// # fn format(moment: i128, pattern: &str) -> String { String::new() }
    /// let clock = Axis::clock().write(|moment, part| match part {
    ///     AxisPart::Mark(apart) if apart >= 86_400 * 1_000_000_000 => format(moment, "%d/%m/%Y"),
    ///     AxisPart::Mark(_) => format(moment, "%H:%M"),
    ///     AxisPart::Time(_) => format(moment, "%H:%M:%S"),
    ///     AxisPart::Day => format(moment, "%d/%m/%Y"),
    ///     _ => format(moment, "%d/%m/%Y %H:%M:%S"),
    /// });
    /// ```
    ///
    /// Give the axis its [`offset`](Self::offset) as well, so that its marks are on whole hours and days of the zone.
    pub fn write(mut self, write: impl Fn(i128, AxisPart) -> String + 'a) -> Self {
        self.write = Some(Rc::new(write));
        self
    }

    /// The places to mark in a span, at most about this many.
    pub(crate) fn ticks(&self, span: Span, most: usize) -> Vec<Tick> {
        let most = most.clamp(FEWEST, MOST);
        let step = self.step(apart(span, most));
        let places = match step {
            Step::Months(months) => self.months(span, months, most),
            Step::Even(by, from) => self.even(span, by, from, most),
        };
        let times = matches!((&self.kind, &self.write), (Kind::Clock(_), None)) && step.length() < DAY;
        let dated = |at| times && self.local(at).rem_euclid(DAY) == 0;
        places.into_iter().map(|at| Tick { at, label: self.text(at, AxisPart::Mark(step.length())), dated: dated(at) }).collect()
    }

    /// The zone of a clock, and the date its marks begin on when they are times of day and it is not `dated` by one of them.
    pub(crate) fn caption(&self, span: Span, most: usize, dated: bool) -> Option<String> {
        let Kind::Clock(_) = &self.kind else { return None };
        let of_day = self.step(apart(span, most)).length() < DAY;
        if let Some(write) = &self.write {
            return of_day.then(|| write(span.start(), AxisPart::Day)).filter(|day| !day.is_empty());
        }
        let (first, last) = (self.ahead(span.start()), self.ahead(span.end().saturating_sub(1).max(span.start())));
        let zone = if first == last { zone(first) } else { format!("{} → {}", zone(first), zone(last)) };
        let day = self.local(span.start()).div_euclid(DAY);
        Some(if !dated && of_day { format!("{} {zone}", date(day)) } else { zone })
    }

    /// Both ends of a span in full, for what is said about it.
    pub(crate) fn describe(&self, span: Span) -> String {
        // Two digits of its length, but never less than a second for times.
        let exact = tenfold(span.len() / 10);
        match (&self.kind, &self.write) {
            (Kind::Clock(_), None) => {
                let exact = exact.min(SECOND);
                let [(from, from_zone), (to, to_zone)] = [span.start(), span.end()].map(|v| {
                    let v = nearest(v, exact);
                    (self.local(v), self.ahead(v))
                });
                let time = |local: i128| time(local.rem_euclid(DAY), exact);
                let (day, other) = (from.div_euclid(DAY), to.div_euclid(DAY));
                let from_zone = if from_zone == to_zone { String::new() } else { format!(" {}", zone(from_zone)) };
                let other = if day == other { String::new() } else { format!("{} ", date(other)) };
                format!("{} {}{from_zone} – {other}{} {}", date(day), time(from), time(to), zone(to_zone))
            }
            (Kind::Elapsed, None) | (Kind::Elapsed | Kind::Clock(_), Some(_)) => {
                let exact = exact.min(SECOND);
                let text = |at| self.text(nearest(at, exact), AxisPart::Moment(exact));
                format!("{} – {}", text(span.start()), text(span.end()))
            }
            // Of places that are counted, the last one is in it.
            _ => {
                let last = span.end().saturating_sub(1).max(span.start());
                let text = |at| self.text(at, AxisPart::Moment(1));
                if last == span.start() { text(last) } else { format!("{} – {}", text(span.start()), text(last)) }
            }
        }
    }

    /// One value in full, rounded to `exact` for times.
    pub(crate) fn moment(&self, at: i128, exact: i128) -> String {
        match (&self.kind, &self.write) {
            (Kind::Clock(_), None) => format!("{} {} {}", date(self.local(at).div_euclid(DAY)), self.time(at, exact), zone(self.ahead(at))),
            _ => self.value(at, exact, AxisPart::Moment),
        }
    }

    /// The same without the date and the zone of a clock, for where those are said beside it.
    pub(crate) fn time(&self, at: i128, exact: i128) -> String {
        let exact = exact.clamp(1, SECOND);
        match (&self.kind, &self.write) {
            (Kind::Clock(_), None) => time(self.local(nearest(at, exact)).rem_euclid(DAY), exact),
            _ => self.value(at, exact, AxisPart::Time),
        }
    }

    /// A single value for this part, rounded to `exact` for times.
    fn value(&self, at: i128, exact: i128, part: impl Fn(i128) -> AxisPart) -> String {
        let exact = exact.clamp(1, SECOND);
        match self.kind {
            Kind::Clock(_) | Kind::Elapsed => self.text(nearest(at, exact), part(exact)),
            Kind::Positions | Kind::Addresses => self.text(at, part(1)),
        }
    }

    /// The date and the zone of a clock at a moment.
    pub(crate) fn day(&self, at: i128) -> Option<String> {
        self.caption(Span::moment(at), 1, false)
    }

    /// The room to leave around a single value, which says nothing about how much belongs beside it.
    pub(crate) fn around(&self) -> u128 {
        match self.kind {
            Kind::Clock(_) | Kind::Elapsed => SECOND.unsigned_abs(),
            Kind::Positions | Kind::Addresses => 10,
        }
    }

    /// How long a span is, or how many places it has.
    pub(crate) fn length(&self, span: Span) -> String {
        let len = span.len();
        match self.kind {
            Kind::Clock(_) | Kind::Elapsed => {
                let exact = tenfold(len / 10).min(SECOND);
                let unit = exact.unsigned_abs();
                elapsed(len.saturating_add(unit / 2) / unit * unit, exact)
            }
            Kind::Positions | Kind::Addresses => grouped(len),
        }
    }

    /// A value for this part, as the app has it or in our own way.
    fn text(&self, value: i128, part: AxisPart) -> String {
        if let Some(write) = &self.write {
            return write(value, part);
        }
        let step = match part {
            AxisPart::Mark(step) | AxisPart::Time(step) | AxisPart::Moment(step) => step,
            AxisPart::Day => DAY,
        };
        match self.kind {
            Kind::Positions => signed(value, grouped),
            Kind::Addresses => signed(value, |v| format!("0x{v:x}")),
            Kind::Elapsed => signed(value, |v| elapsed(v, step)),
            Kind::Clock(_) => {
                let local = self.local(value);
                let (day, within) = (local.div_euclid(DAY), local.rem_euclid(DAY));
                let (year, month, _) = calendar(day);
                match step {
                    YEAR.. => format!("{year:04}"),
                    MONTH.. => format!("{year:04}-{month:02}"),
                    DAY.. => date(day),
                    // Where a day starts, its date says more than 00:00.
                    _ if within == 0 => date(day),
                    _ => time(within, step),
                }
            }
        }
    }

    /// How far apart to put marks that are to be at least this far from each other.
    fn step(&self, apart: i128) -> Step {
        let even = |by| Step::Even(by, 0);
        // The round number of days or years that is not below this.
        let whole = |unit: i128| round(apart.div_euclid(unit) + i128::from(apart.rem_euclid(unit) > 0));
        match self.kind {
            Kind::Positions => even(round(apart)),
            Kind::Addresses => even(apart.unsigned_abs().next_power_of_two().try_into().unwrap_or(i128::MAX)),
            _ if apart <= SECOND => even(round(apart)),
            _ if apart <= HALF_DAY => even(TIMES.into_iter().find(|t| *t >= apart).unwrap_or(HALF_DAY)),
            Kind::Elapsed => even(whole(DAY).saturating_mul(DAY)),
            Kind::Clock(_) if apart <= TWO_DAYS => even(if apart <= DAY { DAY } else { TWO_DAYS }),
            Kind::Clock(_) if apart <= WEEK => Step::Even(WEEK, MONDAY),
            Kind::Clock(_) => {
                let years = || whole(YEAR).saturating_mul(12);
                Step::Months(MONTHS.into_iter().find(|m| m * MONTH >= apart).unwrap_or_else(years))
            }
        }
    }

    /// Marks as far apart as `by`. Those of a clock are even in its own zone, whatever its offset does on the way.
    fn even(&self, span: Span, by: i128, from: i128, most: usize) -> Vec<i128> {
        let past = |v: i128| self.local(v).saturating_sub(from).rem_euclid(by);
        let mut out = Vec::new();
        let mut at = span.start();
        if past(at) == 0 {
            out.push(at);
        }
        // Each turn goes further, and there are never many more marks than asked for.
        for _ in 0..2 * most {
            let Some(next) = at.checked_add(by - past(at)) else { break };
            if past(next) == 0 {
                at = next;
            } else {
                // The clock was changed on the way, so what it was to show comes earlier or later than that.
                let changed = next.saturating_add(i128::from(self.ahead(at) - self.ahead(next)) * SECOND);
                at = if changed > at && past(changed) == 0 { changed } else { next };
                if past(at) != 0 {
                    continue;
                }
            }
            if at > span.end() {
                break;
            }
            out.push(at);
        }
        out
    }

    /// The starts of months, or of years, in the zone of the clock.
    fn months(&self, span: Span, every: i128, most: usize) -> Vec<i128> {
        let (year, month, _) = calendar(self.local(span.start()).div_euclid(DAY));
        let first = (year * 12 + month - 1).div_euclid(every) * every;
        let start = |month: i128| {
            let local = days_to(month.div_euclid(12), month.rem_euclid(12) + 1).checked_mul(DAY)?;
            // The offset is known for moments, so it is asked for near this one and then at it.
            let near = local.saturating_sub(i128::from(self.ahead(local)) * SECOND);
            Some(local.saturating_sub(i128::from(self.ahead(near)) * SECOND))
        };
        (0..2 * most as i128)
            .map_while(|i| start(first.checked_add(i.checked_mul(every)?)?))
            .take_while(|at| *at <= span.end())
            .filter(|at| *at >= span.start())
            .collect()
    }

    /// How many seconds the clock is ahead of UTC at a moment.
    fn ahead(&self, moment: i128) -> i32 {
        let Kind::Clock(Some(offset)) = &self.kind else { return 0 };
        offset(moment).clamp(-FURTHEST_OFFSET, FURTHEST_OFFSET)
    }

    /// What the clock shows at a moment, counted as if it were UTC. Other values stay as they are.
    fn local(&self, moment: i128) -> i128 {
        moment.saturating_add(i128::from(self.ahead(moment)) * SECOND)
    }
}

/// The least distance between marks, for at most this many of them.
fn apart(span: Span, most: usize) -> i128 {
    i128::try_from(span.len().div_ceil(most.clamp(FEWEST, MOST) as u128)).unwrap_or(i128::MAX).max(1)
}

/// The first of 1, 2, 5, 10, 20, 50 and so on that is not below this.
fn round(apart: i128) -> i128 {
    let mut unit = 1_i128;
    loop {
        for times in [1, 2, 5] {
            match unit.checked_mul(times) {
                Some(step) if step >= apart => return step,
                Some(_) => {}
                None => return i128::MAX,
            }
        }
        let Some(next) = unit.checked_mul(10) else { return i128::MAX };
        unit = next;
    }
}

/// The largest of 1, 10, 100 and so on that is not above this.
fn tenfold(v: u128) -> i128 {
    10_i128.pow(v.max(1).ilog10().min(37))
}

fn nearest(v: i128, step: i128) -> i128 {
    v.saturating_add(step / 2).div_euclid(step).saturating_mul(step)
}

fn signed(v: i128, write: impl Fn(u128) -> String) -> String {
    format!("{}{}", if v < 0 { "-" } else { "" }, write(v.unsigned_abs()))
}

/// A number with a space between its thousands.
pub(crate) fn grouped(v: u128) -> String {
    let digits = v.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(digit);
    }
    out
}

/// A number as it is said: whole, or with as many digits after the point as steps of this size need.
pub(crate) fn number(v: f64, step: f64) -> String {
    /// From here on, and below a step of so many digits, numbers are written with an exponent.
    const LARGE: f64 = 1e15;
    const DIGITS: i32 = 9;
    let digits = if step > 0.0 && step.is_finite() { -(step.log10() + 1e-9).floor() as i32 } else { 0 };
    if !v.is_finite() || v.abs() >= LARGE || digits > DIGITS {
        return format!("{v:.3e}");
    }
    let digits = digits.max(0) as usize;
    let text = format!("{:.digits$}", v.abs());
    let (whole, fraction) = text.split_once('.').map_or((text.as_str(), ""), |(w, f)| (w, f));
    let zero = text.chars().all(|c| matches!(c, '0' | '.'));
    let sign = if v < 0.0 && !zero { "-" } else { "" };
    let whole = grouped(whole.parse().unwrap_or(0));
    if fraction.is_empty() { format!("{sign}{whole}") } else { format!("{sign}{whole}.{fraction}") }
}

/// The part of a second after the point, with the digits that such steps need.
fn fraction(nanoseconds: u128, step: i128) -> String {
    let digits = (0..DIGITS).find(|d| step % 10_i128.pow(DIGITS - d) == 0).unwrap_or(DIGITS);
    if digits == 0 {
        return String::new();
    }
    format!(".{:0width$}", nanoseconds / 10_u128.pow(DIGITS - digits), width = digits as usize)
}

/// A time of day, from the nanoseconds since midnight. Seconds are left out where all are 0.
fn time(within: i128, step: i128) -> String {
    let (hours, minutes, seconds) = (within / HOUR, within / MINUTE % 60, within / SECOND % 60);
    if step % MINUTE == 0 {
        return format!("{hours:02}:{minutes:02}");
    }
    format!("{hours:02}:{minutes:02}:{seconds:02}{}", fraction((within % SECOND).unsigned_abs(), step))
}

/// How long something takes: “250 ms”, “2.5 s”, “1:30”, “2:00:00” or “3 d”.
fn elapsed(v: u128, step: i128) -> String {
    let of = |unit: i128| v / unit.unsigned_abs();
    let within = v % SECOND.unsigned_abs();
    if v == 0 {
        "0".to_owned()
    } else if step % DAY == 0 {
        format!("{} d", grouped(of(DAY)))
    } else if of(MINUTE) > 0 {
        let (hours, minutes, seconds) = (of(HOUR), of(MINUTE) % 60, of(SECOND) % 60);
        let fraction = fraction(within, step);
        if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}{fraction}") } else { format!("{minutes}:{seconds:02}{fraction}") }
    } else if of(SECOND) > 0 {
        format!("{}{} s", of(SECOND), fraction(within, step))
    } else {
        let (unit, name) = UNITS.into_iter().find(|(unit, _)| step % unit == 0).unwrap_or(UNITS[2]);
        format!("{} {name}", grouped(of(unit)))
    }
}

/// How a clock differs from UTC, such as “UTC+5:30”.
fn zone(ahead: i32) -> String {
    let (sign, off) = (if ahead < 0 { '-' } else { '+' }, ahead.unsigned_abs());
    match (off / 3600, off / 60 % 60, off % 60) {
        (0, 0, 0) => "UTC".to_owned(),
        (hours, 0, 0) => format!("UTC{sign}{hours}"),
        (hours, minutes, 0) => format!("UTC{sign}{hours}:{minutes:02}"),
        (hours, minutes, seconds) => format!("UTC{sign}{hours}:{minutes:02}:{seconds:02}"),
    }
}

/// The date of a day counted from the start of 1970, year first, as every country reads it the same way.
fn date(day: i128) -> String {
    let (year, month, day) = calendar(day);
    format!("{year:04}-{month:02}-{day:02}")
}

/// Days in 400 years, after which the calendar repeats, and from the first of March of the year 0 to the start of 1970.
const ERA: i128 = 146_097;
const TO_1970: i128 = 719_468;

/// The year, month and day of a day counted from the start of 1970. Years are counted from March on, so that leap days come last.
fn calendar(day: i128) -> (i128, i128, i128) {
    let day = day + TO_1970;
    let (era, day) = (day.div_euclid(ERA), day.rem_euclid(ERA));
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let (day, month) = (day - (153 * month + 2) / 5 + 1, if month < 10 { month + 3 } else { month - 9 });
    (year + era * 400 + i128::from(month <= 2), month, day)
}

/// The days from the start of 1970 to the first of a month.
fn days_to(year: i128, month: i128) -> i128 {
    let year = year - i128::from(month <= 2);
    let (era, year) = (year.div_euclid(400), year.rem_euclid(400));
    let day = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5;
    era * ERA + year * 365 + year / 4 - year / 100 + day - TO_1970
}
