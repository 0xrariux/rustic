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
