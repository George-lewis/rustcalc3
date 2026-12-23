//! The recognised constants of forms (spec §3.1.2), and the exact trigonometric table (§3.1.1).

use super::real::{self, Real, TooComplex};
use crate::number::big::BigInt;
use crate::number::big::{BigRational, Fraction};
use num_traits::{One, Signed};

/// A constant K of a form c·K. Every constant is positive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Constant {
    Pi,
    /// √n, n ≥ 2 square-free.
    Sqrt(BigInt),
    /// e^r, r ≠ 0.
    Exp(BigRational),
    /// ln n, n ≥ 2 not a perfect power.
    Ln(BigInt),
}

impl Constant {
    pub(crate) fn to_real(&self) -> Result<Real, TooComplex> {
        match self {
            Constant::Pi => Ok(real::pi()),
            Constant::Sqrt(n) => real::sqrt(&real::rational(BigRational::from_integer(n.clone()))),
            Constant::Exp(r) => real::exp(&real::rational(r.clone())),
            Constant::Ln(n) => real::ln(&real::rational(BigRational::from_integer(n.clone()))),
        }
    }
}

fn q(n: i64, d: i64) -> BigRational {
    BigRational::new(BigInt::from(n), BigInt::from(d))
}

/// An exact value in the trigonometric table: c·√n (n = 1 means the rational c).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TableValue {
    pub coefficient: BigRational,
    pub root: u8,
}

impl TableValue {
    fn new(c: BigRational, root: u8) -> Self {
        Self {
            coefficient: c,
            root,
        }
    }
}

/// sin(tπ) for t with a denominator of 1, 2, 3, 4 or 6; `None` for other t.
pub(crate) fn sin_pi(t: &BigRational) -> Option<TableValue> {
    if ![1, 2, 3, 4, 6]
        .iter()
        .any(|d| *t.denom() == BigInt::from(*d))
    {
        return None;
    }
    // t mod 2, in [0, 2)
    let two = q(2, 1);
    let mut t = t - (t / &two).floor() * &two;
    let mut sign = BigRational::one();
    if t >= BigRational::one() {
        sign = -sign;
        t -= BigRational::one();
    }
    if t > q(1, 2) {
        t = BigRational::one() - t;
    }
    // t is now in [0, 1/2]
    let (c, root) = if t.is_zero() {
        (q(0, 1), 1)
    } else if t == q(1, 6) {
        (q(1, 2), 1)
    } else if t == q(1, 4) {
        (q(1, 2), 2)
    } else if t == q(1, 3) {
        (q(1, 2), 3)
    } else {
        (q(1, 1), 1)
    };
    Some(TableValue::new(sign * c, root))
}

/// t with asin(v) = tπ, for v in the table.
pub(crate) fn asin_pi(v: &TableValue) -> Option<BigRational> {
    let negative = v.coefficient.is_negative();
    let c = v.coefficient.abs();
    let t = match (v.root, c) {
        (1, c) if c.is_zero() => q(0, 1),
        (1, c) if c == q(1, 2) => q(1, 6),
        (1, c) if c.is_one() => q(1, 2),
        (2, c) if c == q(1, 2) => q(1, 4),
        (3, c) if c == q(1, 2) => q(1, 3),
        _ => return None,
    };
    Some(if negative { -t } else { t })
}

/// t with atan(v) = tπ, for v in the table.
pub(crate) fn atan_pi(v: &TableValue) -> Option<BigRational> {
    let negative = v.coefficient.is_negative();
    let c = v.coefficient.abs();
    let t = match (v.root, c) {
        (1, c) if c.is_zero() => q(0, 1),
        (3, c) if c == q(1, 3) => q(1, 6),
        (1, c) if c.is_one() => q(1, 4),
        (3, c) if c.is_one() => q(1, 3),
        _ => return None,
    };
    Some(if negative { -t } else { t })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sine_table() {
        let v = |n, d| sin_pi(&q(n, d));
        assert_eq!(v(1, 6), Some(TableValue::new(q(1, 2), 1)));
        assert_eq!(v(5, 6), Some(TableValue::new(q(1, 2), 1)));
        assert_eq!(v(7, 6), Some(TableValue::new(q(-1, 2), 1)));
        assert_eq!(v(-1, 6), Some(TableValue::new(q(-1, 2), 1)));
        assert_eq!(v(1, 4), Some(TableValue::new(q(1, 2), 2)));
        assert_eq!(v(2, 3), Some(TableValue::new(q(1, 2), 3)));
        assert_eq!(v(3, 2), Some(TableValue::new(q(-1, 1), 1)));
        assert_eq!(v(1, 1), Some(TableValue::new(q(0, 1), 1)));
        assert_eq!(v(1, 5), None);
        assert_eq!(asin_pi(&TableValue::new(q(-1, 2), 2)), Some(q(-1, 4)));
        assert_eq!(atan_pi(&TableValue::new(q(1, 3), 3)), Some(q(1, 6)));
    }
}
