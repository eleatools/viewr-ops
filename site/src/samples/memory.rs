/// Made-up memory, of which every fourth page cannot be read.
pub fn read(i: u64) -> Option<u8> {
    let page = i / 4096;
    (page % 4 != 3).then_some((i.wrapping_mul(i / 7 + page) >> 5) as u8)
}
