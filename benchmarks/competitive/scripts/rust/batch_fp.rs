fn run(mut_x:f64) -> f64 {
    let mut x = mut_x;
    let mut v = 0.0;
    let mut i = 0i64;
    while i < 64 {
        v = 0.875*v + 0.0625*(0.5-x);
        x = x + 0.125*v;
        i += 1;
    }
    x
}

fn batch(a:[f64;256]) -> f64 {
    let mut sum = 0.0;
    let mut i = 0usize;
    while i < 256 { sum += run(a[i]); i += 1; }
    sum
}
