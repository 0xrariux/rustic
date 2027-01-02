fn main() {
    let facts = sha256_lines("sample", arg(0));
    stdout(field(facts, 0, 0));
    stdout(text("  "));
    stdout(field(facts, 0, 1));
    stdout(text("\n"));
}
