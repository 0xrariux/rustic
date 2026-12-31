fn run(s:i64) -> i64 {
    let mut x = s;
    let mut i = 0i64;
    while i < 100 { x = (109*x + 89 + i) % 65521; i += 1; }
    x
}
