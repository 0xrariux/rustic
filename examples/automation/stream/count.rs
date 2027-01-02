// Count logical lines without collecting long lines or retaining blocks.
fn main() {
    let source = reader_open("sample.txt", "strict");
    let mut count = 0usize;
    let mut kind = reader_next(source);
    while kind != 0 {
        if kind == 1 {
            count += row_count(lines(reader_block(source)));
        } else if kind == 3 {
            count += 1;
        }
        // A continuation contributes no line break.
        kind = reader_next(source);
    }
    reader_close(source);
    stdout(decimal(count as i64));
    stdout(text("\n"));
}
