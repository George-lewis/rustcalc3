//! Numbers: exact rationals, forms and computed reals (spec §3.1–§3.2, decision 0003).
//!
//! [`Number`] is opaque outside this module. Each operation produces the most exact kind it
//! can, by the rules of spec §3.1.1 (`ops.rs`). Decisions about computed reals are bounded by
//! `compare_digits` (`decide.rs`), and values are shown by the rules of §3.2 (`format.rs`).

// Numeric code names its values as the formulas in its comments do (x, m, e, r, w).
#![allow(clippy::many_single_char_names)]

mod decide;
mod fixed;
mod form;
mod format;
mod ops;
mod rational;
pub(crate) mod real;

pub(crate) use form::Constant;
pub(crate) use real::TooComplex;

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Zero};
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
}

impl Default for Ctx {
    fn default() -> Self {
        Self {
            exact_bits: 65_536,
            compare_digits: 100,
            strict: false,
        }
    }
}

/// A real number (spec §3.1), with the *approximately decided* mark (§3.1.3).
#[derive(Clone, Debug)]
pub(crate) struct Number {
    value: Value,
    marked: bool,
}

#[derive(Clone, Debug)]
enum Value {
    Rational(BigRational),
    /// coefficient × constant; the coefficient is never 0.
    Form(BigRational, Constant),
    Real(Real),
}

/// Why an operation failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Error {
    /// The result could pass `exact_bits` (the limit is given).
    SizeLimit(u64),
    /// No real result (spec §4). `note` is set when the decision was approximate.
    Domain {
        message: String,
        note: Option<String>,
    },
    /// Strict mode: the two sides agree to this many digits.
    Undecidable(u32),
    TooComplex(TooComplex),
}

impl From<rational::SizeLimit> for Error {
    fn from(e: rational::SizeLimit) -> Self {
        Error::SizeLimit(e.0)
    }
}

impl From<TooComplex> for Error {
    fn from(e: TooComplex) -> Self {
        Error::TooComplex(e)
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
            Error::SizeLimit(bits) => format!("result would exceed {bits} bits"),
            Error::Domain { message, .. } => message.clone(),
            Error::Undecidable(digits) => format!(
                "cannot decide whether the two sides are equal (they agree to {digits} digits)"
            ),
            Error::TooComplex(reason) => {
                let why = match reason {
                    TooComplex::Depth => format!("more than {} levels deep", real::MAX_DEPTH),
                    TooComplex::Nodes => format!("more than {} operations", real::MAX_NODES),
                    TooComplex::Precision => format!(
                        "it needs more than {} bits of precision",
                        real::MAX_STEP_BITS
                    ),
                };
                format!("this value is too complex to compute ({why})")
            }
        }
    }
}

pub(crate) type Outcome = Result<Number, Error>;

impl Number {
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
            k => Self::new(Value::Form(c, k), false),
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
        match &self.value {
            Value::Rational(q) => Some(q),
            _ => None,
        }
    }

    /// The value as a computed real.
    fn to_real(&self) -> Result<Real, TooComplex> {
        match &self.value {
            Value::Rational(q) => Ok(real::rational(q.clone())),
            Value::Form(c, k) => {
                let k = k.to_real()?;
                if c.is_one() {
                    Ok(k)
                } else {
                    real::mul(&real::rational(c.clone()), &k)
                }
            }
            Value::Real(x) => Ok(x.clone()),
        }
    }
}

#[cfg(test)]
mod oracle;
#[cfg(test)]
mod tests;
