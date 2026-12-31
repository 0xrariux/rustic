fn flip(t: (u8, (bool, [u64; 2]))) -> ((bool, [u64; 2]), u8) {
    (t.1, t.0)
}
fn main() {
    let a = (2u8, (false, [37u64, 40]));
    let mut b = flip(a);
    b.0 .0 = true;
    let (pair, n) = b;
    assert!(pair.0 && !a.1 .0 && pair.1[1] + n as u64 == 42, "copy");
}
