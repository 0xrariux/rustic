fn adjust(temp: i32, occupied: bool) -> i32 {
    if !occupied && temp > 10 { mark(0);
        0
    } else if temp < 19 { mark(1);
        19 - temp
    } else if temp > 25 { mark(2);
        25 - temp
    } else { mark(3);
        0
    }
}
