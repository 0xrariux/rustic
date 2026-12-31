fn run(s) {
    let x = s;
    let i = 0;
    while i < 100 { x = (109*x + 89 + i) % 65521; i += 1; }
    x
}

fn batch(a) {
    let sum = 0;
    let i = 0;
    while i < 256 { sum += run(a[i]); i += 1; }
    sum
}
