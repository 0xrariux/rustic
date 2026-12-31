// Zero denotes an invalid reading. Positive values are accumulated without truncation.
fn summarize(window: &[u64]) -> (u64, usize) {
    let mut total = 0u64;
    let mut count = 0usize;
    let mut i = 0usize;
    while i < window.len() {
        let reading = window[i];
        if reading != 0 {
            total += reading as u64;
            count += 1;
        }
        i += 1;
    }
    (total, count)
}

fn run(xs:[u64;256], n:usize) -> (u64,usize) { summarize(&xs[0..n]) }
