fn step(values: &mut [u64]) {
    let mut i: usize = 0;
    while i < values.len() {
        values[i] += 1;
        i += 1;
    }
}
fn window(values: &[u64], start: usize) -> &[u64] {
    &values[start..]
}
fn main() {
    let mut data = [1u64, 2, 3, 4, 5, 6];
    step(&mut data[1..6]);
    let tail = window(&data, 2);
    assert!(tail.len() == 4 && tail[0] == 4 && tail[3] == 7, "slice");
}
