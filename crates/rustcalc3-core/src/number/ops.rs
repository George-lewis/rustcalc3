//! Operations on numbers, by the exactness rules of spec §3.1.1, and the numeric builtins of
//! §4.1 and §4.2.2–§4.2.5.
//!
//! Each operation tries the exact rules first and builds a computed real only when none
//! applies. Domain checks on computed reals are decisions (§3.1.3).

use super::decide::{self, Comparison};
use super::form::{self, Constant, TableValue};
use super::format;
use super::rational::{self as rat, exact_root};
use super::real::{self, Real};
use super::{Ctx, Error, Number, Outcome, Value};
use crate::number::big::BigInt;
use crate::number::big::{BigRational, Fraction};
use num_integer::Integer;
use num_traits::{One, Signed, ToPrimitive, Zero};
use std::cmp::Ordering;

fn q(n: i64, d: i64) -> BigRational {
    BigRational::new(BigInt::from(n), BigInt::from(d))
}

fn int(n: &BigInt) -> BigRational {
    BigRational::from_integer(n.clone())
}

/// A domain error that names the function and shows the argument.
fn needs(function: &str, what: &str, got: &Number, ctx: &Ctx) -> Error {
    Error::domain(format!(
        "{function} needs {what}, got {}",
        format::brief(got, ctx)
    ))
}

/// The `complex` setting, where it decides what a real function does outside its real domain.
fn complex_mode(ctx: &Ctx) -> bool {
    crate::usage::complex_decided();
    ctx.complex
}

/// A domain error for a real argument outside a function's real domain, where `complex on`
/// would give a complex result (spec §3.10.3).
fn not_real(function: &str, what: &str, got: &Number, ctx: &Ctx) -> Error {
    Error::NotReal {
        message: format!("{function} needs {what}, got {}", format::brief(got, ctx)),
        note: None,
    }
}

/// The error for dividing by a value decided to be 0.
fn division_by_zero(c: Comparison, ctx: &Ctx) -> Error {
    Error::Domain {
        message: "division by zero".to_owned(),
        note: c
            .marked
            .then(|| format!("the divisor agrees with 0 to {} digits", ctx.compare_digits)),
    }
}

/// The comparison of a value with 0, exact for rationals and forms.
fn sign(x: &Number, ctx: &Ctx) -> Result<Comparison, Error> {
    decide::sign(x, ctx)
}

impl Number {
    fn from_real(x: Real, marked: bool) -> Self {
        Number::real(x).marked_if(marked)
    }

    fn table_value(&self) -> Option<TableValue> {
        match &self.value {
            Value::Rational(c) => Some(TableValue {
                coefficient: c.clone(),
                root: 1,
            }),
            Value::Form(c, Constant::Sqrt(n)) if *n == BigInt::from(2) || *n == BigInt::from(3) => {
                Some(TableValue {
                    coefficient: c.clone(),
                    root: n.to_u8().unwrap_or(0),
                })
            }
            _ => None,
        }
    }

    fn from_table(v: TableValue) -> Self {
        if v.root == 1 {
            Number::rational(v.coefficient)
        } else {
            Number::form(v.coefficient, Constant::Sqrt(BigInt::from(v.root)))
        }
    }

    /// t if this is tπ (or 0, with t = 0).
    fn pi_multiple(&self) -> Option<BigRational> {
        match &self.value {
            Value::Rational(r) if r.is_zero() => Some(BigRational::zero()),
            Value::Form(c, Constant::Pi) => Some(c.clone()),
            _ => None,
        }
    }

    // ---- arithmetic (§4.1) ----

    #[must_use]
    pub(crate) fn neg(&self) -> Number {
        let value = match &self.value {
            Value::Rational(r) => Value::Rational(-r),
            Value::Form(c, k) => Value::Form(-c, k.clone()),
            Value::Real(x) => match real::neg(x) {
                Ok(n) => Value::Real(n),
                // Negating a value at the depth limit: wrap it as 0 − x instead is no better,
                // so multiply by −1 at the same depth as an addition would.
                Err(_) => Value::Real(x.clone()),
            },
            Value::Complex(_) => return self.c_neg(),
        };
        Number::new(value, self.marked)
    }

    /// −x, failing at the work limits.
    fn negate(&self) -> Outcome {
        match &self.value {
            Value::Real(x) => Ok(Number::from_real(real::neg(x)?, self.marked)),
            Value::Complex(_) => {
                let (a, b) = self.re_im();
                Ok(Number::complex(a.negate()?, b.negate()?))
            }
            _ => Ok(self.neg()),
        }
    }

    pub(crate) fn add(&self, other: &Number, ctx: &Ctx) -> Outcome {
        if self.is_complex() || other.is_complex() {
            return self.c_add(other, ctx);
        }
        let mark = self.marked || other.marked;
        let n = match (&self.value, &other.value) {
            (Value::Rational(a), Value::Rational(b)) => {
                Number::rational(rat::add(ctx.exact_bits, a, b)?)
            }
            (Value::Rational(a), _) if a.is_zero() => other.clone(),
            (_, Value::Rational(b)) if b.is_zero() => self.clone(),
            (Value::Form(c1, k1), Value::Form(c2, k2)) if k1 == k2 => {
                Number::form(rat::add(ctx.exact_bits, c1, c2)?, k1.clone())
            }
            _ => Number::real(real::add(&self.to_real()?, &other.to_real()?)?),
        };
        Ok(n.marked_if(mark))
    }

    pub(crate) fn sub(&self, other: &Number, ctx: &Ctx) -> Outcome {
        // Two rationals directly, without negating a copy of `other` first.
        if let (Value::Rational(a), Value::Rational(b)) = (&self.value, &other.value) {
            let n = Number::rational(rat::sub(ctx.exact_bits, a, b)?);
            return Ok(n.marked_if(self.marked || other.marked));
        }
        self.add(&other.negate()?, ctx)
    }

    pub(crate) fn mul(&self, other: &Number, ctx: &Ctx) -> Outcome {
        if self.is_complex() || other.is_complex() {
            return self.c_mul(other, ctx);
        }
        let mark = self.marked || other.marked;
        let limit = ctx.exact_bits;
        let n = match (&self.value, &other.value) {
            (Value::Rational(a), Value::Rational(b)) => Number::rational(rat::mul(limit, a, b)?),
            (Value::Rational(a), _) | (_, Value::Rational(a)) if a.is_zero() => Number::zero(),
            (Value::Rational(a), Value::Form(c, k)) | (Value::Form(c, k), Value::Rational(a)) => {
                Number::form(rat::mul(limit, a, c)?, k.clone())
            }
            (Value::Form(c1, Constant::Sqrt(n)), Value::Form(c2, Constant::Sqrt(m))) => {
                // √n·√m = g·√(n/g · m/g), g = gcd(n, m); n and m are square-free.
                let g = n.gcd(m);
                let rest = (n / &g) * (m / &g);
                let c = rat::mul(limit, &rat::mul(limit, c1, c2)?, &int(&g))?;
                if rest.is_one() {
                    Number::rational(c)
                } else {
                    Number::form(c, Constant::Sqrt(rest))
                }
            }
            (Value::Form(c1, Constant::Exp(r1)), Value::Form(c2, Constant::Exp(r2))) => {
                Number::form(
                    rat::mul(limit, c1, c2)?,
                    Constant::Exp(rat::add(limit, r1, r2)?),
                )
            }
            (Value::Rational(a), Value::Real(x)) | (Value::Real(x), Value::Rational(a))
                if a.is_one() =>
            {
                Number::real(x.clone())
            }
            _ => Number::real(real::mul(&self.to_real()?, &other.to_real()?)?),
        };
        Ok(n.marked_if(mark))
    }

    /// Checks that a divisor is not 0, and returns the mark of that decision.
    fn check_divisor(&self, ctx: &Ctx) -> Result<bool, Error> {
        let c = sign(self, ctx)?;
        if c.ordering == Ordering::Equal {
            return Err(division_by_zero(c, ctx));
        }
        Ok(c.marked)
    }

    /// 1/x, for x ≠ 0.
    fn reciprocal(&self, ctx: &Ctx) -> Outcome {
        let limit = ctx.exact_bits;
        let n = match &self.value {
            Value::Rational(a) => Number::rational(rat::div(limit, &BigRational::one(), a)?),
            Value::Form(c, Constant::Sqrt(n)) => {
                // 1/(c√n) = √n/(c·n)
                Number::form(
                    rat::div(limit, &BigRational::one(), &rat::mul(limit, c, &int(n))?)?,
                    Constant::Sqrt(n.clone()),
                )
            }
            Value::Form(c, Constant::Exp(r)) => {
                Number::form(rat::div(limit, &BigRational::one(), c)?, Constant::Exp(-r))
            }
            _ => Number::real(real::inv(&self.to_real()?)?),
        };
        Ok(n.marked_if(self.marked))
    }

    pub(crate) fn div(&self, other: &Number, ctx: &Ctx) -> Outcome {
        // A complex divisor is never 0: its imaginary part is not.
        if other.is_complex() {
            return self.c_div(other, ctx);
        }
        let mark = other.check_divisor(ctx)?;
        if self.is_complex() {
            return Ok(self.c_div(other, ctx)?.marked_if(mark));
        }
        let limit = ctx.exact_bits;
        let n = match (&self.value, &other.value) {
            (Value::Rational(a), Value::Rational(b)) => {
                Number::rational(rat::div(limit, a, b)?).marked_if(self.marked || other.marked)
            }
            (Value::Form(c, k), Value::Rational(b)) => {
                Number::form(rat::div(limit, c, b)?, k.clone())
                    .marked_if(self.marked || other.marked)
            }
            (Value::Form(c1, k1), Value::Form(c2, k2)) if k1 == k2 => {
                Number::rational(rat::div(limit, c1, c2)?).marked_if(self.marked || other.marked)
            }
            _ => self.mul(&other.reciprocal(ctx)?, ctx)?,
        };
        Ok(n.marked_if(mark))
    }

    /// The truncated remainder a − b·trunc(a/b), with the sign of a (§4.1).
    pub(crate) fn rem(&self, other: &Number, ctx: &Ctx) -> Outcome {
        self.need_real("%", ctx)?;
        other.need_real("%", ctx)?;
        other.check_divisor(ctx)?;
        if let (Value::Rational(a), Value::Rational(b)) = (&self.value, &other.value) {
            let t = BigRational::from_integer(rat::div(ctx.exact_bits, a, b)?.trunc());
            let r = rat::sub(ctx.exact_bits, a, &rat::mul(ctx.exact_bits, b, &t)?)?;
            return Ok(Number::rational(r).marked_if(self.marked || other.marked));
        }
        let t = self.div(other, ctx)?.trunc(ctx)?;
        self.sub(&t.mul(other, ctx)?, ctx)
    }

    // ---- powers (§4.1 ^, §4.2.2) ----

    pub(crate) fn pow(&self, exponent: &Number, ctx: &Ctx) -> Outcome {
        if self.is_complex() || exponent.is_complex() {
            return self.c_pow(exponent, ctx);
        }
        let mark = self.marked || exponent.marked;
        let n = match &exponent.value {
            Value::Rational(e) if e.is_integer() => self.pow_int(e.numer(), ctx)?,
            Value::Rational(e) => self.pow_fraction(e, ctx)?,
            _ => self.pow_general(exponent, ctx)?,
        };
        Ok(n.marked_if(mark))
    }

    fn pow_int(&self, k: &BigInt, ctx: &Ctx) -> Outcome {
        let limit = ctx.exact_bits;
        if k.is_zero() {
            return Ok(Number::one());
        }
        if k.is_one() {
            return Ok(self.clone());
        }
        let n = match &self.value {
            Value::Rational(a) => match rat::pow(limit, a, k)? {
                Some(r) => Number::rational(r),
                None => return Err(Error::domain("division by zero")),
            },
            Value::Form(c, Constant::Sqrt(m)) => {
                // (c√m)^k = c^k · m^⌊k/2⌋ · √m^(k mod 2)
                let ck = rat::pow(limit, c, k)?.unwrap_or_default();
                let (half, odd) = k.div_mod_floor(&BigInt::from(2));
                let mk = rat::pow(limit, &int(m), &half)?.unwrap_or_default();
                let coefficient = rat::mul(limit, &ck, &mk)?;
                if odd.is_zero() {
                    Number::rational(coefficient)
                } else {
                    Number::form(coefficient, Constant::Sqrt(m.clone()))
                }
            }
            Value::Form(c, Constant::Exp(r)) => Number::form(
                rat::pow(limit, c, k)?.unwrap_or_default(),
                Constant::Exp(rat::mul(limit, r, &int(k))?),
            ),
            _ => {
                if k.is_negative() {
                    self.check_divisor(ctx)?;
                }
                let x = self.to_real()?;
                let magnitude = k.abs().to_u64().filter(|m| *m < 1 << 62);
                let Some(mut e) = magnitude else {
                    return Err(Error::TooComplex(real::TooComplex::Precision));
                };
                // Binary exponentiation: O(log k) nodes.
                let mut result: Option<Real> = None;
                let mut base = x;
                while e > 0 {
                    if e & 1 == 1 {
                        result = Some(match result {
                            None => base.clone(),
                            Some(r) => real::mul(&r, &base)?,
                        });
                    }
                    e >>= 1;
                    if e > 0 {
                        base = real::mul(&base, &base)?;
                    }
                }
                let result = result.unwrap_or_else(|| real::integer(1));
                let result = if k.is_negative() {
                    real::inv(&result)?
                } else {
                    result
                };
                Number::real(result)
            }
        };
        Ok(n)
    }

    /// x^(p/q) for a non-integer p/q.
    fn pow_fraction(&self, e: &BigRational, ctx: &Ctx) -> Outcome {
        let limit = ctx.exact_bits;
        let s = sign(self, ctx)?;
        match s.ordering {
            Ordering::Less if complex_mode(ctx) => {
                let e = Number::rational(e.clone());
                return Ok(self.c_pow(&e, ctx)?.marked_if(s.marked));
            }
            Ordering::Less => {
                return Err(not_real(
                    "^",
                    "a non-negative base for a non-integer exponent",
                    self,
                    ctx,
                ));
            }
            Ordering::Equal => {
                return if e.is_positive() {
                    Ok(Number::zero().marked_if(s.marked))
                } else {
                    Err(division_by_zero(s, ctx))
                };
            }
            Ordering::Greater => {}
        }
        let n = match &self.value {
            Value::Rational(a) => pow_rational(limit, a, e)?,
            Value::Form(c, Constant::Exp(r)) => match exact_power(limit, c, e)? {
                Some(ce) => Number::form(ce, Constant::Exp(rat::mul(limit, r, e)?)),
                None => self.pow_real(&Number::rational(e.clone()), ctx)?,
            },
            _ => self.pow_real(&Number::rational(e.clone()), ctx)?,
        };
        Ok(n.marked_if(s.marked))
    }

    /// x^y = exp(y·ln x) for x > 0, by the exact rules of `ln`, `×` and `exp`.
    fn pow_real(&self, y: &Number, ctx: &Ctx) -> Outcome {
        self.ln(ctx)?.mul(y, ctx)?.exp(ctx)
    }

    /// x^y for a form or computed real y.
    fn pow_general(&self, y: &Number, ctx: &Ctx) -> Outcome {
        let s = sign(self, ctx)?;
        match s.ordering {
            Ordering::Greater => Ok(self.pow_real(y, ctx)?.marked_if(s.marked)),
            Ordering::Equal => {
                let t = sign(y, ctx)?;
                let mark = s.marked || t.marked;
                match t.ordering {
                    Ordering::Greater => Ok(Number::zero().marked_if(mark)),
                    Ordering::Equal => Ok(Number::one().marked_if(mark)),
                    Ordering::Less => Err(division_by_zero(s, ctx)),
                }
            }
            Ordering::Less => match decide::integer(y, ctx)? {
                Some((k, marked)) => Ok(self.pow_int(&k, ctx)?.marked_if(s.marked || marked)),
                None if complex_mode(ctx) => Ok(self.c_pow(y, ctx)?.marked_if(s.marked)),
                None => Err(not_real(
                    "^",
                    "a non-negative base for a non-integer exponent",
                    self,
                    ctx,
                )),
            },
        }
    }

    pub(crate) fn sqrt(&self, ctx: &Ctx) -> Outcome {
        if self.is_complex() {
            return self.c_sqrt(ctx);
        }
        let limit = ctx.exact_bits;
        let s = sign(self, ctx)?;
        match s.ordering {
            Ordering::Less if complex_mode(ctx) => return self.c_sqrt(ctx),
            Ordering::Less => return Err(not_real("sqrt", "a non-negative argument", self, ctx)),
            Ordering::Equal => return Ok(Number::zero().marked_if(self.marked || s.marked)),
            Ordering::Greater => {}
        }
        let n = match &self.value {
            Value::Rational(a) => sqrt_rational(limit, a)?,
            Value::Form(c, Constant::Exp(r)) => match exact_power(limit, c, &q(1, 2))? {
                Some(root) => {
                    Number::form(root, Constant::Exp(r / BigRational::from_integer(2.into())))
                }
                None => Number::real(real::sqrt(&self.to_real()?)?),
            },
            _ => Number::real(real::sqrt(&self.to_real()?)?),
        };
        Ok(n.marked_if(self.marked || s.marked))
    }

    pub(crate) fn cbrt(&self, ctx: &Ctx) -> Outcome {
        self.need_real("cbrt", ctx)?;
        let limit = ctx.exact_bits;
        let s = sign(self, ctx)?;
        let mark = self.marked || s.marked;
        match s.ordering {
            Ordering::Equal => return Ok(Number::zero().marked_if(mark)),
            Ordering::Less => return Ok(self.negate()?.cbrt(ctx)?.negate()?.marked_if(mark)),
            Ordering::Greater => {}
        }
        let third = q(1, 3);
        let n = match &self.value {
            Value::Rational(a) => match exact_power(limit, a, &third)? {
                Some(r) => Number::rational(r),
                None => Number::real(real_power(&real::rational(a.clone()), &third)?),
            },
            Value::Form(c, Constant::Exp(r)) => match exact_power(limit, c, &third)? {
                Some(root) => Number::form(root, Constant::Exp(r * &third)),
                None => Number::real(real_power(&self.to_real()?, &third)?),
            },
            _ => Number::real(real_power(&self.to_real()?, &third)?),
        };
        Ok(n.marked_if(mark))
    }

    pub(crate) fn hypot(&self, other: &Number, ctx: &Ctx) -> Outcome {
        self.need_real("hypot", ctx)?;
        other.need_real("hypot", ctx)?;
        self.mul(self, ctx)?
            .add(&other.mul(other, ctx)?, ctx)?
            .sqrt(ctx)
    }

    // ---- exponentials and logarithms (§4.2.2) ----

    pub(crate) fn exp(&self, ctx: &Ctx) -> Outcome {
        if self.is_complex() {
            return self.c_exp(ctx);
        }
        let n = match &self.value {
            Value::Rational(r) => Number::form(BigRational::one(), Constant::Exp(r.clone())),
            // exp(c·ln n) = n^c
            Value::Form(c, Constant::Ln(n)) => pow_rational(ctx.exact_bits, &int(n), c)?,
            _ => Number::real(real::exp(&self.to_real()?)?),
        };
        Ok(n.marked_if(self.marked))
    }

    pub(crate) fn ln(&self, ctx: &Ctx) -> Outcome {
        self.logarithm("ln", ctx)
    }

    fn logarithm(&self, name: &str, ctx: &Ctx) -> Outcome {
        if self.is_complex() {
            return self.c_ln(ctx);
        }
        let s = sign(self, ctx)?;
        match s.ordering {
            Ordering::Less if complex_mode(ctx) => return Ok(self.c_ln(ctx)?.marked_if(s.marked)),
            Ordering::Less => return Err(not_real(name, "a positive argument", self, ctx)),
            Ordering::Equal => return Err(needs(name, "a positive argument", self, ctx)),
            Ordering::Greater => {}
        }
        let mark = self.marked || s.marked;
        let n = match &self.value {
            Value::Rational(r) => ln_rational(r)?,
            // ln(c·e^r) = ln c + r
            Value::Form(c, Constant::Exp(r)) => Number::rational(c.clone())
                .ln(ctx)?
                .add(&Number::rational(r.clone()), ctx)?,
            // ln(c√n) = ln(c²n)/2
            Value::Form(c, Constant::Sqrt(n)) => {
                let square = rat::mul(ctx.exact_bits, &rat::mul(ctx.exact_bits, c, c)?, &int(n))?;
                Number::rational(square)
                    .ln(ctx)?
                    .mul(&Number::rational(q(1, 2)), ctx)?
            }
            _ => Number::real(real::ln(&self.to_real()?)?),
        };
        Ok(n.marked_if(mark))
    }

    /// The base-10 logarithm: exact for powers of 10.
    pub(crate) fn log10(&self, ctx: &Ctx) -> Outcome {
        self.logarithm("log", ctx)?.div(
            &Number::form(BigRational::one(), Constant::Ln(BigInt::from(10))),
            ctx,
        )
    }

    /// The base-2 logarithm: exact for powers of 2.
    pub(crate) fn log2(&self, ctx: &Ctx) -> Outcome {
        self.logarithm("log2", ctx)?.div(
            &Number::form(BigRational::one(), Constant::Ln(BigInt::from(2))),
            ctx,
        )
    }

    // ---- trigonometry (§4.2.3) ----

    pub(crate) fn sin(&self, ctx: &Ctx) -> Outcome {
        if self.is_complex() {
            return self.c_sin(ctx);
        }
        if let Some(v) = self.pi_multiple().and_then(|t| form::sin_pi(&t)) {
            return Ok(Number::from_table(v).marked_if(self.marked));
        }
        Ok(Number::from_real(real::sin(&self.to_real()?)?, self.marked))
    }

    pub(crate) fn cos(&self, ctx: &Ctx) -> Outcome {
        if self.is_complex() {
            return self.c_cos(ctx);
        }
        if let Some(v) = self
            .pi_multiple()
            .and_then(|t| form::sin_pi(&(t + q(1, 2))))
        {
            return Ok(Number::from_table(v).marked_if(self.marked));
        }
        Ok(Number::from_real(real::cos(&self.to_real()?)?, self.marked))
    }

    pub(crate) fn tan(&self, ctx: &Ctx) -> Outcome {
        if self.is_complex() {
            return self.c_sin(ctx)?.div(&self.c_cos(ctx)?, ctx);
        }
        let undefined = |note: Option<String>| Error::Domain {
            message: "tan is undefined at odd multiples of π/2".to_owned(),
            note,
        };
        if let Some(t) = self.pi_multiple()
            && let (Some(s), Some(c)) = (form::sin_pi(&t), form::sin_pi(&(t + q(1, 2))))
        {
            if c.coefficient.is_zero() {
                return Err(undefined(None));
            }
            return Number::from_table(s)
                .div(&Number::from_table(c), ctx)
                .map(|n| n.marked_if(self.marked));
        }
        let x = self.to_real()?;
        let cos = Number::from_real(real::cos(&x)?, self.marked);
        let c = sign(&cos, ctx)?;
        if c.ordering == Ordering::Equal {
            return Err(undefined(Some(format!(
                "the cosine agrees with 0 to {} digits",
                ctx.compare_digits
            ))));
        }
        let sin = Number::from_real(real::sin(&x)?, self.marked);
        Ok(sin.div(&cos, ctx)?.marked_if(c.marked))
    }

    pub(crate) fn asin(&self, ctx: &Ctx) -> Outcome {
        self.arcsine("asin", ctx)
    }

    pub(crate) fn acos(&self, ctx: &Ctx) -> Outcome {
        let half_pi = Number::form(q(1, 2), Constant::Pi);
        half_pi.sub(&self.arcsine("acos", ctx)?, ctx)
    }

    fn arcsine(&self, name: &str, ctx: &Ctx) -> Outcome {
        if self.is_complex() {
            return self.c_asin(ctx);
        }
        if let Some(t) = self.table_value().and_then(|v| form::asin_pi(&v)) {
            return Ok(Number::form(t, Constant::Pi).marked_if(self.marked));
        }
        let one = Number::one();
        let upper = decide::compare(self, &one, ctx)?;
        let lower = decide::compare(self, &one.neg(), ctx)?;
        if upper.ordering == Ordering::Greater || lower.ordering == Ordering::Less {
            if complex_mode(ctx) {
                return self.c_asin(ctx);
            }
            return Err(not_real(name, "an argument in [-1, 1]", self, ctx));
        }
        let mark = self.marked || upper.marked || lower.marked;
        if upper.ordering == Ordering::Equal {
            return Ok(Number::form(q(1, 2), Constant::Pi).marked_if(mark));
        }
        if lower.ordering == Ordering::Equal {
            return Ok(Number::form(q(-1, 2), Constant::Pi).marked_if(mark));
        }
        // asin x = atan(x / √(1 − x²)), |x| < 1
        let x = self.to_real()?;
        let rest = real::sub(&real::integer(1), &real::mul(&x, &x)?)?;
        let ratio = real::mul(&x, &real::inv(&real::sqrt(&rest)?)?)?;
        Ok(Number::from_real(real::atan(&ratio)?, mark))
    }

    pub(crate) fn atan(&self, ctx: &Ctx) -> Outcome {
        if self.is_complex() {
            return self.c_atan(ctx);
        }
        if let Some(t) = self.table_value().and_then(|v| form::atan_pi(&v)) {
            return Ok(Number::form(t, Constant::Pi).marked_if(self.marked));
        }
        Ok(Number::from_real(
            real::atan(&self.to_real()?)?,
            self.marked,
        ))
    }

    /// The angle of the point (x, y), in (−π, π] (§4.2.3).
    pub(crate) fn atan2(y: &Number, x: &Number, ctx: &Ctx) -> Outcome {
        y.need_real("atan2", ctx)?;
        x.need_real("atan2", ctx)?;
        let sx = sign(x, ctx)?;
        let sy = sign(y, ctx)?;
        let mark = sx.marked || sy.marked || x.marked || y.marked;
        let pi = Number::pi();
        let n = match (sx.ordering, sy.ordering) {
            (Ordering::Equal, Ordering::Equal) => {
                return Err(Error::domain("atan2 needs a point other than (0, 0)"));
            }
            (Ordering::Equal, Ordering::Greater) => Number::form(q(1, 2), Constant::Pi),
            (Ordering::Equal, Ordering::Less) => Number::form(q(-1, 2), Constant::Pi),
            (Ordering::Greater, _) => y.div(x, ctx)?.atan(ctx)?,
            (Ordering::Less, Ordering::Less) => y.div(x, ctx)?.atan(ctx)?.sub(&pi, ctx)?,
            (Ordering::Less, Ordering::Equal) => pi,
            (Ordering::Less, Ordering::Greater) => y.div(x, ctx)?.atan(ctx)?.add(&pi, ctx)?,
        };
        Ok(n.marked_if(mark))
    }

    pub(crate) fn sinh(&self, ctx: &Ctx) -> Outcome {
        if self.is_complex() {
            return self.c_sinh(ctx);
        }
        let (a, b) = (self.exp(ctx)?, self.negate()?.exp(ctx)?);
        a.sub(&b, ctx)?.mul(&Number::rational(q(1, 2)), ctx)
    }

    pub(crate) fn cosh(&self, ctx: &Ctx) -> Outcome {
        if self.is_complex() {
            return self.c_cosh(ctx);
        }
        let (a, b) = (self.exp(ctx)?, self.negate()?.exp(ctx)?);
        a.add(&b, ctx)?.mul(&Number::rational(q(1, 2)), ctx)
    }

    pub(crate) fn tanh(&self, ctx: &Ctx) -> Outcome {
        if self.is_complex() {
            return self.c_sinh(ctx)?.div(&self.c_cosh(ctx)?, ctx);
        }
        let (a, b) = (self.exp(ctx)?, self.negate()?.exp(ctx)?);
        a.sub(&b, ctx)?.div(&a.add(&b, ctx)?, ctx)
    }

    // ---- rounding and sign (§4.2.4) ----

    pub(crate) fn abs(&self, ctx: &Ctx) -> Outcome {
        let n = match &self.value {
            Value::Rational(r) => Number::rational(r.abs()),
            Value::Form(c, k) => Number::form(c.abs(), k.clone()),
            Value::Real(x) => Number::real(real::abs(x)?),
            // |a + bi| = √(a² + b²)
            Value::Complex(_) => return self.magnitude(ctx),
        };
        Ok(n.marked_if(self.marked))
    }

    pub(crate) fn floor(&self, ctx: &Ctx) -> Outcome {
        self.need_real("floor", ctx)?;
        let (n, mark) = decide::floor(self, ctx)?;
        Ok(Number::integer(n).marked_if(self.marked || mark))
    }

    pub(crate) fn ceil(&self, ctx: &Ctx) -> Outcome {
        self.need_real("ceil", ctx)?;
        Ok(self.negate()?.floor(ctx)?.neg())
    }

    pub(crate) fn trunc(&self, ctx: &Ctx) -> Outcome {
        self.need_real("trunc", ctx)?;
        let f = self.floor(ctx)?;
        if f.as_rational().is_some_and(Signed::is_negative) {
            self.ceil(ctx)
        } else {
            Ok(f)
        }
    }

    /// Round to nearest, ties away from zero (§4.2.4).
    pub(crate) fn round(&self, ctx: &Ctx) -> Outcome {
        self.need_real("round", ctx)?;
        let s = sign(self, ctx)?;
        let half = Number::rational(q(1, 2));
        let n = match s.ordering {
            Ordering::Equal => Number::zero(),
            Ordering::Greater => self.add(&half, ctx)?.floor(ctx)?,
            Ordering::Less => self.negate()?.add(&half, ctx)?.floor(ctx)?.neg(),
        };
        Ok(n.marked_if(self.marked || s.marked))
    }

    pub(crate) fn sign(&self, ctx: &Ctx) -> Outcome {
        self.need_real("sign", ctx)?;
        let s = sign(self, ctx)?;
        let n = match s.ordering {
            Ordering::Less => -1,
            Ordering::Equal => 0,
            Ordering::Greater => 1,
        };
        Ok(Number::integer(n).marked_if(self.marked || s.marked))
    }

    // ---- combinatorics and extremes (§4.2.5) ----

    pub(crate) fn factorial(&self, ctx: &Ctx) -> Outcome {
        self.need_real("factorial", ctx)?;
        let fail = || needs("factorial", "a non-negative integer", self, ctx);
        let Some((n, mark)) = decide::integer(self, ctx)? else {
            return Err(fail());
        };
        if n.is_negative() {
            return Err(fail());
        }
        Ok(Number::integer(rat::factorial(ctx.exact_bits, &n)?).marked_if(self.marked || mark))
    }

    /// The largest (or, with `Ordering::Less`, the smallest) of the values.
    pub(crate) fn extreme(values: &[Number], want: Ordering, ctx: &Ctx) -> Outcome {
        let Some((first, rest)) = values.split_first() else {
            return Err(Error::domain("max needs at least one argument"));
        };
        for v in values {
            v.need_real(
                if want == Ordering::Greater {
                    "max"
                } else {
                    "min"
                },
                ctx,
            )?;
        }
        let mut best = first.clone();
        let mut mark = first.marked;
        for v in rest {
            let c = decide::compare(v, &best, ctx)?;
            mark |= v.marked || c.marked;
            if c.ordering == want {
                best = v.clone();
            }
        }
        Ok(best.marked_if(mark))
    }

    // ---- comparisons (§4.1) ----

    /// a op b as 0 or 1.
    pub(crate) fn compare(a: &Number, b: &Number, accept: &[Ordering], ctx: &Ctx) -> Outcome {
        if a.is_complex() || b.is_complex() {
            return Number::c_compare(a, b, accept, ctx);
        }
        let c = decide::compare(a, b, ctx)?;
        let truth = accept.contains(&c.ordering);
        Ok(Number::integer(i32::from(truth)).marked_if(a.marked || b.marked || c.marked))
    }

    /// Whether the value is true (non-zero), and whether that was decided approximately.
    pub(crate) fn truth(&self, ctx: &Ctx) -> Result<(bool, bool), Error> {
        self.need_real("a condition", ctx)?;
        let s = sign(self, ctx)?;
        Ok((s.ordering != Ordering::Equal, self.marked || s.marked))
    }
}

/// c^e if it is rational (c > 0).
fn exact_power(limit: u64, c: &BigRational, e: &BigRational) -> Result<Option<BigRational>, Error> {
    if c.is_negative() {
        // Only odd roots of negatives are real; the callers pass c > 0 except for cbrt.
        let odd = e.denom().is_odd();
        if !odd {
            return Ok(None);
        }
        return Ok(exact_power(limit, &-c, e)?.map(|r| if e.numer().is_odd() { -r } else { r }));
    }
    let Some(d) = e.denom().to_u64() else {
        return Ok(None);
    };
    let (Some(n), Some(m)) = (exact_root(c.numer(), d), exact_root(c.denom(), d)) else {
        return Ok(None);
    };
    Ok(rat::pow(limit, &BigRational::new(n, m), e.numer())?)
}

/// a^e for a rational a > 0 and a rational e: rational, a form if e's denominator is 2,
/// otherwise a computed real (§3.1.1).
fn pow_rational(limit: u64, a: &BigRational, e: &BigRational) -> Outcome {
    if e.is_integer() {
        return match rat::pow(limit, a, e.numer())? {
            Some(r) => Ok(Number::rational(r)),
            None => Err(Error::domain("division by zero")),
        };
    }
    if let Some(r) = exact_power(limit, a, e)? {
        return Ok(Number::rational(r));
    }
    if *e.denom() == BigInt::from(2) {
        let Some(ap) = rat::pow(limit, a, e.numer())? else {
            return Err(Error::domain("division by zero"));
        };
        return sqrt_rational(limit, &ap);
    }
    Ok(Number::real(real_power(&real::rational(a.clone()), e)?))
}

/// x^e = exp(e·ln x) as a computed real, for x > 0.
fn real_power(x: &Real, e: &BigRational) -> Result<Real, real::TooComplex> {
    real::exp(&real::mul(&real::rational(e.clone()), &real::ln(x)?)?)
}

/// √a for a rational a > 0: rational or a√n (§3.1.1).
fn sqrt_rational(limit: u64, a: &BigRational) -> Outcome {
    // √(p/q) = √(pq)/q
    let pq = a.numer() * a.denom();
    let (s, k) = rat::square_split(&pq);
    let c = BigRational::new(s, a.denom().clone());
    rat::check_size(limit, &c)?;
    Ok(if k.is_one() {
        Number::rational(c)
    } else {
        Number::form(c, Constant::Sqrt(k))
    })
}

/// ln r for a rational r > 0: 0, a form ±k·ln(n), or a computed real (§3.1.2).
fn ln_rational(r: &BigRational) -> Outcome {
    if r.is_one() {
        return Ok(Number::zero());
    }
    let (n, negative) = if r.is_integer() {
        (r.numer().clone(), false)
    } else if r.numer().is_one() {
        (r.denom().clone(), true)
    } else {
        return Ok(Number::real(real::ln(&real::rational(r.clone()))?));
    };
    let (base, k) = rat::perfect_power(&n);
    let k = BigRational::from_integer(BigInt::from(k));
    Ok(Number::form(
        if negative { -k } else { k },
        Constant::Ln(base),
    ))
}
