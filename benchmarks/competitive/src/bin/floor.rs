use competitive::*;
fn main() {
    let p = Plan::load("floor", "");
    p.start().ready(|i| one(i.i()));
}
