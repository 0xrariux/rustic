fn main() {
    let price = dec_mul(text("1.005"), text("3"));
    stdout(dec_round(price, 2));
    stdout(text("\n"));
}
