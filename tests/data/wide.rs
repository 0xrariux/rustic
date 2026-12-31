fn rotate(x: u128, shift: u32) -> u128 {
    x.rotate_left(shift) ^ (x >> 64)
}
fn main() {
    let mut total = u64::MAX as u128;
    total += 1;
    let x = rotate(total, 64);
    assert!(x == 0 && (total as i128) > 0 && !total < u128::MAX, "wide");
}
