//! Exact integers are owned by the invocation's arena. Only handles cross the ABI.
use super::{Arena, Data, Op};
use crate::Fallible;
use num_bigint::{BigInt, Sign};
use std::cmp::Ordering;

#[derive(Clone, Copy)]
pub struct Limits {
    input: usize,
    digits: usize,
    count: usize,
    output: usize,
    work: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            input: 1024,
            digits: 1024,
            count: 2048,
            output: 1 << 20,
            work: 8 << 20,
        }
    }
}

impl Limits {
    // Parse only whole option pairs. A granted file may be named "--big-work".
    pub fn parse(args: &mut Vec<String>) -> Fallible<Self> {
        let mut limits = Self::default();
        let mut seen = std::collections::BTreeSet::new();
        let mut keep = Vec::new();
        let rest = args.get(3..).ok_or(crate::USAGE)?;
        if rest.len() % 2 != 0 {
            return Err(crate::USAGE.into());
        }
        for pair in rest.chunks_exact(2) {
            let (field, maximum) = match pair[0].as_str() {
                "--big-input" => (&mut limits.input, 4096),
                "--big-digits" => (&mut limits.digits, 4096),
                "--big-count" => (&mut limits.count, super::MAX_SLOTS),
                "--big-output" => (&mut limits.output, super::LIMIT),
                "--big-work" => (&mut limits.work, 32 * super::LIMIT),
                _ => {
                    keep.extend_from_slice(pair);
                    continue;
                }
            };
            if !seen.insert(&pair[0]) {
                return Err(format!("duplicate {}", pair[0]));
            }
            *field = pair[1]
                .parse()
                .ok()
                .filter(|n| (1..=maximum).contains(n))
                .ok_or_else(|| format!("{} requires 1..={maximum}", pair[0]))?;
        }
        args.truncate(3);
        args.extend(keep);
        Ok(limits)
    }
}

#[derive(Default)]
pub struct Budget {
    left: Limits,
    // Lazily created. Scripts using only the ordinary host pay no power-of-ten cost.
    ceiling: Option<BigInt>,
}

impl Arena {
    fn big(&self, id: u64) -> Fallible<&BigInt> {
        match self.get(id)? {
            Data::Big(n) => Ok(n),
            _ => Err("expected Big".into()),
        }
    }
}

fn words(n: &BigInt) -> usize {
    (n.bits() as usize).div_ceil(32).max(1)
}

impl Budget {
    pub fn new(left: Limits) -> Self {
        Self {
            left,
            ceiling: None,
        }
    }
    fn charge(&mut self, pool: &Arena, amount: usize) -> Fallible<()> {
        self.left.work = self
            .left
            .work
            .checked_sub(amount)
            .ok_or("BigInt work limit exceeded")?;
        pool.charge(amount)
    }
    fn threshold(&mut self) -> &BigInt {
        self.ceiling
            .get_or_insert_with(|| BigInt::from(10u8).pow(self.left.digits as u32))
    }
    fn parse(&mut self, pool: &Arena, s: &str) -> Fallible<BigInt> {
        let digits = s.strip_prefix(['+', '-']).unwrap_or(s);
        if digits.len() > self.left.input {
            return Err("BigInt input digit limit exceeded".into());
        }
        if digits.is_empty() || !digits.bytes().all(|c| c.is_ascii_digit()) {
            return Err("expected signed decimal digits".into());
        }
        if digits.trim_start_matches('0').len() > self.left.digits {
            return Err("BigInt value limit exceeded".into());
        }
        self.charge(pool, s.len() + s.len().div_ceil(9).pow(2))?;
        s.parse::<BigInt>()
            .map_err(|_| "invalid decimal integer".into())
    }
    pub(super) fn perform(
        &mut self,
        pool: &mut Arena,
        op: Op,
        a: &[u64],
        ret: &mut [u64],
    ) -> Fallible<u64> {
        use Op::*;
        self.charge(pool, 1)?;
        if matches!(op, big_text | big_u128 | big_i128 | big_cmp) {
            let n = pool.big(a[0])?;
            self.charge(pool, words(n))?;
            if matches!(op, big_text) {
                self.charge(pool, words(n).pow(2))?;
                if (n.bits() as usize).div_ceil(4) + usize::from(n.sign() == Sign::Minus)
                    > self.left.output
                {
                    return Err("BigInt output limit exceeded".into());
                }
                let s = n.to_str_radix(10);
                self.left.output = self
                    .left
                    .output
                    .checked_sub(s.len())
                    .ok_or("BigInt output limit exceeded")?;
                return pool.add(s);
            }
            if matches!(op, big_cmp) {
                let other = pool.big(a[1])?;
                self.charge(pool, words(other))?;
                return Ok(match n.cmp(other) {
                    Ordering::Less => u64::MAX,
                    Ordering::Equal => 0,
                    Ordering::Greater => 1,
                });
            }
            let raw = if matches!(op, big_u128) {
                u128::try_from(n).map_err(|_| "BigInt outside u128")?
            } else {
                i128::try_from(n).map_err(|_| "BigInt outside i128")? as u128
            };
            ret[1] = (raw >> 64) as u64;
            return Ok(raw as u64);
        }
        if self.left.count == 0 || pool.slots.len() >= super::MAX_SLOTS {
            return Err("BigInt resource limit exceeded".into());
        }
        if self.ceiling.is_none() {
            // Reserve the one-time cost of constructing the decimal threshold.
            self.charge(pool, self.left.digits.div_ceil(9).pow(2))?;
        }
        let value = match op {
            big_parse => self.parse(pool, pool.string(a[0])?)?,
            big_json => {
                let num = pool
                    .scalar(a[0])?
                    .as_number()
                    .ok_or("expected JSON integer")?;
                self.parse(pool, num.as_str())?
            }
            big_from_u128 | big_from_i128 => {
                let raw = (a[0] as u128) | ((a[1] as u128) << 64);
                if matches!(op, big_from_u128) {
                    BigInt::from(raw)
                } else {
                    BigInt::from(raw as i128)
                }
            }
            big_add | big_sub | big_mul | big_div | big_rem => {
                let (x, y) = (pool.big(a[0])?, pool.big(a[1])?);
                let (l, r) = (words(x), words(y));
                let cost = if matches!(op, big_add | big_sub) {
                    l + r
                } else {
                    l + r + l * r
                };
                self.charge(pool, cost)?;
                match op {
                    big_add => x + y,
                    big_sub => x - y,
                    big_mul => {
                        if x.bits() + y.bits() > self.threshold().bits() + 1 {
                            return Err("BigInt value limit exceeded".into());
                        }
                        x * y
                    }
                    _ => {
                        if y.sign() == Sign::NoSign {
                            return Err("BigInt division by zero".into());
                        }
                        if matches!(op, big_div) {
                            x / y
                        } else {
                            x % y
                        }
                    }
                }
            }
            _ => return Err("unexpected numeric operation".into()),
        };
        if value.magnitude() >= self.threshold().magnitude() {
            return Err("BigInt value limit exceeded".into());
        }
        let bytes = 32 + 8 * value.bits().div_ceil(64) as usize;
        self.left.count -= 1;
        pool.store(Data::Big(value), bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dropping_a_suspended_run_invalidates_its_integers() {
        let handle = {
            let mut first = Arena::new();
            let text = first.add("4294967297".into()).unwrap();
            let mut budget = Budget::default();
            let handle = budget
                .perform(&mut first, Op::big_parse, &[text], &mut [0])
                .unwrap();
            assert!(first.string(handle).is_err());
            assert!(first.big(text).is_err());
            assert!(first.big(0).is_err());
            handle
        };
        let mut next = Arena::new();
        let text = next.add("0".into()).unwrap();
        let second = Budget::default()
            .perform(&mut next, Op::big_parse, &[text], &mut [0])
            .unwrap();
        assert!(next.big(second).is_ok());
        assert!(next.big(handle).is_err());
    }
    #[test]
    fn products_spend_work_in_proportion_to_both_operands() {
        fn cost(n: usize) -> usize {
            let mut a = Arena::new();
            let mut b = Budget::default();
            let t = a.add("9".repeat(n)).unwrap();
            let x = b.perform(&mut a, Op::big_parse, &[t], &mut [0]).unwrap();
            let start = b.left.work;
            b.perform(&mut a, Op::big_mul, &[x, x], &mut [0]).unwrap();
            start - b.left.work
        }
        assert!(cost(128) > cost(8) * 8);
    }
}
