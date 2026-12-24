//! Output in other bases (spec §3.2.3): `0xff`, `16'7f.8`, `≈ 2'0.0001100110011`.

use super::format::round_half_even;
use super::{Ctx, Error, Number, Value, decide, real};
use crate::number::big::{BigInt, Bits};
use crate::number::big::{BigRational, Fraction};
use num_integer::Integer;
use num_traits::{One, Signed, Zero};
use std::cmp::Ordering;

/// A value in base `radix`: the text without `≈`, whether it is rounded, and whether rounding
/// could not be decided (the value is then marked, §3.1.3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Shown {
    pub text: String,
    pub rounded: bool,
    pub marked: bool,
}

fn power(radix: u32, k: u64) -> BigInt {
    num_traits::pow(BigInt::from(radix), usize::try_from(k).unwrap_or(0))
}

/// q·radix^k exactly.
fn scale(q: &BigRational, radix: u32, k: i64) -> BigRational {
    let p = BigRational::from_integer(power(radix, k.unsigned_abs()));
    if k >= 0 { q * p } else { q / p }
}

/// ⌊log |q|⌋ in base `radix`, for q ≠ 0.
fn floor_log(q: &BigRational, radix: u32) -> i64 {
    let q = q.abs();
    let bits =
        i64::try_from(q.numer().bits()).unwrap_or(0) - i64::try_from(q.denom().bits()).unwrap_or(0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    let mut e = (bits as f64 / f64::from(radix).log2()).floor() as i64;
    let r = BigRational::from_integer(radix.into());
    loop {
        let low = scale(&BigRational::one(), radix, e);
        if q < low {
            e -= 1;
        } else if q >= &low * &r {
            e += 1;
        } else {
            return e;
        }
    }
}

/// The digits of n ≥ 0 in base `radix`, lowercase.
fn digits_of(n: &BigInt, radix: u32) -> String {
    n.in_radix(u8::try_from(radix).unwrap_or(10)).to_string()
}

/// x·radix^s as a number: an exact factor for moderate s, otherwise exp(s·ln radix).
fn scaled(x: &Number, radix: u32, s: i64) -> Result<Number, Error> {
    let ctx = Ctx {
        exact_bits: u64::MAX,
        ..Ctx::default()
    };
    if s.unsigned_abs() <= 4096 {
        let f = Number::rational(scale(&BigRational::one(), radix, s));
        return x.mul(&f, &ctx);
    }
    let ln = real::ln(&real::integer(i64::from(radix)))?;
    let factor = real::exp(&real::mul(&real::integer(s), &ln)?)?;
    Ok(Number::real(real::mul(&x.to_real()?, &factor)?))
}

/// The integer nearest y, ties to even, given a guess within about 1; and whether a tie could
/// not be decided.
fn round_against(y: &Number, guess: &BigInt, ctx: &Ctx) -> Result<(BigInt, bool), Error> {
    let half = BigRational::new(1.into(), 2.into());
    let mut n = guess.clone();
    loop {
        let upper = Number::rational(BigRational::from_integer(n.clone()) + &half);
        let lower = Number::rational(BigRational::from_integer(n.clone()) - &half);
        let above = decide::compare_tolerant(y, &upper, ctx)?;
        if above.ordering == Ordering::Greater {
            n += 1;
            continue;
        }
        let below = decide::compare_tolerant(y, &lower, ctx)?;
        if below.ordering == Ordering::Less {
            n -= 1;
            continue;
        }
        if above.ordering == Ordering::Equal && n.is_odd() {
            return Ok((n + 1, above.marked));
        }
        if below.ordering == Ordering::Equal && n.is_odd() {
            return Ok((n - 1, below.marked));
        }
        return Ok((n, above.marked || below.marked));
    }
}

/// x ≠ 0 rounded to P significant base-`radix` digits: N and e with x ≈ N·radix^(e − P + 1),
/// radix^(P−1) ≤ |N| < radix^P; and whether the rounding could not be decided. `None` for 0.
fn rounded(
    x: &Number,
    radix: u32,
    precision: u32,
    ctx: &Ctx,
) -> Result<Option<(BigInt, i64, bool)>, Error> {
    let p = i64::from(precision);
    let top = power(radix, u64::from(precision));
    if let Value::Rational(q) = &x.value {
        if q.is_zero() {
            return Ok(None);
        }
        let mut e = floor_log(q, radix);
        loop {
            let n = round_half_even(&scale(q, radix, p - 1 - e));
            if n.abs() >= top {
                e += 1;
                continue;
            }
            return Ok(Some((n, e, false)));
        }
    }
    if decide::compare_tolerant(x, &Number::zero(), ctx)?.ordering == Ordering::Equal {
        return Ok(None);
    }
    // An estimate of e from the decimal exponent, corrected below.
    let e10 = decide::log10_estimate(x)?;
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    let mut e = (e10 as f64 * 10f64.log2() / f64::from(radix).log2()).floor() as i64;
    let bottom = power(radix, u64::from(precision) - 1);
    loop {
        let y = scaled(x, radix, p - 1 - e)?;
        // |y| < radix^(P+1): enough bits put the guess within 1 of y.
        let bits = u64::from(precision + 1) * u64::from(32 - radix.leading_zeros()) + 16;
        let (lo, hi) = decide::approximate(&y, bits)?;
        let guess = round_half_even(&((lo + hi) / BigRational::from_integer(2.into())));
        let (n, mark) = round_against(&y, &guess, ctx)?;
        if n.abs() >= top {
            e += 1;
            continue;
        }
        if n.abs() < bottom {
            e -= 1;
            continue;
        }
        return Ok(Some((n, e, mark)));
    }
}

/// An integer in base `radix`: `0xff`, `0o17`, `0b101`, `7'513`.
fn integer_text(n: &BigInt, radix: u32) -> String {
    let prefix = match radix {
        16 => "0x".to_owned(),
        8 => "0o".to_owned(),
        2 => "0b".to_owned(),
        r => format!("{r}'"),
    };
    let sign = if n.is_negative() { "-" } else { "" };
    format!("{sign}{prefix}{}", digits_of(&n.abs(), radix))
}

/// m·radix^(−k) with k > 0 as `R'int.frac`, trailing zeros removed; an integer if no fraction
/// digits are left.
fn place(m: &BigInt, k: u64, radix: u32) -> String {
    let digits = digits_of(&m.abs(), radix);
    let k = usize::try_from(k).unwrap_or(usize::MAX);
    let padded = if digits.len() <= k {
        format!("{}{digits}", "0".repeat(k + 1 - digits.len()))
    } else {
        digits
    };
    let (int, frac) = padded.split_at(padded.len() - k);
    let frac = frac.trim_end_matches('0');
    if frac.is_empty() {
        let int: BigInt = BigInt::from_str_radix(int, radix).unwrap_or_default();
        return integer_text(&if m.is_negative() { -int } else { int }, radix);
    }
    let sign = if m.is_negative() { "-" } else { "" };
    format!("{sign}{radix}'{int}.{frac}")
}

/// N·radix^(e − P + 1) as text. A large value is written out in full; one of more than
/// `limits.written_digits` allows, such as 31^(π·10^12), is too complex.
fn rounded_text(n: &BigInt, e: i64, precision: u32, radix: u32) -> Result<String, Error> {
    let shift = e - i64::from(precision) + 1;
    if shift >= 0 {
        // Each digit holds at least ⌊log2 radix⌋ bits.
        let digit_bits = u64::from(radix.ilog2());
        if shift.unsigned_abs().saturating_mul(digit_bits) > real::limits().number_bits {
            return Err(Error::TooComplex(real::TooComplex::Size));
        }
        Ok(integer_text(
            &(n * power(radix, shift.unsigned_abs())),
            radix,
        ))
    } else {
        Ok(place(n, shift.unsigned_abs(), radix))
    }
}

/// x rounded to P significant digits in base `radix`, for a limited width (spec §5.10.1): in
/// the usual form (`16'0.555`), or in scientific notation with the power of the radix in
/// superscript (`0x1×16¹⁶`, `16'1.8×16⁻³`), since `e` is a digit in some bases.
pub(crate) fn compact(
    x: &Number,
    radix: u32,
    precision: u32,
    scientific: bool,
    ctx: &Ctx,
) -> Result<String, Error> {
    if x.is_complex() {
        return super::complex::compact_in_radix(x, radix, precision, scientific, ctx);
    }
    let Some((n, e, _)) = rounded(x, radix, precision, ctx)? else {
        return Ok(integer_text(&BigInt::zero(), radix));
    };
    if !scientific {
        return rounded_text(&n, e, precision, radix);
    }
    let digits = digits_of(&n.abs(), radix);
    let (first, rest) = digits.split_at(1);
    let rest = rest.trim_end_matches('0');
    let sign = if n.is_negative() { "-" } else { "" };
    let mantissa = if rest.is_empty() {
        let first = BigInt::from_str_radix(first, radix).unwrap_or_default();
        integer_text(&if n.is_negative() { -first } else { first }, radix)
    } else {
        format!("{sign}{radix}'{first}.{rest}")
    };
    let power = crate::syntax::render::superscript(e < 0, &e.unsigned_abs().to_string());
    Ok(format!("{mantissa}×{radix}{power}"))
}

/// The exact digits of q in base `radix`, if it terminates within P significant digits.
fn exact(q: &BigRational, radix: u32, precision: u32) -> Option<String> {
    if q.is_integer() {
        return Some(integer_text(&q.to_integer(), radix));
    }
    // It terminates if every prime factor of the denominator divides the radix.
    let mut d = q.denom().clone();
    let r = BigInt::from(radix);
    loop {
        let g = d.gcd(&r);
        if g.is_one() {
            break;
        }
        d /= g;
    }
    if !d.is_one() {
        return None;
    }
    let mut m = q.clone();
    let mut k = 0u64;
    while !m.is_integer() {
        m *= BigRational::from_integer(r.clone());
        k += 1;
        if k > u64::from(precision) * 64 + 64 {
            return None;
        }
    }
    let m = m.to_integer();
    let significant = digits_of(&m.abs(), radix)
        .trim_start_matches('0')
        .trim_end_matches('0')
        .len();
    (significant <= usize::try_from(precision).unwrap_or(usize::MAX)).then(|| place(&m, k, radix))
}

/// A value in base `radix` (spec §3.2.3): integers exactly with all their digits; other values
/// exactly if they terminate within P significant digits, otherwise rounded to P digits.
pub(crate) fn show(x: &Number, radix: u32, precision: u32, ctx: &Ctx) -> Result<Shown, Error> {
    if x.is_complex() {
        return super::complex::in_radix(x, radix, precision, ctx);
    }
    if let Value::Rational(q) = &x.value
        && !x.marked
        && let Some(text) = exact(q, radix, precision)
    {
        return Ok(Shown {
            text,
            rounded: false,
            marked: false,
        });
    }
    Ok(match rounded(x, radix, precision, ctx)? {
        Some((n, e, marked)) => Shown {
            text: rounded_text(&n, e, precision, radix)?,
            rounded: true,
            marked,
        },
        None => Shown {
            text: integer_text(&BigInt::zero(), radix),
            rounded: true,
            marked: !matches!(x.value, Value::Rational(_)),
        },
    })
}
