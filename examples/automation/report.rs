// Input columns are station and integer reading. No header.
fn accept(reading: i64, threshold: i64) -> bool {
    reading >= threshold
}

fn fail(message: &str) {
    stderr(text(message));
    status(2);
}

fn main() {
    let mut threshold = 10i64;
    if arg_count() != 0 {
        if arg_count() != 1 || !valid_int(arg(0)) {
            fail("expected one integer threshold\n");
            return;
        }
        threshold = integer(arg(0));
    }
    let table = csv_rows(stdin_text());
    let mut i = 0usize;
    let mut total = 0i64;
    let mut count = 0i64;
    while i < row_count(table) {
        if columns(table, i) != 2 || !valid_int(field(table, i, 1)) {
            fail("expected station,integer\n");
            return;
        }
        let value = integer(field(table, i, 1));
        if accept(value, threshold) {
            total += value;
            count += 1;
        }
        i += 1;
    }
    let report = text("{\"count\":");
    append(report, decimal(count));
    push(report, ",\"total\":");
    append(report, decimal(total));
    push(report, "}\n");
    stdout(report);
}
