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
    mark(i as i64); if x == 0 { Err(Fault::ZeroAt(i)) } else { Ok(x) }
}

fn total(xs: &[u64]) -> Result<u64, Fault> {
    let p = match pair(xs) {
        Some(values) => values,
        None => return Err(Fault::Missing),
    };
    let a = checked(p.0, 0)?;
    let b = checked(p.1, 1)?;
    Ok((a as u64) + (b as u64))
}

fn report(xs: &[u64]) -> (u64, u64) {
    match total(xs) {
        Ok(n) => (0, n),
        Err(Fault::Missing) => (1, 0),
        Err(Fault::ZeroAt(i)) => (2, i as u64),
    }
}

fn run(xs:[u64;2], n:usize) -> (u64,u64) { report(&xs[0..n]) }
