/// Made-up amounts: a steady level with a burst.
pub fn traffic() -> Vec<u32> {
    (0..180).map(|i| 8 + i * 37 % 11 + if (110..122).contains(&i) { 40 } else { 0 }).collect()
}
