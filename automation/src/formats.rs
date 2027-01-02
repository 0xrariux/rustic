use crate::Fallible;

// csv::Reader accepts unclosed quoted fields. Check quote placement before
// decoding so that an incomplete last record cannot silently pass validation.
pub fn csv(text: &str) -> Fallible<Vec<Vec<String>>> {
    #[derive(Clone, Copy)]
    enum At {
        Start,
        Bare,
        Quoted,
        Closed,
    }
    use At::*;
    let mut at = Start;
    let mut fields = 0;
    for b in text.bytes() {
        at = match (at, b) {
            (Start | Closed, b'"') => Quoted,
            (Quoted, b'"') => Closed,
            (Quoted, _) => Quoted,
            (_, b',' | b'\n' | b'\r') => {
                fields += 1;
                Start
            }
            (Bare, b'"') | (Closed, _) => return Err("invalid CSV quotation".into()),
            _ => Bare,
        };
    }
    if matches!(at, Quoted) {
        return Err("unterminated CSV field".into());
    }
    if fields > 65536 {
        return Err("CSV field limit exceeded".into());
    }
    csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .from_reader(text.as_bytes())
        .records()
        .map(|r| {
            r.map(|row| row.iter().map(str::to_owned).collect())
                .map_err(|e| e.to_string())
        })
        .collect()
}

pub fn lines(text: &str) -> Fallible<Vec<Vec<String>>> {
    // Universal newline decoding and the additional Unicode line boundaries.
    let text = text.replace("\r\n", "\n");
    text.split_terminator([
        '\r', '\n', '\u{b}', '\u{c}', '\u{1c}', '\u{1d}', '\u{1e}', '\u{85}', '\u{2028}',
        '\u{2029}',
    ])
    .enumerate()
    .map(|(i, s)| {
        if i >= 32768 {
            Err("line limit exceeded".into())
        } else {
            Ok(vec![s.to_owned()])
        }
    })
    .collect()
}

pub fn rounded(x: f64, places: usize) -> Fallible<String> {
    if places > 15 || !x.is_finite() {
        return Err("expected a finite value and 0 to 15 places".into());
    }
    let v = format!("{x:.places$}")
        .parse::<f64>()
        .map_err(|e| e.to_string())?;
    Ok(float_text(v))
}

pub fn float_text(x: f64) -> String {
    let s = format!("{x:?}");
    if let Some((m, e)) = s.split_once('e') {
        if let Ok(exp) = e.parse::<i32>() {
            return format!("{m}e{exp:+03}");
        }
    }
    s
}
