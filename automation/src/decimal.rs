//! Finite base-ten arithmetic. Exact input, 28 significant digits per operation.
//! The coefficient is unsigned. Keeping sign, including -0, separate preserves scale.
use crate::Fallible;
use num_bigint::BigUint;

const PREC: i32 = 28;
const EXP: i32 = 128;
struct Dec {
    neg: bool,
    n: BigUint,
    e: i32,
}
fn pow(n: i32) -> BigUint {
    debug_assert!((0..=512).contains(&n));
    BigUint::from(10u8).pow(n as u32)
}
fn digits(n: &BigUint) -> i32 {
    n.to_string().len() as i32
}
fn nonzero(n: &BigUint) -> bool {
    n.bits() != 0
}
fn parse(s: &str) -> Fallible<Dec> {
    if s.len() > 112 {
        return Err("decimal input limit".into());
    }
    let neg = s.starts_with('-');
    let s = s.strip_prefix(['+', '-']).unwrap_or(s);
    let (s, e) = match s.split_once(['e', 'E']) {
        Some((a, b)) => (a, b.parse::<i32>().map_err(|_| "invalid exponent")?),
        None => (s, 0),
    };
    let (a, b) = s.split_once('.').unwrap_or((s, ""));
    if !(1..=96).contains(&(a.len() + b.len()))
        || !a.bytes().chain(b.bytes()).all(|x| x.is_ascii_digit())
    {
        return Err("invalid decimal coefficient".into());
    }
    let e = e.checked_sub(b.len() as i32).ok_or("invalid exponent")?;
    if !(-EXP..=EXP).contains(&e) {
        return Err("decimal exponent limit".into());
    }
    Ok(Dec {
        neg,
        n: format!("{a}{b}")
            .parse()
            .map_err(|_| "invalid coefficient")?,
        e,
    })
}
fn half_even(n: BigUint, d: BigUint) -> BigUint {
    let mut q = &n / &d;
    let twice = (n % d.clone()) << 1usize;
    if twice > d || (twice == d && q.bit(0)) {
        q += 1u8
    }
    q
}
impl Dec {
    fn finish(mut self) -> Fallible<String> {
        let shift = digits(&self.n) - PREC;
        if shift > 0 {
            self.n = half_even(self.n, pow(shift));
            self.e += shift;
        }
        if digits(&self.n) > PREC {
            self.n /= 10u8;
            self.e += 1;
        }
        if !(-EXP..=EXP).contains(&self.e) {
            return Err("decimal result exponent limit".into());
        }
        let mut s = self.n.to_string();
        let point = s.len() as i32 + self.e;
        if self.e > 0 || point <= -6 {
            if s.len() > 1 {
                s.insert(1, '.')
            }
            s.push_str(&format!("E{:+}", point - 1));
        } else if point <= 0 {
            s = format!("0.{}{s}", "0".repeat((-point) as usize))
        } else if self.e < 0 {
            s.insert(point as usize, '.')
        }
        if self.neg {
            s.insert(0, '-')
        }
        Ok(s)
    }
    fn align(&mut self, other: &mut Self) {
        let e = self.e.min(other.e);
        self.n *= pow(self.e - e);
        other.n *= pow(other.e - e);
        self.e = e;
        other.e = e;
    }
    fn add(mut self, mut b: Self) -> Self {
        self.align(&mut b);
        if self.neg == b.neg {
            self.n += b.n;
        } else if self.n >= b.n {
            self.n -= b.n;
            self.neg &= nonzero(&self.n);
        } else {
            self.n = b.n - self.n;
            self.neg = b.neg;
        }
        self
    }
    fn div(mut self, b: Self) -> Fallible<Self> {
        if !nonzero(&b.n) {
            return Err("division by zero".into());
        }
        self.neg ^= b.neg;
        self.e -= b.e;
        if !nonzero(&self.n) {
            return Ok(self);
        }
        // Pick the exponent before rounding, avoiding a second rounding for ties.
        let mut shift = PREC - 1 + digits(&b.n) - digits(&self.n);
        if &self.n * pow(shift.max(0)) < &b.n * pow((-shift).max(0) + PREC - 1) {
            shift += 1;
        }
        let n = self.n * pow(shift.max(0));
        let d = b.n * pow((-shift).max(0));
        let exact = !nonzero(&(&n % &d));
        self.n = half_even(n, d);
        let preferred = self.e;
        self.e -= shift;
        if exact {
            while self.e < preferred && &self.n % 10u8 == BigUint::default() {
                self.n /= 10u8;
                self.e += 1;
            }
        }
        Ok(self)
    }
}
pub enum Arithmetic {
    Add,
    Sub,
    Mul,
    Div,
}
pub fn apply(op: Arithmetic, x: &str, y: &str) -> Fallible<String> {
    let a = parse(x)?;
    let mut b = parse(y)?;
    match op {
        Arithmetic::Add => a.add(b),
        Arithmetic::Sub => {
            b.neg = !b.neg;
            a.add(b)
        }
        Arithmetic::Mul => Dec {
            neg: a.neg ^ b.neg,
            n: a.n * b.n,
            e: a.e + b.e,
        },
        Arithmetic::Div => a.div(b)?,
    }
    .finish()
}
pub fn cmp(x: &str, y: &str) -> Fallible<i64> {
    let mut a = parse(x)?;
    let mut b = parse(y)?;
    a.align(&mut b);
    let an = a.neg && nonzero(&a.n);
    let bn = b.neg && nonzero(&b.n);
    let order = bn
        .cmp(&an)
        .then_with(|| if an { b.n.cmp(&a.n) } else { a.n.cmp(&b.n) });
    Ok(order as i64)
}
pub fn quantize(x: &str, places: usize, ceil: bool) -> Fallible<String> {
    if places > PREC as usize {
        return Err("decimal scale limit".into());
    }
    let mut a = parse(x)?;
    if ceil && a.e >= 0 {
        return Ok(x.to_owned());
    }
    let scale = -(places as i32);
    let shift = a.e - scale;
    if shift >= 0 {
        a.n *= pow(shift);
    } else if ceil {
        let d = pow(-shift);
        let bump = !a.neg && nonzero(&(&a.n % &d));
        a.n /= d;
        if bump {
            a.n += 1u8
        }
    } else {
        a.n = half_even(a.n, pow(-shift))
    }
    if digits(&a.n) > PREC {
        return Err("quantized coefficient exceeds precision".into());
    }
    a.e = scale;
    a.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tie_sign_scale_and_carry() {
        assert_eq!(quantize("-0.000000005", 8, false).unwrap(), "-0E-8");
        assert_eq!(quantize("0.000000015", 8, false).unwrap(), "2E-8");
        assert_eq!(quantize("-1.09", 0, true).unwrap(), "-1");
        assert_eq!(apply(Arithmetic::Div, "2.000", "8").unwrap(), "0.250");
        assert_eq!(
            apply(Arithmetic::Div, "1", "3").unwrap(),
            "0.3333333333333333333333333333"
        );
        assert_eq!(
            apply(Arithmetic::Add, "9999999999999999999999999999", "0.5").unwrap(),
            "1.000000000000000000000000000E+28"
        );
        assert!(quantize("1E+21", 8, false).is_err());
        assert!(apply(Arithmetic::Div, "1", "-0").is_err());
        assert!(parse("1e-2147483648").is_err());
    }
}
