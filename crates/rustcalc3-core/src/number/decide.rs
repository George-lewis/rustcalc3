//! Decisions (spec §3.1.3): comparisons, signs, rounding to integers and integer checks.
//!
//! Rationals and forms are decided exactly: digits are computed until the answer is certain,
//! which always happens because two different exact values differ (up to the precision limit
//! of §3.1). When a computed real takes part, the work is bounded: if the two sides still agree
//! to `compare_digits` significant digits, the decision is made by the `compare` setting.

use super::real::{self, Real};
use super::{Ctx, Error, Number, Value};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};
use std::cmp::Ordering;

/// The result of a comparison, and whether it was decided only approximately (§3.1.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Comparison {
    pub ordering: Ordering,
    pub marked: bool,
}

impl Comparison {
    fn exact(ordering: Ordering) -> Self {
        Self {
            ordering,
            marked: false,
        }
    }
}

/// Where a value's digits come from.
enum Source {
    Exact(BigRational),
    Real(Real),
}

impl Source {
    fn of(n: &Number) -> Result<Self, Error> {
        Ok(match &n.value {
            Value::Rational(q) => Source::Exact(q.clone()),
            _ => Source::Real(n.to_real()?),
        })
    }

    /// An interval containing the value, at working precision `w`; `None` if not known yet.
    fn enclose(&self, w: u64) -> Result<Option<(BigRational, BigRational)>, Error> {
        match self {
            Source::Exact(q) => Ok(Some((q.clone(), q.clone()))),
            Source::Real(x) => Ok(real::enclose(x, w)?.map(|(lo, hi, e)| {
                let scale = pow2(e);
                (
                    BigRational::from_integer(lo) * &scale,
                    BigRational::from_integer(hi) * scale,
                )
            })),
        }
    }
}

/// 2^e as a rational.
pub(crate) fn pow2(e: i64) -> BigRational {
    let one = BigInt::one();
    if e >= 0 {
        BigRational::from_integer(one << e.unsigned_abs())
    } else {
        BigRational::new(one.clone(), one << e.unsigned_abs())
    }
}

/// A lower bound on |x| for x in [lo, hi].
fn abs_lower(lo: &BigRational, hi: &BigRational) -> BigRational {
    if lo.is_positive() {
        lo.clone()
    } else if hi.is_negative() {
        -hi
    } else {
        BigRational::zero()
    }
}

/// Compares a and b, following the `compare` setting when they cannot be told apart.
pub(crate) fn compare(a: &Number, b: &Number, ctx: &Ctx) -> Result<Comparison, Error> {
    compare_with(a, b, ctx, ctx.strict)
}

/// Compares a and b, treating sides that agree to `compare_digits` digits as equal (and
/// marking the result) whatever the `compare` setting: for rounding a value for display.
pub(crate) fn compare_tolerant(a: &Number, b: &Number, ctx: &Ctx) -> Result<Comparison, Error> {
    compare_with(a, b, ctx, false)
}

fn compare_with(a: &Number, b: &Number, ctx: &Ctx, strict: bool) -> Result<Comparison, Error> {
    // Exact shortcuts.
    match (&a.value, &b.value) {
        (Value::Rational(x), Value::Rational(y)) => return Ok(Comparison::exact(x.cmp(y))),
        (Value::Form(c1, k1), Value::Form(c2, k2)) if k1 == k2 => {
            // Every constant is positive.
            return Ok(Comparison::exact(c1.cmp(c2)));
        }
        (Value::Form(c, _), Value::Rational(y)) if y.is_zero() => {
            return Ok(Comparison::exact(c.cmp(&BigRational::zero())));
        }
        (Value::Rational(x), Value::Form(c, _)) if x.is_zero() => {
            return Ok(Comparison::exact(BigRational::zero().cmp(c)));
        }
        _ => {}
    }
    let bounded = matches!(a.value, Value::Real(_)) || matches!(b.value, Value::Real(_));
    let sa = Source::of(a)?;
    let sb = Source::of(b)?;
    let ten_n = BigRational::from_integer(num_traits::pow(
        BigInt::from(10),
        ctx.compare_digits as usize,
    ));
    // With a `with` clause that changed `compare_digits`: would the session's value have stopped
    // this comparison sooner?
    let session_ten = crate::usage::session_compare_digits()
        .map(|n| BigRational::from_integer(num_traits::pow(BigInt::from(10), n as usize)));
    let mut w: u64 = 64;
    loop {
        let (Some((alo, ahi)), Some((blo, bhi))) = (sa.enclose(w)?, sb.enclose(w)?) else {
            w *= 2;
            continue;
        };
        if ahi < blo {
            return Ok(Comparison::exact(Ordering::Less));
        }
        if alo > bhi {
            return Ok(Comparison::exact(Ordering::Greater));
        }
        if bounded {
            // Undecided: |a − b| ≤ the sum of the widths. If that is within
            // 10^-N·max(1, |a|, |b|), the two sides agree to N digits.
            let scale = abs_lower(&alo, &ahi)
                .max(abs_lower(&blo, &bhi))
                .max(BigRational::one());
            let width = (&ahi - &alo) + (&bhi - &blo);
            if session_ten
                .as_ref()
                .is_some_and(|ten| &width * ten <= scale)
            {
                crate::usage::session_digits_reached();
            }
            if width * &ten_n <= scale {
                crate::usage::tolerance_reached();
                if strict {
                    return Err(Error::Undecidable(ctx.compare_digits));
                }
                return Ok(Comparison {
                    ordering: Ordering::Equal,
                    marked: true,
                });
            }
        }
        w *= 2;
    }
}

/// The sign of x as a comparison with 0.
pub(crate) fn sign(x: &Number, ctx: &Ctx) -> Result<Comparison, Error> {
    compare(x, &Number::zero(), ctx)
}

/// ⌊x⌋, and whether it was decided approximately.
pub(crate) fn floor(x: &Number, ctx: &Ctx) -> Result<(BigInt, bool), Error> {
    if let Value::Rational(q) = &x.value {
        return Ok((q.floor().to_integer(), false));
    }
    let n = nearest(x)?;
    let c = compare(x, &Number::integer(n.clone()), ctx)?;
    Ok(match c.ordering {
        Ordering::Less => (n - 1, c.marked),
        _ => (n, c.marked),
    })
}

/// The integer x is equal to, if it is one; and whether that was decided approximately.
pub(crate) fn integer(x: &Number, ctx: &Ctx) -> Result<Option<(BigInt, bool)>, Error> {
    match &x.value {
        Value::Rational(q) => Ok(q.is_integer().then(|| (q.to_integer(), false))),
        // A form is irrational, and a complex number is not real.
        Value::Form(..) | Value::Complex(_) => Ok(None),
        Value::Real(_) => {
            let n = nearest(x)?;
            let c = compare(x, &Number::integer(n.clone()), ctx)?;
            Ok((c.ordering == Ordering::Equal).then_some((n, c.marked)))
        }
    }
}

/// An integer within about 1/2 of x (x not rational).
fn nearest(x: &Number) -> Result<BigInt, Error> {
    let source = Source::of(x)?;
    let mut w = 64;
    loop {
        if let Some((lo, hi)) = source.enclose(w)? {
            // Narrow enough that the midpoint is within 1/16 of x.
            if (&hi - &lo) * BigRational::from_integer(8.into()) <= BigRational::one() {
                let mid = (lo + hi) / BigRational::from_integer(2.into());
                return Ok((mid + BigRational::new(1.into(), 2.into()))
                    .floor()
                    .to_integer());
            }
        }
        w *= 2;
    }
}

/// An estimate of ⌊log10 |x|⌋ for x ≠ 0, within 1, without building x's full value (which for
/// `exp(10^7)` has millions of digits).
pub(crate) fn log10_estimate(x: &Number) -> Result<i64, Error> {
    let x = x.to_real()?;
    let mut w = 64;
    loop {
        if let Some((lo, hi, e)) = real::enclose(&x, w)?
            && lo.sign() == hi.sign()
            && !lo.is_zero()
        {
            let m = lo.abs().max(hi.abs());
            let shift = i64::try_from(m.bits()).unwrap_or(0) - 64;
            let top = if shift > 0 {
                m >> shift.unsigned_abs()
            } else {
                m
            };
            let top = top.to_f64().unwrap_or(f64::MAX);
            #[allow(clippy::cast_precision_loss)]
            let exponent = (e + shift.max(0)) as f64;
            let log10 = top.log10() + exponent * std::f64::consts::LOG10_2;
            #[allow(clippy::cast_possible_truncation)]
            return Ok(log10.floor() as i64);
        }
        w *= 2;
    }
}

/// A rational within 2^-bits relative error of x ≠ 0, with its interval: for formatting.
pub(crate) fn approximate(x: &Number, bits: u64) -> Result<(BigRational, BigRational), Error> {
    let source = Source::of(x)?;
    let mut w = bits.max(64);
    loop {
        if let Some((lo, hi)) = source.enclose(w)? {
            let lower = abs_lower(&lo, &hi);
            if !lower.is_zero() && (&hi - &lo) <= lower * pow2(-i64::try_from(bits).unwrap_or(0)) {
                return Ok((lo, hi));
            }
            if let Source::Exact(_) = source {
                return Ok((lo, hi));
            }
        }
        w *= 2;
    }
}
