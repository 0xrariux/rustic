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

fn main() {
    let a = adjust(12, true);
    let b = adjust(31, false);
    let c = adjust(33, true);
    let d = adjust(22, true);
    assert!(a + b + c + d == -1, "adjust");
}
