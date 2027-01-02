// A caller explicitly chooses creation or replacement.
fn main() {
    let w = writer_open("report.txt");
    let header = spool_new();
    spool_push(header, "Total\n");
    writer_spool(w, header);
    let count = spool_new();
    spool_append(count, decimal(7 + 5));
    spool_push(count, "\n");
    writer_spool(w, count);
    writer_commit(w);
}
