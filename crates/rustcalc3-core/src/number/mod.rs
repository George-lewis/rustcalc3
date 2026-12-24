//! Numbers: exact rationals, forms, computed reals and complex numbers (spec §3.1–§3.2,
//! decision 0003, §3.10).
//!
//! [`Number`] is opaque outside this module. Each operation produces the most exact kind it
//! can, by the rules of spec §3.1.1 (`ops.rs`). Decisions about computed reals are bounded by
//! `compare_digits` (`decide.rs`), and values are shown by the rules of §3.2 (`format.rs`).

// Numeric code names its values as the formulas in its comments do (x, m, e, r, w).
#![allow(clippy::many_single_char_names)]

pub(crate) mod big;
mod complex;
mod decide;
mod fixed;
mod form;
mod format;
mod ops;
mod radix;
#[cfg(test)]
mod radix_tests;
mod rational;
pub(crate) mod real;

pub(crate) use form::Constant;
pub(crate) use format::{Parts, Style};
pub(crate) use real::TooComplex;

use crate::number::big::{BigInt, Bits};
use crate::number::big::{BigRational, Fraction};
use crate::settings;
use num_traits::{One, Signed, ToPrimitive, Zero};
use real::Real;

/// The settings the number engine reads (spec §3.9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Ctx {
    /// The size limit for rationals and form coefficients, in bits.
    pub exact_bits: u64,
    /// Digits computed before a decision counts as undecidable.
    pub compare_digits: u32,
    /// `compare strict`: an undecidable decision is an error instead of being marked.
    pub strict: bool,
    /// `complex on`: a real function outside its real domain gives a complex result
    /// (spec §3.10).
    pub complex: bool,
}

impl Default for Ctx {
    fn default() -> Self {
        Self {
            exact_bits: 65_536,
            compare_digits: 100,
            strict: false,
            complex: false,
        }
    }
}

/// A number (spec §3.1), real or complex (§3.10), with the *approximately decided* mark
/// (§3.1.3).
#[derive(Clone, Debug)]
pub(crate) struct Number {
    value: Value,
    marked: bool,
}

/// A number's value borrowed for matching: a form's coefficient and constant as references,
/// although they are boxed.
#[derive(Clone, Copy)]
enum View<'a> {
    Rational(&'a BigRational),
    Form(&'a BigRational, &'a Constant),
    Real(&'a Real),
    Complex(&'a (Number, Number)),
}

#[derive(Clone, Debug)]
enum Value {
    Rational(BigRational),
    /// coefficient × constant; the coefficient is never 0. Boxed: most numbers are plain
    /// rationals, and every number would otherwise carry a form's size (`View` reads it).
    Form(Box<(BigRational, Constant)>),
    Real(Real),
    /// re + im·i. Neither part is complex, and im is never exactly 0: such a value is real.
    Complex(Box<(Number, Number)>),
}

/// Why an operation failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Error {
    /// An exact result would pass `limits.exact_digits`, which is `limit` bits; it would need
    /// about `needed` bits, if that is known.
    SizeLimit {
        limit: u64,
        needed: Option<u64>,
    },
    /// No real result (spec §4). `note` is set when the decision was approximate.
    Domain {
        message: String,
        note: Option<String>,
    },
    /// No real result, but `complex on` would give a complex one (spec §3.10).
    NotReal {
        message: String,
        note: Option<String>,
    },
    /// Strict mode: the two sides agree to this many digits.
    Undecidable(u32),
    TooComplex(TooComplex),
    /// The user cancelled the statement (spec §5.3).
    Interrupted,
}

impl From<rational::SizeLimit> for Error {
    fn from(e: rational::SizeLimit) -> Self {
        Error::SizeLimit {
            limit: e.0,
            needed: e.1,
        }
    }
}

impl From<TooComplex> for Error {
    fn from(e: TooComplex) -> Self {
        Error::TooComplex(e)
    }
}

impl From<real::EvalError> for Error {
    fn from(e: real::EvalError) -> Self {
        match e {
            real::EvalError::TooComplex(e) => Error::TooComplex(e),
            real::EvalError::Interrupted => Error::Interrupted,
        }
    }
}

impl Error {
    pub(crate) fn domain(message: impl Into<String>) -> Self {
        Error::Domain {
            message: message.into(),
            note: None,
        }
    }

    /// The message of spec §6.1.
    pub(crate) fn message(&self) -> String {
        match self {
            Error::SizeLimit { limit, needed } => {
                let most = settings::bits_to_digits_floor(*limit);
                match needed {
                    Some(bits) => format!(
                        "the result would have about {} digits, more than limits.exact_digits \
                         allows ({most})",
                        settings::bits_to_digits(*bits)
                    ),
                    None => format!(
                        "the result would have more digits than limits.exact_digits allows \
                         ({most})"
                    ),
                }
            }
            Error::Domain { message, .. } | Error::NotReal { message, .. } => message.clone(),
            Error::Undecidable(digits) => format!(
                "cannot decide whether the two sides are equal (they agree to {digits} digits)"
            ),
            Error::Interrupted => "interrupted".to_owned(),
            Error::TooComplex(reason) => {
                let most = real::limits();
                let why = match reason {
                    TooComplex::Depth => format!(
                        "it nests more than {} operations deep (limits.real_depth)",
                        most.depth
                    ),
                    TooComplex::Nodes => format!(
                        "it is built from more than {} operations (limits.real_size)",
                        most.nodes
                    ),
                    TooComplex::Precision => format!(
                        "a step needs more than {} digits (limits.work_digits)",
                        settings::bits_to_digits_floor(most.step_bits.unsigned_abs())
                    ),
                    TooComplex::Size => format!(
                        "written out it needs more than {} digits (limits.written_digits)",
                        settings::bits_to_digits_floor(most.number_bits)
                    ),
                };
                format!("this value is too complex to compute: {why}")
            }
        }
    }
}

pub(crate) type Outcome = Result<Number, Error>;

impl Number {
    /// The value for matching (see `View`).
    fn view(&self) -> View<'_> {
        match &self.value {
            Value::Rational(r) => View::Rational(r),
            Value::Form(f) => View::Form(&f.0, &f.1),
            Value::Real(x) => View::Real(x),
            Value::Complex(c) => View::Complex(c),
        }
    }

    fn new(value: Value, marked: bool) -> Self {
        Self { value, marked }
    }

    pub(crate) fn rational(q: BigRational) -> Self {
        Self::new(Value::Rational(q), false)
    }

    pub(crate) fn integer(n: impl Into<BigInt>) -> Self {
        Self::rational(BigRational::from_integer(n.into()))
    }

    pub(crate) fn zero() -> Self {
        Self::rational(BigRational::zero())
    }

    pub(crate) fn one() -> Self {
        Self::rational(BigRational::one())
    }

    /// c·K, normalised: a zero coefficient gives 0, and `e^0` gives the coefficient.
    pub(crate) fn form(c: BigRational, k: Constant) -> Self {
        if c.is_zero() {
            return Self::zero();
        }
        match k {
            Constant::Exp(r) if r.is_zero() => Self::rational(c),
            k => Self::new(Value::Form(Box::new((c, k))), false),
        }
    }

    fn real(x: Real) -> Self {
        Self::new(Value::Real(x), false)
    }

    pub(crate) fn pi() -> Self {
        Self::form(BigRational::one(), Constant::Pi)
    }

    pub(crate) fn tau() -> Self {
        Self::form(BigRational::from_integer(2.into()), Constant::Pi)
    }

    pub(crate) fn e() -> Self {
        Self::form(BigRational::one(), Constant::Exp(BigRational::one()))
    }

    /// φ = (1 + √5)/2: a computed real, because it is a sum (spec §3.1.2).
    pub(crate) fn phi() -> Outcome {
        let root5 = real::sqrt(&real::integer(5))?;
        let sum = real::add(&real::integer(1), &root5)?;
        Ok(Self::real(real::scale(&sum, -1)?))
    }

    pub(crate) fn is_marked(&self) -> bool {
        self.marked
    }

    /// The same value, marked if `mark` is set.
    #[must_use]
    pub(crate) fn marked_if(mut self, mark: bool) -> Self {
        self.marked |= mark;
        self
    }

    /// The exact rational value, if this is a rational.
    pub(crate) fn as_rational(&self) -> Option<&BigRational> {
        match self.view() {
            View::Rational(q) => Some(q),
            _ => None,
        }
    }

    /// The parts of the result format (spec §3.2.1), for a caller that adds units to each.
    pub(crate) fn parts(&self, style: Style, ctx: &Ctx) -> Result<Parts, Error> {
        format::parts(self, style, ctx)
    }

    /// The value rounded to `precision` digits, without `≈` (spec §5.10, `{ans}`).
    pub(crate) fn compact(
        &self,
        precision: u32,
        scientific: bool,
        power: bool,
        ctx: &Ctx,
    ) -> Result<String, Error> {
        format::compact(self, precision, scientific, power, ctx)
    }

    /// ⌊log10 |x|⌋ of the value as shown, after rounding to P digits; `None` for 0.
    pub(crate) fn shown_exponent(&self, style: Style, ctx: &Ctx) -> Result<Option<i64>, Error> {
        format::shown_exponent(self, style, ctx)
    }

    /// The value in another base (spec §3.2.3).
    pub(crate) fn in_radix(
        &self,
        radix: u32,
        precision: u32,
        ctx: &Ctx,
    ) -> Result<radix::Shown, Error> {
        radix::show(self, radix, precision, ctx)
    }

    /// The value rounded to P digits in another base, in the usual form or in scientific
    /// notation (spec §5.10.1).
    pub(crate) fn compact_in_radix(
        &self,
        radix: u32,
        precision: u32,
        scientific: bool,
        ctx: &Ctx,
    ) -> Result<String, Error> {
        radix::compact(self, radix, precision, scientific, ctx)
    }

    /// The value as shown: exact, or rounded to P digits.
    pub(crate) fn shown_value(&self, style: Style, ctx: &Ctx) -> Result<BigRational, Error> {
        format::shown_value(self, style, ctx)
    }

    /// True if this is exactly 1 and not marked.
    pub(crate) fn is_exactly_one(&self) -> bool {
        !self.marked && self.as_rational().is_some_and(One::is_one)
    }

    /// True if this is exactly 0.
    pub(crate) fn is_exactly_zero(&self) -> bool {
        self.as_rational().is_some_and(Zero::is_zero)
    }

    /// A short rendering for messages (`got -4`).
    pub(crate) fn brief(&self, ctx: &Ctx) -> String {
        format::brief(self, ctx)
    }

    /// The integer this is equal to, if it is one, and whether that was decided approximately.
    pub(crate) fn to_integer(&self, ctx: &Ctx) -> Result<Option<(BigInt, bool)>, Error> {
        decide::integer(self, ctx)
    }

    /// The value of a decimal literal: `digits` × 10^`exponent` (spec §2.2.2), checked against
    /// the size limit before it is computed.
    pub(crate) fn decimal(digits: &str, exponent: &BigInt, limit: u64) -> Outcome {
        let digits = digits.trim_start_matches('0');
        let significant = digits.trim_end_matches('0');
        if significant.is_empty() {
            return Ok(Self::zero());
        }
        let exponent = exponent + (digits.len() - significant.len());
        let mantissa: BigInt = significant.parse().unwrap_or_default();
        // 10^k has more than 3.32·k bits; refuse before building it.
        let k = dashu_base::UnsignedAbs::unsigned_abs(&exponent)
            .to_u64()
            .unwrap_or(u64::MAX);
        let mantissa_bits = mantissa.bits();
        #[allow(clippy::cast_precision_loss)]
        let power_bits = k as f64 * std::f64::consts::LOG2_10;
        #[allow(clippy::cast_precision_loss)]
        let room = (limit + mantissa_bits) as f64;
        if power_bits > room + 1.0 {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            return Err(Error::SizeLimit {
                limit,
                needed: Some(power_bits as u64),
            });
        }
        let power = num_traits::pow(BigInt::from(10), usize::try_from(k).unwrap_or(0));
        let q = if exponent.is_negative() {
            BigRational::new(mantissa, power)
        } else {
            BigRational::from_integer(mantissa * power)
        };
        rational::check_size(limit, &q)?;
        Ok(Self::rational(q))
    }

    /// The value of a based literal (spec §2.2.2): `int.frac` in base `radix`, lowercase digits.
    pub(crate) fn based(radix: u32, int: &str, frac: &str, limit: u64) -> Outcome {
        let digits = format!("{int}{frac}");
        let digits = if digits.is_empty() { "0" } else { &digits };
        let n = BigInt::from_str_radix(digits, radix).unwrap_or_default();
        let scale = num_traits::pow(BigInt::from(radix), frac.len());
        let q = BigRational::new(n, scale);
        rational::check_size(limit, &q)?;
        Ok(Self::rational(q))
    }

    /// The value as a computed real. Complex values have none: the operations that take them
    /// handle them before they get here.
    fn to_real(&self) -> Result<Real, Error> {
        match self.view() {
            View::Rational(q) => Ok(real::rational(q.clone())),
            View::Form(c, k) => {
                let k = k.to_real()?;
                if c.is_one() {
                    Ok(k)
                } else {
                    Ok(real::mul(&real::rational(c.clone()), &k)?)
                }
            }
            View::Real(x) => Ok(x.clone()),
            View::Complex(_) => Err(Error::domain(format!(
                "this needs a real number, got {}",
                format::brief(self, &Ctx::default())
            ))),
        }
    }
}

#[cfg(test)]
mod oracle;
#[cfg(test)]
mod tests;
