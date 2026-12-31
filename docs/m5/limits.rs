#[derive(Clone, Copy)]
enum Problem {
    Lost,
    Point(u64, i128, bool),
}
#[derive(Clone, Copy)]
struct Reading {
    v: Result<Option<u128>, Problem>,
    n: u64,
}
fn inspect(a: [Reading; 2], index: usize) -> Result<u128, Problem> {
    let v = a[index].v?;
    match v {
        None => Err(Problem::Lost),
        Some(x) => Ok(x + (a[index].n as u128)),
    }
}
fn flag(b: bool) -> Option<()> {
    if b {
        Some(())
    } else {
        None
    }
}
fn test(b: bool) -> Option<u128> {
    flag(b)?;
    Some(21u128 << 1)
}
fn at_limit(data: Option<[u64; 1023]>) -> u64 {
    match data {
        Some(_) => 1,
        None => 0,
    }
}
fn main() {
    assert!(at_limit(Some([22u64; 1023])) == 1);
    assert!(at_limit(None) == 0);
    assert!(match test(true) {
        Some(42) => true,
        _ => false,
    });
    assert!(match test(false) {
        None => true,
        _ => false,
    });
    let mut a = [Reading { v: Ok(None), n: 0 }; 2];
    let mut i = 0usize;
    while i < 512 {
        let n = i as u128;
        let x = (n << 64) + 7;
        a[0] = Reading {
            v: Ok(Some(x)),
            n: 1,
        };
        a[1] = Reading {
            v: Err(Problem::Point(0, -(n as i128), true)),
            n: 2,
        };
        assert!(match inspect(a, 0) {
            Ok(v) => v == x + 1,
            _ => false,
        });
        assert!(match inspect(a, 1) {
            Err(Problem::Point(0, v, true)) => v == -(n as i128),
            _ => false,
        });
        a[1] = Reading { v: Ok(None), n: 0 };
        assert!(match inspect(a, 1) {
            Err(Problem::Lost) => true,
            _ => false,
        });
        i += 1;
    }
}
