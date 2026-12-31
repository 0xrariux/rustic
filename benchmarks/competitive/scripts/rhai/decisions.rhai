fn adjust(temp, occupied) {
    if !occupied && temp > 10 { 0 }
    else if temp < 19 { 19 - temp }
    else if temp > 25 { 25 - temp }
    else { 0 }
}
