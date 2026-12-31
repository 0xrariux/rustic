fn report(x: u64) {
    print_u64(x);
    print_bool(x > 40);
    print_u64(x * 2);
}

fn main() {
    report(20);
    report(42);
    report(73);
}
