// Zero denotes an invalid reading. Positive values are accumulated without truncation.
fn summarize(window: &[u64]) -> (u128, usize) {
    let mut total = 0u128;
    let mut count = 0usize;
    let mut i = 0usize;
    while i < window.len() {
        let reading = window[i];
        if reading != 0 {
            total += reading as u128;
            count += 1;
        }
        i += 1;
    }
    (total, count)
}

fn measure(samples: [u64; 5], lo: usize, hi: usize) -> (u128, usize) {
    summarize(&samples[lo..hi])
}

fn main() {
    let a = [0u64, u64::MAX, 8, 0, 4];
    let (sum, n) = measure(a, 0, 5);
    assert!(sum == (u64::MAX as u128) + 12 && n == 3, "total");
    let empty = measure(a, 5, 5);
    assert!(empty.0 == 0 && empty.1 == 0, "empty");
    let missing = measure(a, 0, 1);
    assert!(missing.0 == 0 && missing.1 == 0, "missing");
}
