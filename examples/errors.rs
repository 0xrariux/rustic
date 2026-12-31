#[derive(Copy, Clone)]
enum Fault {
    Missing,
    ZeroAt(usize),
}

fn at(xs: &[u64], i: usize) -> Option<u64> {
    if i < xs.len() { Some(xs[i]) } else { None }
}

fn pair(xs: &[u64]) -> Option<(u64, u64)> {
    let a = at(xs, 0)?;
    let b = at(xs, 1)?;
    Some((a, b))
}

fn checked(x: u64, i: usize) -> Result<u64, Fault> {
    if x == 0 { Err(Fault::ZeroAt(i)) } else { Ok(x) }
}

fn total(xs: &[u64]) -> Result<u128, Fault> {
    let p = match pair(xs) {
        Some(values) => values,
        None => return Err(Fault::Missing),
    };
    let a = checked(p.0, 0)?;
    let b = checked(p.1, 1)?;
    Ok((a as u128) + (b as u128))
}

fn report(xs: &[u64]) -> (u64, u128) {
    match total(xs) {
        Ok(n) => (0, n),
        Err(Fault::Missing) => (1, 0),
        Err(Fault::ZeroAt(i)) => (2, i as u128),
    }
}

fn main() {
    let xs0: [u64; 0] = [];
    let (c0, n0) = report(&xs0);
    assert!(c0 == 1 && n0 == 0, "case 0");
    let xs1: [u64; 1] = [7];
    let (c1, n1) = report(&xs1);
    assert!(c1 == 1 && n1 == 0, "case 1");
    let xs2: [u64; 1] = [0];
    let (c2, n2) = report(&xs2);
    assert!(c2 == 1 && n2 == 0, "case 2");
    let xs3: [u64; 2] = [0, 0];
    let (c3, n3) = report(&xs3);
    assert!(c3 == 2 && n3 == 0, "case 3");
    let xs4: [u64; 2] = [7, 0];
    let (c4, n4) = report(&xs4);
    assert!(c4 == 2 && n4 == 1, "case 4");
    let xs5: [u64; 2] = [20, 22];
    let (c5, n5) = report(&xs5);
    assert!(c5 == 0 && n5 == 42, "case 5");
    let xs6: [u64; 2] = [u64::MAX, 1];
    let (c6, n6) = report(&xs6);
    assert!(c6 == 0 && n6 == 18446744073709551616, "case 6");
}
