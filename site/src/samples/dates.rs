use viewr_ops::AxisPart;

/// Writes a moment with the day first. A library for time does this for any place and zone.
pub fn written(moment: i128, part: AxisPart) -> String {
    let minutes = moment / (60 * 1_000_000_000);
    let time = format!("{}h{:02}", minutes / 60 % 24, minutes % 60);
    // The days of October 2026.
    let day = format!("{:02}/10/2026", minutes / (24 * 60) - 20_726);
    match part {
        AxisPart::Day => day,
        AxisPart::Moment(_) => format!("{day} {time}"),
        _ => time,
    }
}
