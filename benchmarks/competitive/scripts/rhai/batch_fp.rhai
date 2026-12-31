fn run(start) {
    let x = start;
    let v = 0.0;
    let i = 0;
    while i < 64 {
        v = 0.875*v + 0.0625*(0.5-x);
        x = x + 0.125*v;
        i += 1;
    }
    x
}

fn batch(a) {
    let sum = 0.0;
    let i = 0;
    while i < 256 { sum += run(a[i]); i += 1; }
    sum
}
