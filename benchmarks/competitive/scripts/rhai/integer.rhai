fn run(s) {
    let x = s;
    let i = 0;
    while i < 100 { x = (109*x + 89 + i) % 65521; i += 1; }
    x
}
