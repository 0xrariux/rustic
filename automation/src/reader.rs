//! Sequential UTF-8 input. No seeking, whole-file allocation or unbounded line buffer.
use crate::{files::LIMIT, Fallible};
use std::io::Read;

const READ: usize = 64 * 1024;
pub(crate) const BLOCK: usize = 128 * 1024;
const BREAKS: usize = 1024;
// Refill only below BLOCK + 4. A single invalid byte expands to at most three bytes.
const PENDING: usize = BLOCK + 4 + 3 * (READ + 3);

pub(crate) struct Budget {
    bytes: usize,
    reads: usize,
}
impl Default for Budget {
    fn default() -> Self {
        Self {
            bytes: 128 * LIMIT,
            reads: 65536,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Policy {
    Strict,
    Replace,
}
impl Policy {
    pub(crate) fn parse(s: &str) -> Fallible<Self> {
        match s {
            "strict" => Ok(Self::Strict),
            "replace" => Ok(Self::Replace),
            _ => Err("expected strict or replace".into()),
        }
    }
}

pub(crate) struct Reader<R> {
    source: R,
    policy: Policy,
    input: Box<[u8]>,
    carry: usize,
    offset: usize,
    pending: String,
    start: usize,
    eof: bool,
}

impl<R: Read> Reader<R> {
    pub(crate) fn new(source: R, policy: Policy) -> Self {
        Self {
            source,
            policy,
            input: vec![0; READ + 3].into_boxed_slice(),
            carry: 0,
            offset: 0,
            pending: String::with_capacity(PENDING),
            start: 0,
            eof: false,
        }
    }

    fn fill(&mut self, budget: &mut Budget) -> Fallible<()> {
        budget.reads = budget.reads.checked_sub(1).ok_or("stream read limit")?;
        // One probe byte distinguishes an exact fit from a larger input.
        let end = self.carry + (budget.bytes + 1).min(READ);
        let got = self
            .source
            .read(&mut self.input[self.carry..end])
            .map_err(|e| format!("read at byte {}: {e}", self.offset))?;
        self.eof = got == 0;
        budget.bytes = budget.bytes.checked_sub(got).ok_or("stream byte limit")?;
        self.offset += got;
        let n = self.carry + got;
        let mut i = 0;
        self.carry = 0;
        while i < n {
            match std::str::from_utf8(&self.input[i..n]) {
                Ok(s) => {
                    self.pending.push_str(s);
                    break;
                }
                Err(e) => {
                    let prefix = e.valid_up_to();
                    self.pending.push_str(
                        std::str::from_utf8(&self.input[i..i + prefix])
                            .map_err(|_| "invalid prefix")?,
                    );
                    i += prefix;
                    if e.error_len().is_none() && !self.eof {
                        self.carry = n - i;
                        self.input.copy_within(i..n, 0);
                        break;
                    }
                    if self.policy == Policy::Strict {
                        return Err(format!("invalid UTF-8 at byte {}", self.offset - n + i));
                    }
                    self.pending.push('\u{fffd}');
                    i += e.error_len().unwrap_or(n - i);
                }
            }
        }
        Ok(())
    }

    // 0 EOF, 1 complete lines, 2 unterminated continuation, 3 final tail.
    // The returned bytes retain their original delimiters, including CRLF.
    pub(crate) fn next(&mut self, budget: &mut Budget) -> Fallible<(u64, String)> {
        if self.pending.len() - self.start < BLOCK + 4 && !self.eof {
            self.pending.drain(..self.start);
            self.start = 0;
            while self.pending.len() < BLOCK + 4 && !self.eof {
                self.fill(budget)?;
            }
        }
        let s = &self.pending[self.start..];
        if s.is_empty() {
            return Ok((0, String::new()));
        }
        let mut limit = BLOCK.min(s.len());
        while !s.is_char_boundary(limit) {
            limit -= 1;
        }
        if s[..limit].ends_with('\r') && s[limit..].starts_with('\n') {
            limit -= 1;
        }
        let mut split = 0;
        let mut count = 0;
        for (i, c) in s[..limit].char_indices() {
            if matches!(
                c,
                '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{1c}'
                    ..='\u{1e}' | '\u{85}' | '\u{2028}' | '\u{2029}'
            ) {
                if c == '\r' && s.as_bytes().get(i + 1) == Some(&b'\n') {
                    continue;
                }
                split = i + c.len_utf8();
                count += 1;
                if count == BREAKS {
                    break;
                }
            }
        }
        let (kind, n) = if split != 0 {
            (1, split)
        } else if limit == s.len() && self.eof {
            (3, limit)
        } else {
            (2, limit)
        };
        debug_assert!(n > 0);
        self.start += n;
        Ok((kind, s[..n].to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::VecDeque, io};

    struct Cuts<'a> {
        data: &'a [u8],
        sizes: VecDeque<usize>,
        width: usize,
        fail: bool,
    }

    impl Read for Cuts<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.data.is_empty() && self.fail {
                return Err(io::Error::other("late error"));
            }
            let n = buf.len().min(self.sizes.pop_front().unwrap_or(self.width));
            self.data.read(&mut buf[..n])
        }
    }

    fn collect(
        data: &[u8],
        sizes: Vec<usize>,
        width: usize,
        policy: Policy,
        quota: usize,
    ) -> Fallible<(Vec<u64>, String)> {
        let mut reader = Reader::new(
            Cuts {
                data,
                sizes: sizes.into(),
                width,
                fail: false,
            },
            policy,
        );
        let mut budget = Budget {
            bytes: quota,
            reads: usize::MAX,
        };
        let mut kinds = vec![];
        let mut text = String::new();
        loop {
            let (kind, block) = reader.next(&mut budget)?;
            assert_eq!(reader.input.len(), READ + 3);
            assert_eq!(reader.pending.capacity(), PENDING);
            assert!(reader.carry <= 3);
            assert!(block.capacity() <= BLOCK);
            if kind == 0 {
                assert!(block.is_empty());
                assert_eq!(reader.next(&mut budget)?, (0, String::new()));
                break;
            }
            assert!(!block.is_empty());
            assert!(!(text.ends_with('\r') && block.starts_with('\n')));
            kinds.push(kind);
            text.push_str(&block);
        }
        assert_eq!(budget.bytes, quota - data.len());
        Ok((kinds, text))
    }

    fn compare(b: &[u8], cuts: Vec<usize>, n: usize) {
        let out = collect(b, cuts.clone(), n, Policy::Replace, b.len())
            .unwrap()
            .1;
        assert_eq!(out, String::from_utf8_lossy(b));
        let got = collect(b, cuts, n, Policy::Strict, b.len()).map(|x| x.1);
        let want = std::str::from_utf8(b)
            .map(str::to_owned)
            .map_err(|e| format!("invalid UTF-8 at byte {}", e.valid_up_to()));
        assert_eq!(got, want);
    }

    #[test]
    fn all_single_splits_and_short_reads() {
        for b in [
            &b""[..],
            b"\0",
            b"\r\n\n\r",
            b"OK\n\xff\x80\xdf",
            b"\xed\xa0\x80\xe0\x9f\xbf\xf4\x90\x80\x80",
            b"\xf0\x9f\x94",
            b"\xc2x\xff\xff\nerror",
            b"\xe2\x82\xff",
            b"\xf0\x9f\x98A",
            "Xé€🦀\nY\r\nZ\u{2028}\u{85}\0".as_bytes(),
        ] {
            for i in 1..b.len() {
                compare(b, vec![i], READ);
            }
            for n in [1, 2, 3, 4, 7, 64, READ, BLOCK] {
                compare(b, vec![], n);
                compare(b, vec![1, 3, 2, 1, 7], n);
            }
        }
        let bytes = (0..=255).collect::<Vec<u8>>();
        for i in 1..bytes.len() {
            compare(&bytes, vec![i], 7);
        }
    }

    #[test]
    fn delimiters_and_fragment_kinds() {
        for (s, kinds) in [
            ("", vec![]),
            ("\n", vec![1]),
            ("\r", vec![1]),
            ("\r\n", vec![1]),
            ("a\nb", vec![1, 3]),
            ("\n\r\n", vec![1]),
            ("\0", vec![3]),
        ] {
            let actual = collect(s.as_bytes(), vec![], 1, Policy::Strict, s.len()).unwrap();
            assert_eq!(actual, (kinds, s.to_owned()));
        }
        let s = "x".repeat(BLOCK * 3 + 9);
        let (kinds, out) = collect(s.as_bytes(), vec![], 64, Policy::Strict, s.len()).unwrap();
        assert_eq!(kinds, [2, 2, 2, 3]);
        assert_eq!(out, s);
        for n in [READ, BLOCK] {
            for prefix in 1..=4 {
                let b = "x".repeat(n - prefix) + "🦀\r\n\nlast";
                compare(b.as_bytes(), vec![], READ);
            }
            let b = "x".repeat(n - 1) + "\r\nlast";
            compare(b.as_bytes(), vec![], READ);
        }
    }

    #[test]
    fn quotas_and_late_errors() {
        for n in [
            0,
            1,
            2,
            7,
            READ - 1,
            READ,
            READ + 1,
            BLOCK - 1,
            BLOCK,
            BLOCK + 1,
        ] {
            let b = vec![0xff; n];
            for extra in [0, 1] {
                assert!(collect(&b, vec![], READ, Policy::Replace, n + extra).is_ok());
            }
            if n > 0 {
                assert!(collect(&b, vec![], READ, Policy::Replace, n - 1)
                    .unwrap_err()
                    .contains("byte limit"));
            }
        }
        let b = vec![b'x'; BLOCK * 2];
        let mut bad = Reader::new(
            Cuts {
                data: &b,
                sizes: VecDeque::new(),
                width: READ,
                fail: true,
            },
            Policy::Replace,
        );
        let mut budget = Budget::default();
        assert_eq!(bad.next(&mut budget).unwrap().0, 2);
        assert!(bad.next(&mut budget).unwrap_err().contains("late error"));
        budget.reads = 1;
        assert!(Reader::new(&b[..], Policy::Strict)
            .next(&mut budget)
            .unwrap_err()
            .contains("read limit"));
    }
}
