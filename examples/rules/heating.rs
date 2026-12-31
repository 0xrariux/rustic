fn tick(temp: i32) -> i32 {
    let target: i32 = 19;
    if occupied() && temp < target {
        target - temp
    } else {
        0
    }
}
