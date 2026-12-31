fn sum(n: u64) -> u64 {
    let mut i: u64 = 0;
    let mut acc: u64 = 0;
    while i < n {
        acc += i * 3 + 1;
        i += 1;
    }
    acc
}

fn main() {
    assert!(sum(100) == 14950, "sum");
}
