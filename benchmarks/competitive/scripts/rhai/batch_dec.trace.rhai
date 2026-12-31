fn adjust(temp, occupied) {
    if !occupied && temp > 10 { mark(0); 0 }
    else if temp < 19 { mark(1); 19 - temp }
    else if temp > 25 { mark(2); 25 - temp }
    else { mark(3); 0 }
}

fn batch(a) {
    let sum = 0;
    let i = 0;
    while i < 256 { sum += adjust(a[2*i], a[2*i+1] != 0); i += 1; }
    sum
}
