// Zero denotes an invalid reading. Positive values are accumulated without truncation.
fn summarize(window: &[u64]) -> (u64, usize) {
    let mut total = 0u64;
    let mut count = 0usize;
    let mut i = 0usize;
    while i < window.len() {
        let reading = window[i];
        if reading != 0 {
            total += reading as u64;
            count += 1;
        }
        i += 1;
    }
    (total, count)
}

const DATA:[u64;32] = [0, 7936, 15855, 23774, 31693, 0, 47531, 55450, 63369, 5767, 0, 21605, 29524, 37443, 45362, 0, 61200, 3598, 11517, 19436, 0, 35274, 43193, 51112, 59031, 0, 9348, 17267, 25186, 33105, 0, 48943];
fn run(n:usize) -> (u64,usize) { let a = DATA; summarize(&a[0..n]) }
