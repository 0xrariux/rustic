fn run(xs, n) {
    let sum = 0;
    let count = 0;
    let i = 0;
    while i < n {
        let x = xs[i];
        if x != 0 { sum += x; count += 1; }
        i += 1;
    }
    [sum,count]
}
