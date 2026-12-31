fn at(xs, n, i) {
    if i < n { [true,xs[i]] } else { [false,0] }
}
fn pair(xs, n) {
    let a = at(xs,n,0);
    if !a[0] { return [false,0,0]; }
    let b = at(xs,n,1);
    if !b[0] { return [false,0,0]; };
    [true,a[1],b[1]]
}
fn checked(x, i) {
    mark(i);
    if x == 0 { [2,i] } else { [0,x] }
}
fn total(xs, n) {
    let p = pair(xs,n);
    if !p[0] { return [1,0]; }
    let a = checked(p[1],0);
    if a[0] != 0 { return a; }
    let b = checked(p[2],1);
    if b[0] != 0 { return b; };
    [0,a[1]+b[1]]
}
fn run(xs, n) {
    total(xs,n)
}
