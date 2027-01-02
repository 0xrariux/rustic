// The value is independent of its input position. Keep equal priorities stable.
fn main() {
    let docs = cells_new();
    cells_put(docs, 0, text("2 notes\n"));
    cells_put(docs, 1, text("1 draft\n"));
    cells_put(docs, 2, text("1 addendum\n"));
    let mut i = 1usize;
    while i < 3 {
        let mut j = i;
        while j > 0 && char_at(cells_view(docs, j-1), 0) > char_at(cells_view(docs, j), 0) {
            cells_swap(docs, j-1, j);
            j -= 1;
        }
        i += 1;
    }
    i = 0;
    while i < 3 {
        stdout(cells_take(docs, i));
        i += 1;
    }
}
