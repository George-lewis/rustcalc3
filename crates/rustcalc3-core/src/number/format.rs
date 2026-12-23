//! Showing numbers (spec §3.2.1): the result format, forms and fraction display.

use super::decide;
use super::real;
use super::{Constant, Ctx, Error, Number, Value};
use crate::number::big::{BigInt, Bits};
use crate::number::big::{BigRational, Fraction};
use num_integer::Integer;
use num_traits::{One, Signed, Zero};
use std::cmp::Ordering;

/// How results are shown: `precision` *P* and `display` (§3.9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Style {
    /// Significant digits, 1–1000.
    pub precision: u32,
    /// `display fraction`.
    pub fraction: bool,
    /// `exponent power`: `1.2×10⁵` in place of `1.2e5`.
    pub power: bool,
    /// The `polar` setting: how complex numbers are shown (spec §3.10.4).
    pub polar: Polar,
}

pub(crate) use crate::Polar;

impl Default for Style {
    fn default() -> Self {
        Self {
            precision: 10,
            fraction: false,
            power: false,
            polar: Polar::Off,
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
/// of §3.2.1, with trailing zeros removed; with `power`, the exponent as `×10ⁿ`.
fn place(n: &BigInt, e10: i64, power: bool) -> String {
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
        scientific(sign, digits, e10, power)
    }
}

/// `d.ddde<exponent>`, or with `power` `d.ddd×10<superscript>` (setting `exponent`, §3.9),
/// from the significant digits without trailing zeros.
fn scientific(sign: &str, digits: &str, e10: i64, power: bool) -> String {
    let (first, rest) = digits.split_at(1);
    let exponent = if power {
        let digits = e10.unsigned_abs().to_string();
        format!(
            "×10{}",
            crate::syntax::render::superscript(e10 < 0, &digits)
        )
    } else {
        format!("e{e10}")
    };
    if rest.is_empty() {
        format!("{sign}{first}{exponent}")
    } else {
        format!("{sign}{first}.{rest}{exponent}")
    }
}

/// The value rounded to `precision` significant digits, without `≈`: in the notation of the
/// result format (§3.2.1), or with `scientific` always in scientific notation; with `power`,
/// the exponent as `×10ⁿ`. For a short rendering of `$ans` (spec §5.10).
pub(crate) fn compact(
    x: &Number,
    precision: u32,
    scientific_notation: bool,
    power: bool,
    ctx: &Ctx,
) -> Result<String, Error> {
    if x.is_complex() {
        return super::complex::compact(x, precision, scientific_notation, power, ctx);
    }
    Ok(match rounded(x, precision, ctx)? {
        Some((n, e10, _)) if scientific_notation => {
            let sign = if n.is_negative() { "-" } else { "" };
            let all = n.abs().to_string();
            let digits = all.trim_end_matches('0');
            scientific(
                sign,
                if digits.is_empty() { "0" } else { digits },
                e10,
                power,
            )
        }
        Some((n, e10, _)) => place(&n, e10, power),
        None => "0".to_owned(),
    })
}

/// ⌊log10 |q|⌋ for q ≠ 0.
fn floor_log10(q: &BigRational) -> i64 {
    // Integers only: |n|/d < 10^k is |n| < d·10^k, or |n|·10^-k < d; no fraction is reduced.
    let (n, d) = (q.numer().abs(), q.denom());
    let below = |k: i64| {
        let p = ten_pow(k.unsigned_abs());
        if k >= 0 { n < d * p } else { &n * p < *d }
    };
    // Estimate from the bit sizes, then correct.
    let bits = i64::try_from(n.bits()).unwrap_or(0) - i64::try_from(d.bits()).unwrap_or(0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    let mut e = (bits as f64 * std::f64::consts::LOG10_2).floor() as i64;
    loop {
        if below(e) {
            e -= 1;
        } else if !below(e + 1) {
            e += 1;
        } else {
            return e;
        }
    }
}

/// num/den (den > 0) rounded to the nearest integer, ties to even.
fn nearest_even(num: &BigInt, den: &BigInt) -> BigInt {
    let (n, r) = num.div_mod_floor(den);
    // 0 ≤ r < den: compare r with den/2 as 2r with den.
    match (r << 1).cmp(den) {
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

/// Rounds to nearest integer, ties to even.
pub(super) fn round_half_even(q: &BigRational) -> BigInt {
    nearest_even(q.numer(), q.denom())
}

/// The digits N and exponent e10 of an exact rational q ≠ 0 rounded to P significant digits:
/// q ≈ N·10^(e10 − P + 1), 10^(P−1) ≤ |N| < 10^P.
fn round_rational(q: &BigRational, precision: u32) -> (BigInt, i64) {
    let p = i64::from(precision);
    let mut e10 = floor_log10(q);
    loop {
        // q·10^k as a numerator and denominator, so that the huge product is never reduced.
        let k = p - 1 - e10;
        let scale = ten_pow(k.unsigned_abs());
        let n = if k >= 0 {
            nearest_even(&(q.numer() * scale), q.denom())
        } else {
            nearest_even(q.numer(), &(q.denom() * scale))
        };
        if n.abs() >= ten_pow(u64::from(precision)) {
            // Rounded up to the next power of 10.
            e10 += 1;
            continue;
        }
        return (n, e10);
    }
}

/// The exact decimal digits of q, if it has at most `precision` significant digits.
fn exact_decimal(q: &BigRational, precision: u32, power: bool) -> Option<String> {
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
    // d = 2^a·5^b divides 10^k, so the product is an integer: no fraction to reduce.
    let m = q.numer() * ten_pow(k) / q.denom();
    // m has at least ⌊(bits − 1)·log10 2⌋ + 1 digits, and at most as many trailing zeros as
    // trailing zero bits (10^t | m needs 2^t | m). Refuse before writing out a long m.
    let bits = m.bits();
    let zero_bits = m.trailing_zeros().map_or(0, |z| z as u64);
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )]
    let min_digits = ((bits.saturating_sub(1)) as f64 * std::f64::consts::LOG10_2) as u64 + 1;
    if min_digits.saturating_sub(zero_bits) > u64::from(precision) + 1 {
        return None;
    }
    let digits = m.abs().to_string();
    let significant = digits.trim_end_matches('0').len();
    if significant > usize::try_from(precision).unwrap_or(usize::MAX) {
        return None;
    }
    // m·10^-k, with len(digits) − 1 − k as the exponent of the leading digit.
    let e10 = i64::try_from(digits.len()).unwrap_or(0) - 1 - i64::try_from(k).unwrap_or(0);
    Some(place(&m, e10, power))
}

/// A value ≠ 0 that is not an exact short decimal, rounded to P significant digits: N and e10
/// with value ≈ N·10^(e10 − P + 1), and whether the rounding could not be decided (the value is
/// extremely close to a rounding boundary). `None` if the value is 0.
fn rounded(x: &Number, precision: u32, ctx: &Ctx) -> Result<Option<(BigInt, i64, bool)>, Error> {
    if let Value::Rational(q) = &x.value {
        if q.is_zero() {
            return Ok(None);
        }
        let (n, e10) = round_rational(q, precision);
        return Ok(Some((n, e10, false)));
    }
    let zero = decide::compare_tolerant(x, &Number::zero(), ctx)?;
    if zero.ordering == Ordering::Equal {
        return Ok(None);
    }
    // An estimate of e10, corrected below if it is off or the rounding carries.
    let mut e10 = decide::log10_estimate(x)?;
    let p = i64::from(precision);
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
        return Ok(Some((n, e10, mark)));
    }
}

/// The decimal of a value that is not an exact short decimal: rounded to P digits, and whether
/// the rounding could not be decided.
fn rounded_decimal(x: &Number, style: Style, ctx: &Ctx) -> Result<(String, bool), Error> {
    let zero_marked = !matches!(x.value, Value::Rational(_));
    Ok(match rounded(x, style.precision, ctx)? {
        Some((n, e10, marked)) => (place(&n, e10, style.power), marked),
        None => ("0".to_owned(), zero_marked),
    })
}

/// The value as the result format shows it: exact if it is shown exactly, otherwise rounded to
/// P digits. `999.9996` at P = 4 gives 1000.
pub(crate) fn shown_value(x: &Number, style: Style, ctx: &Ctx) -> Result<BigRational, Error> {
    x.need_real("this", ctx)?;
    if let Value::Rational(q) = &x.value
        && !x.marked
        && (style.fraction || exact_decimal(q, style.precision, style.power).is_some())
    {
        return Ok(q.clone());
    }
    let p = i64::from(style.precision);
    Ok(match rounded(x, style.precision, ctx)? {
        Some((n, e10, _)) => scale10(&BigRational::from_integer(n), e10 - p + 1),
        None => BigRational::zero(),
    })
}

/// ⌊log10 |shown value|⌋: the decimal exponent of the value as the result format shows it,
/// after rounding to P digits, so that 999.9996 at P = 4 gives 3. `None` for 0.
pub(crate) fn shown_exponent(x: &Number, style: Style, ctx: &Ctx) -> Result<Option<i64>, Error> {
    x.need_real("this", ctx)?;
    if let Value::Rational(q) = &x.value
        && !x.marked
    {
        if q.is_zero() {
            return Ok(None);
        }
        if style.fraction || exact_decimal(q, style.precision, style.power).is_some() {
            return Ok(Some(floor_log10(q)));
        }
    }
    Ok(rounded(x, style.precision, ctx)?.map(|(_, e10, _)| e10))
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

/// A value in the result format (§3.2.1): the exact part (an exact decimal, fraction or form)
/// and the rounded part, without `≈`; at least one is present. Also whether rounding could not
/// be decided (the value is then marked, §3.1.3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Parts {
    pub exact: Option<String>,
    pub approx: Option<String>,
    pub marked: bool,
}

impl Parts {
    /// `exact`, `≈ approx` or `exact ≈ approx`, with `suffix` after each part.
    pub(crate) fn join(&self, suffix: &str) -> String {
        match (&self.exact, &self.approx) {
            (Some(e), Some(a)) => format!("{e}{suffix} ≈ {a}{suffix}"),
            (Some(e), None) => format!("{e}{suffix}"),
            (None, Some(a)) => format!("≈ {a}{suffix}"),
            (None, None) => String::new(),
        }
    }
}

pub(crate) fn parts(x: &Number, style: Style, ctx: &Ctx) -> Result<Parts, Error> {
    let only = |exact: Option<String>, approx: Option<String>, marked| Parts {
        exact,
        approx,
        marked,
    };
    match &x.value {
        Value::Rational(q) => {
            if style.fraction && !x.marked {
                return Ok(only(Some(q.to_string()), None, false));
            }
            if !x.marked
                && let Some(d) = exact_decimal(q, style.precision, style.power)
            {
                return Ok(only(Some(d), None, false));
            }
            if style.fraction {
                return Ok(only(None, Some(q.to_string()), false));
            }
            let (d, marked) = rounded_decimal(x, style, ctx)?;
            Ok(only(None, Some(d), marked))
        }
        Value::Form(c, k) => {
            let (d, marked) = rounded_decimal(x, style, ctx)?;
            Ok(only(Some(form_text(c, k)), Some(d), marked))
        }
        Value::Real(_) => {
            let (d, marked) = rounded_decimal(x, style, ctx)?;
            Ok(only(None, Some(d), marked))
        }
        Value::Complex(_) => super::complex::parts(x, style, ctx),
    }
}

/// A value in the result format (§3.2.1), and whether rounding it could not be decided. Output
/// goes through [`parts`], which leaves room for units.
#[cfg(test)]
pub(crate) fn result(x: &Number, style: Style, ctx: &Ctx) -> Result<(String, bool), Error> {
    let p = parts(x, style, ctx)?;
    Ok((p.join(""), p.marked))
}

/// A short rendering for messages: `got -4`, `got 2.5`, `got 2√2`, `got ≈ 0.8414709848`.
pub(crate) fn brief(x: &Number, ctx: &Ctx) -> String {
    let style = Style::default();
    match &x.value {
        Value::Rational(q) => {
            exact_decimal(q, style.precision, style.power).unwrap_or_else(|| q.to_string())
        }
        Value::Form(c, k) => form_text(c, k),
        Value::Real(_) => rounded_decimal(x, style, ctx)
            .map_or_else(|_| "a computed value".to_owned(), |(d, _)| format!("≈ {d}")),
        Value::Complex(_) => super::complex::brief(x, ctx),
    }
}
