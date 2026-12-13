//! Showing numbers (spec §3.2.1): the result format, forms and fraction display.

use super::decide;
use super::real;
use super::{Constant, Ctx, Error, Number, Value};
use num_bigint::BigInt;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{One, Signed, Zero};
use std::cmp::Ordering;

/// How results are shown: `precision` *P* and `display` (§3.9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Style {
    /// Significant digits, 1–1000.
    pub precision: u32,
    /// `display fraction`.
    pub fraction: bool,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            precision: 10,
            fraction: false,
        }
    }
}

fn ten_pow(k: u64) -> BigInt {
    num_traits::pow(BigInt::from(10), usize::try_from(k).unwrap_or(0))
}

/// q·10^k exactly.
fn scale10(q: &BigRational, k: i64) -> BigRational {
    let p = BigRational::from_integer(ten_pow(k.unsigned_abs()));
    if k >= 0 { q * p } else { q / p }
}

/// The digits of the integer n ≠ 0 placed as d.ddd × 10^e10, by the fixed and scientific rules
/// of §3.2.1, with trailing zeros removed.
fn place(n: &BigInt, e10: i64) -> String {
    let sign = if n.is_negative() { "-" } else { "" };
    let all = n.abs().to_string();
    let digits = all.trim_end_matches('0');
    let digits = if digits.is_empty() { "0" } else { digits };
    if (-6..=14).contains(&e10) {
        let len = i64::try_from(digits.len()).unwrap_or(i64::MAX);
        let body = if e10 < 0 {
            // 0.000ddd
            format!(
                "0.{}{digits}",
                "0".repeat(usize::try_from(-e10 - 1).unwrap_or(0))
            )
        } else if e10 + 1 >= len {
            format!(
                "{digits}{}",
                "0".repeat(usize::try_from(e10 + 1 - len).unwrap_or(0))
            )
        } else {
            let (int, frac) = digits.split_at(usize::try_from(e10 + 1).unwrap_or(0));
            format!("{int}.{frac}")
        };
        format!("{sign}{body}")
    } else {
        let (first, rest) = digits.split_at(1);
        if rest.is_empty() {
            format!("{sign}{first}e{e10}")
        } else {
            format!("{sign}{first}.{rest}e{e10}")
        }
    }
}

/// ⌊log10 |q|⌋ for q ≠ 0.
fn floor_log10(q: &BigRational) -> i64 {
    let q = q.abs();
    // Estimate from the bit sizes, then correct.
    let bits =
        i64::try_from(q.numer().bits()).unwrap_or(0) - i64::try_from(q.denom().bits()).unwrap_or(0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    let mut e = (bits as f64 * std::f64::consts::LOG10_2).floor() as i64;
    loop {
        let low = scale10(&BigRational::one(), e);
        if q < low {
            e -= 1;
        } else if q >= &low * BigRational::from_integer(10.into()) {
            e += 1;
        } else {
            return e;
        }
    }
}

/// Rounds to nearest integer, ties to even.
fn round_half_even(q: &BigRational) -> BigInt {
    let floor = q.floor();
    let diff = q - &floor;
    let half = BigRational::new(1.into(), 2.into());
    let n = floor.to_integer();
    match diff.cmp(&half) {
        Ordering::Less => n,
        Ordering::Greater => n + 1,
        Ordering::Equal => {
            if n.is_even() {
                n
            } else {
                n + 1
            }
        }
    }
}

/// The digits N and exponent e10 of an exact rational q ≠ 0 rounded to P significant digits:
/// q ≈ N·10^(e10 − P + 1), 10^(P−1) ≤ |N| < 10^P.
fn round_rational(q: &BigRational, precision: u32) -> (BigInt, i64) {
    let p = i64::from(precision);
    let mut e10 = floor_log10(q);
    loop {
        let n = round_half_even(&scale10(q, p - 1 - e10));
        if n.abs() >= ten_pow(u64::from(precision)) {
            // Rounded up to the next power of 10.
            e10 += 1;
            continue;
        }
        return (n, e10);
    }
}

/// The exact decimal digits of q, if it has at most `precision` significant digits.
fn exact_decimal(q: &BigRational, precision: u32) -> Option<String> {
    if q.is_zero() {
        return Some("0".to_owned());
    }
    // A finite decimal has a denominator 2^a·5^b.
    let mut d = q.denom().clone();
    let (two, five) = (BigInt::from(2), BigInt::from(5));
    let mut k = 0_u64;
    let (mut a, mut b) = (0_u64, 0_u64);
    while d.is_even() {
        d /= &two;
        a += 1;
    }
    while (&d % &five).is_zero() {
        d /= &five;
        b += 1;
    }
    if !d.is_one() {
        return None;
    }
    k += a.max(b);
    let m = (q * BigRational::from_integer(ten_pow(k))).to_integer();
    let digits = m.abs().to_string();
    let significant = digits.trim_end_matches('0').len();
    if significant > usize::try_from(precision).unwrap_or(usize::MAX) {
        return None;
    }
    // m·10^-k, with len(digits) − 1 − k as the exponent of the leading digit.
    let e10 = i64::try_from(digits.len()).unwrap_or(0) - 1 - i64::try_from(k).unwrap_or(0);
    Some(place(&m, e10))
}

/// The decimal of a value that is not an exact short decimal: rounded to P digits, and whether
/// the rounding could not be decided (the value is extremely close to a rounding boundary).
fn rounded_decimal(x: &Number, precision: u32, ctx: &Ctx) -> Result<(String, bool), Error> {
    if let Value::Rational(q) = &x.value {
        if q.is_zero() {
            return Ok(("0".to_owned(), false));
        }
        let (n, e10) = round_rational(q, precision);
        return Ok((place(&n, e10), false));
    }
    let zero = decide::compare_tolerant(x, &Number::zero(), ctx)?;
    if zero.ordering == Ordering::Equal {
        return Ok(("0".to_owned(), true));
    }
    // An estimate of e10, corrected below if it is off or the rounding carries.
    let mut e10 = decide::log10_estimate(x)?;
    let p = i64::from(precision);
    let mut marked = false;
    loop {
        // y = x·10^s has P digits before the point; the candidate is its nearest integer.
        let s = p - 1 - e10;
        let y = scaled(x, s)?;
        // |y| < 10^(P+1), so 4 bits per digit and a few more put the guess within 1 of y.
        let (lo, hi) = decide::approximate(&y, u64::from(precision) * 4 + 16)?;
        let guess = round_half_even(&((lo + hi) / BigRational::from_integer(2.into())));
        let (n, mark) = round_against(&y, &guess, ctx)?;
        let limit = ten_pow(u64::from(precision));
        if n.abs() >= limit {
            e10 += 1;
            continue;
        }
        if n.abs() < ten_pow(u64::from(precision) - 1) {
            e10 -= 1;
            continue;
        }
        marked |= mark;
        return Ok((place(&n, e10), marked));
    }
}

/// x·10^s as a number: an exact rational factor for moderate s, otherwise exp(s·ln 10).
fn scaled(x: &Number, s: i64) -> Result<Number, Error> {
    let ctx = Ctx {
        exact_bits: u64::MAX,
        ..Ctx::default()
    };
    if s.unsigned_abs() <= 20_000 {
        let f = Number::rational(scale10(&BigRational::one(), s));
        return x.mul(&f, &ctx);
    }
    let ln10 = real::ln(&real::integer(10))?;
    let factor = real::exp(&real::mul(&real::integer(s), &ln10)?)?;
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
        // y is in [n − 1/2, n + 1/2]; at an (approximate) boundary, ties go to even.
        if above.ordering == Ordering::Equal && n.is_odd() {
            return Ok((n + 1, above.marked));
        }
        if below.ordering == Ordering::Equal && n.is_odd() {
            return Ok((n - 1, below.marked));
        }
        return Ok((n, above.marked || below.marked));
    }
}

fn constant_text(k: &Constant) -> String {
    match k {
        Constant::Pi => "π".to_owned(),
        Constant::Sqrt(n) => format!("√{n}"),
        Constant::Exp(r) if r.is_one() => "e".to_owned(),
        // An integer exponent as is, any other as a fraction (§3.1.2).
        Constant::Exp(r) if r.is_integer() => format!("e^{}", r.to_integer()),
        Constant::Exp(r) => format!("e^({}/{})", r.numer(), r.denom()),
        Constant::Ln(n) => format!("ln({n})"),
    }
}

/// The form c·K as text (§3.2.1).
fn form_text(c: &BigRational, k: &Constant) -> String {
    let k = constant_text(k);
    let letter = k.starts_with(|ch: char| ch.is_alphabetic() && ch != 'π');
    let space = if letter { " " } else { "" };
    if c.is_one() {
        return k;
    }
    if *c == -BigRational::one() {
        return format!("-{k}");
    }
    // An integer coefficient is written in front; any other as a fraction (§3.2.1).
    if c.is_integer() {
        return format!("{}{space}{k}", c.to_integer());
    }
    let p = c.numer();
    let numerator = if p.is_one() {
        k
    } else if *p == -BigInt::one() {
        format!("-{k}")
    } else {
        format!("{p}{space}{k}")
    };
    format!("{numerator}/{}", c.denom())
}

/// A value in the result format (§3.2.1), and whether rounding it could not be decided (the
/// value is then marked, §3.1.3).
pub(crate) fn result(x: &Number, style: Style, ctx: &Ctx) -> Result<(String, bool), Error> {
    match &x.value {
        Value::Rational(q) => {
            if style.fraction && !x.marked {
                return Ok((q.to_string(), false));
            }
            if !x.marked
                && let Some(d) = exact_decimal(q, style.precision)
            {
                return Ok((d, false));
            }
            if style.fraction {
                return Ok((format!("≈ {q}"), false));
            }
            let (d, marked) = rounded_decimal(x, style.precision, ctx)?;
            Ok((format!("≈ {d}"), marked))
        }
        Value::Form(c, k) => {
            let (d, marked) = rounded_decimal(x, style.precision, ctx)?;
            Ok((format!("{} ≈ {d}", form_text(c, k)), marked))
        }
        Value::Real(_) => {
            let (d, marked) = rounded_decimal(x, style.precision, ctx)?;
            Ok((format!("≈ {d}"), marked))
        }
    }
}

/// A short rendering for messages: `got -4`, `got 2.5`, `got 2√2`, `got ≈ 0.8414709848`.
pub(crate) fn brief(x: &Number, ctx: &Ctx) -> String {
    let style = Style::default();
    match &x.value {
        Value::Rational(q) => exact_decimal(q, style.precision).unwrap_or_else(|| q.to_string()),
        Value::Form(c, k) => form_text(c, k),
        Value::Real(_) => rounded_decimal(x, style.precision, ctx)
            .map_or_else(|_| "a computed value".to_owned(), |(d, _)| format!("≈ {d}")),
    }
}
