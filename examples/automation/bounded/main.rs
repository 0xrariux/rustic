// Combine two visits to one station. Store only the first spelling.
fn main() {
    let stations = table_new();
    let name = text("Lyon");
    let id = table_index(stations, name, 1);
    append(table_cell(stations, id, 0), name);
    table_set(stations, id, 0, 1);
    let next = table_index(stations, text("Lyon"), 2);
    table_set(stations, next, 0, table_get(stations, next, 0) + 1);
    let line = spool_new();
    spool_append(line, table_cell(stations, next, 0));
    spool_push(line, " twice\n");
    let report = spool_new();
    spool_copy(report, line);
    if table_index(stations, name, 0) == 1 && table_get(stations, id, 0) == 2 && spool_equal(line, report) {
        spool_emit(report);
    } else { status(1); }
}
