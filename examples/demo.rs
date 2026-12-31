#[derive(Copy, Clone)]
struct Point { x: i64 }

impl Point {
    fn new(x: i64) -> Self { Self { x: x } }
    fn origin() -> Self { Self::new(0) }
    fn offset(&self, n: i64) -> Self { Self::new(self.x + n) }
}

fn demo() -> i64 {
    let p = Point::origin();
    let q = p.offset(42);
    q.x
}

fn main() {
    assert!(demo() == 42, "point");
}
