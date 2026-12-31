fn adjust(temp: i32, occupied: bool) -> i32 {
    if !occupied && temp > 10 {
        0
    } else if temp < 19 {
        19 - temp
    } else if temp > 25 {
        25 - temp
    } else {
        0
    }
}

fn batch(a:[i32;512]) -> i32 {
    let mut sum = 0i32;
    let mut i = 0usize;
    while i < 256 { sum += adjust(a[2*i], a[2*i+1] != 0); i += 1; }
    sum
}
