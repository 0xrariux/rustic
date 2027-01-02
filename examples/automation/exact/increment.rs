// The input and output are JSON numbers, including beyond u128.
fn main() {
    let count = big_json(json_parse(stdin_text()));
    let next = big_add(count, big_from_u128(1u128));
    stdout(big_text(next));
    stdout(text("\n"));
}
