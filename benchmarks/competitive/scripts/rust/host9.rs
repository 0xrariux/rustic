fn run(s:i64) -> i64 {
    let mut i = 0i64;
    let mut x = s;
    while i < 9 { x = h(x); i += 1; }
    x
}
