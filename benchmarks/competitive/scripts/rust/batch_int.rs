fn run(s:i64) -> i64 {
    let mut x = s;
    let mut i = 0i64;
    while i < 100 { x = (109*x + 89 + i) % 65521; i += 1; }
    x
}

fn batch(a:[i64;256]) -> i64 {
    let mut sum = 0i64;
    let mut i = 0usize;
    while i < 256 { sum += run(a[i]); i += 1; }
    sum
}
