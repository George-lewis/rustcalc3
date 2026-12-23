//! Complex numbers (spec §3.10): a pair of real numbers, re + im·i, each a rational, form or
//! computed real, so that Gaussian rationals and many forms stay exact.
//!
//! The operations in `ops.rs` hand a complex operand to the functions here. Each function is
//! built from the real operations on the two parts, so exactness follows the rules of §3.1.1
//! part by part. Functions give principal values (§3.10.3).

use super::decide;
use super::format::{self, Parts, Polar, Style};
use super::{Ctx, Error, Number, Outcome, Value, View};
use crate::number::big::BigInt;
use crate::number::big::{BigRational, Fraction};
use num_traits::{One, Signed, ToPrimitive};
use std::cmp::Ordering;

/// True for an exact 0.
fn is_zero(x: &Number) -> bool {
    matches!(&x.value, Value::Rational(q) if q.is_zero())
}

fn half() -> Number {
    Number::rational(BigRational::new(BigInt::one(), BigInt::from(2)))
}

impl Number {
    /// re + im·i. A real number when im is exactly 0 (spec §3.10.1).
    pub(crate) fn complex(re: Number, im: Number) -> Number {
        if is_zero(&im) {
            return re.marked_if(im.marked);
        }
        let marked = re.marked || im.marked;
        Number::new(Value::Complex(Box::new((re, im))), marked)
    }

    /// Text for re + im·i from the texts of the parts (spec §3.10.4); no real part when `re` is
    /// `None`.
    pub(crate) fn rectangular(re: Option<&str>, im: &str) -> String {
        rectangular(re, im)
    }

    /// The constant `i`.
    pub(crate) fn i() -> Number {
        Number::complex(Number::zero(), Number::one())
    }

    pub(crate) fn is_complex(&self) -> bool {
        matches!(self.value, Value::Complex(_))
    }

    /// The real and imaginary parts; the imaginary part of a real number is 0.
    pub(crate) fn re_im(&self) -> (Number, Number) {
        match self.view() {
            View::Complex(parts) => (
                parts.0.clone().marked_if(self.marked),
                parts.1.clone().marked_if(self.marked),
            ),
            _ => (self.clone(), Number::zero()),
        }
    }

    /// The error for a complex value given to a function that needs a real one.
    pub(crate) fn need_real(&self, name: &str, ctx: &Ctx) -> Result<(), Error> {
        if self.is_complex() {
            return Err(Error::domain(format!(
                "{name} needs a real argument, got {}",
                format::brief(self, ctx)
            )));
        }
        Ok(())
    }

    // ---- builtins of §4.2.6 ----

    pub(crate) fn re(&self) -> Number {
        self.re_im().0
    }

    pub(crate) fn im(&self) -> Number {
        self.re_im().1
    }

    pub(crate) fn conj(&self) -> Number {
        let (a, b) = self.re_im();
        Number::complex(a, b.neg())
    }

    /// The angle in (−π, π]. 0 has none.
    pub(crate) fn arg(&self, ctx: &Ctx) -> Outcome {
        let (a, b) = self.re_im();
        if is_zero(&a) && is_zero(&b) {
            return Err(Error::domain("arg needs a value other than 0"));
        }
        Number::atan2(&b, &a, ctx)
    }

    /// cos θ + i sin θ, which is e^(iθ).
    pub(crate) fn cis(&self, ctx: &Ctx) -> Outcome {
        Number::i().mul(self, ctx)?.exp(ctx)
    }

    // ---- arithmetic ----

    pub(super) fn c_neg(&self) -> Number {
        let (a, b) = self.re_im();
        Number::complex(a.neg(), b.neg())
    }

    pub(super) fn c_add(&self, other: &Number, ctx: &Ctx) -> Outcome {
        let (a, b) = self.re_im();
        let (c, d) = other.re_im();
        Ok(Number::complex(a.add(&c, ctx)?, b.add(&d, ctx)?))
    }

    pub(super) fn c_mul(&self, other: &Number, ctx: &Ctx) -> Outcome {
        let (a, b) = self.re_im();
        let (c, d) = other.re_im();
        if !other.is_complex() {
            return Ok(Number::complex(a.mul(other, ctx)?, b.mul(other, ctx)?));
        }
        if !self.is_complex() {
            return Ok(Number::complex(self.mul(&c, ctx)?, self.mul(&d, ctx)?));
        }
        // (a + bi)(c + di) = (ac − bd) + (ad + bc)i
        let re = a.mul(&c, ctx)?.sub(&b.mul(&d, ctx)?, ctx)?;
        let im = a.mul(&d, ctx)?.add(&b.mul(&c, ctx)?, ctx)?;
        Ok(Number::complex(re, im))
    }

    pub(super) fn c_div(&self, other: &Number, ctx: &Ctx) -> Outcome {
        if !other.is_complex() {
            let (a, b) = self.re_im();
            return Ok(Number::complex(a.div(other, ctx)?, b.div(other, ctx)?));
        }
        // z / w = z·conj(w) / |w|²; |w|² ≠ 0, since the imaginary part of w is not 0.
        let (c, d) = other.re_im();
        let size = c.mul(&c, ctx)?.add(&d.mul(&d, ctx)?, ctx)?;
        self.mul(&other.conj(), ctx)?.div(&size, ctx)
    }

    /// z^k for an integer k, by repeated squaring: exact where the parts allow.
    pub(super) fn c_pow_int(&self, k: &BigInt, ctx: &Ctx) -> Outcome {
        let Some(mut e) = k.abs().to_u64().filter(|m| *m < 1 << 62) else {
            return Err(Error::TooComplex(super::real::TooComplex::Precision));
        };
        let mut result = Number::one();
        let mut base = self.clone();
        while e > 0 {
            if e & 1 == 1 {
                result = result.mul(&base, ctx)?;
            }
            e >>= 1;
            if e > 0 {
                base = base.mul(&base, ctx)?;
            }
        }
        if k.is_negative() {
            Number::one().div(&result, ctx)
        } else {
            Ok(result)
        }
    }

    /// z^w, the principal value e^(w·ln z) (spec §3.10.3), for a complex z or w, or a negative
    /// z with a non-integer w.
    pub(super) fn c_pow(&self, w: &Number, ctx: &Ctx) -> Outcome {
        if let Value::Rational(k) = &w.value {
            if k.is_integer() {
                return self.c_pow_int(k.numer(), ctx);
            }
            // z^(n/2) through the exact square root: (3 + 4i)^0.5 = 2 + i.
            if *k.denom() == BigInt::from(2) {
                return self.c_sqrt(ctx)?.c_pow_int(k.numer(), ctx);
            }
        }
        if !self.is_complex() && decide::sign(self, ctx)?.ordering == Ordering::Equal {
            // 0^w: 0 if re(w) > 0.
            let re = w.re();
            if decide::sign(&re, ctx)?.ordering == Ordering::Greater {
                return Ok(Number::zero());
            }
            return Err(Error::domain(
                "^ needs an exponent with a positive real part for a base of 0",
            ));
        }
        w.mul(&self.c_ln(ctx)?, ctx)?.exp(ctx)
    }

    // ---- functions (spec §3.10.3) ----

    /// The principal square root; also of a negative real number.
    pub(super) fn c_sqrt(&self, ctx: &Ctx) -> Outcome {
        if !self.is_complex() {
            if decide::sign(self, ctx)?.ordering == Ordering::Less {
                return Ok(Number::complex(Number::zero(), self.neg().sqrt(ctx)?));
            }
            return self.sqrt(ctx);
        }
        // √(a + bi) = √((|z| + a)/2) ± i·√((|z| − a)/2), with the sign of b.
        let (a, b) = self.re_im();
        let size = a.hypot(&b, ctx)?;
        let re = size.add(&a, ctx)?.mul(&half(), ctx)?.sqrt(ctx)?;
        let im = size.sub(&a, ctx)?.mul(&half(), ctx)?.sqrt(ctx)?;
        let s = decide::sign(&b, ctx)?;
        let im = if s.ordering == Ordering::Less {
            im.neg()
        } else {
            im
        };
        Ok(Number::complex(re, im).marked_if(s.marked))
    }

    /// The principal natural logarithm: ln|z| + i·arg z; also of a negative real number.
    pub(super) fn c_ln(&self, ctx: &Ctx) -> Outcome {
        if !self.is_complex() {
            if decide::sign(self, ctx)?.ordering == Ordering::Less {
                return Ok(Number::complex(self.neg().ln(ctx)?, Number::pi()));
            }
            return self.ln(ctx);
        }
        let (a, b) = self.re_im();
        Ok(Number::complex(
            a.hypot(&b, ctx)?.ln(ctx)?,
            Number::atan2(&b, &a, ctx)?,
        ))
    }

    /// e^(a + bi) = e^a (cos b + i sin b).
    pub(super) fn c_exp(&self, ctx: &Ctx) -> Outcome {
        let (a, b) = self.re_im();
        let size = a.exp(ctx)?;
        Ok(Number::complex(
            size.mul(&b.cos(ctx)?, ctx)?,
            size.mul(&b.sin(ctx)?, ctx)?,
        ))
    }

    /// sin(a + bi) = sin a cosh b + i cos a sinh b.
    pub(super) fn c_sin(&self, ctx: &Ctx) -> Outcome {
        let (a, b) = self.re_im();
        Ok(Number::complex(
            a.sin(ctx)?.mul(&b.cosh(ctx)?, ctx)?,
            a.cos(ctx)?.mul(&b.sinh(ctx)?, ctx)?,
        ))
    }

    /// cos(a + bi) = cos a cosh b − i sin a sinh b.
    pub(super) fn c_cos(&self, ctx: &Ctx) -> Outcome {
        let (a, b) = self.re_im();
        Ok(Number::complex(
            a.cos(ctx)?.mul(&b.cosh(ctx)?, ctx)?,
            a.sin(ctx)?.mul(&b.sinh(ctx)?, ctx)?.neg(),
        ))
    }

    /// sinh(a + bi) = sinh a cos b + i cosh a sin b.
    pub(super) fn c_sinh(&self, ctx: &Ctx) -> Outcome {
        let (a, b) = self.re_im();
        Ok(Number::complex(
            a.sinh(ctx)?.mul(&b.cos(ctx)?, ctx)?,
            a.cosh(ctx)?.mul(&b.sin(ctx)?, ctx)?,
        ))
    }

    /// cosh(a + bi) = cosh a cos b + i sinh a sin b.
    pub(super) fn c_cosh(&self, ctx: &Ctx) -> Outcome {
        let (a, b) = self.re_im();
        Ok(Number::complex(
            a.cosh(ctx)?.mul(&b.cos(ctx)?, ctx)?,
            a.sinh(ctx)?.mul(&b.sin(ctx)?, ctx)?,
        ))
    }

    /// asin z = −i·ln(iz + √(1 − z²)); also of a real number outside [−1, 1].
    pub(super) fn c_asin(&self, ctx: &Ctx) -> Outcome {
        let i = Number::i();
        let rest = Number::one().sub(&self.mul(self, ctx)?, ctx)?.c_sqrt(ctx)?;
        let inner = i.mul(self, ctx)?.add(&rest, ctx)?;
        inner.c_ln(ctx)?.mul(&i.neg(), ctx)
    }

    /// atan z = (i/2)·(ln(1 − iz) − ln(1 + iz)). Not defined at ±i.
    pub(super) fn c_atan(&self, ctx: &Ctx) -> Outcome {
        let i = Number::i();
        let iz = i.mul(self, ctx)?;
        let one = Number::one();
        let (low, high) = (one.sub(&iz, ctx)?, one.add(&iz, ctx)?);
        if is_zero(&low) || is_zero(&high) {
            return Err(Error::domain("atan is undefined at i and -i"));
        }
        let difference = low.c_ln(ctx)?.sub(&high.c_ln(ctx)?, ctx)?;
        difference.mul(&i.mul(&half(), ctx)?, ctx)
    }

    /// `==` and `≠` compare both parts; complex numbers have no order (spec §3.10.2).
    pub(super) fn c_compare(a: &Number, b: &Number, accept: &[Ordering], ctx: &Ctx) -> Outcome {
        let equal_only = accept == [Ordering::Equal];
        let unequal_only = accept == [Ordering::Less, Ordering::Greater];
        if !equal_only && !unequal_only {
            return Err(Error::Domain {
                message: "complex numbers have no order".to_owned(),
                note: Some("compare them with == or ≠, or compare abs, re or im".to_owned()),
            });
        }
        let (ar, ai) = a.re_im();
        let (br, bi) = b.re_im();
        let re = decide::compare(&ar, &br, ctx)?;
        let mut mark = a.marked || b.marked || re.marked;
        let mut same = re.ordering == Ordering::Equal;
        if same {
            let im = decide::compare(&ai, &bi, ctx)?;
            mark |= im.marked;
            same = im.ordering == Ordering::Equal;
        }
        Ok(Number::integer(i32::from(same == equal_only)).marked_if(mark))
    }
}

// ---- how complex numbers are shown (spec §3.10.4) ----

/// `text` as an imaginary part: `2i`, `i`, `-i`, `√2 i`, `3/4 i`. The `i` is written directly
/// after a plain decimal, and after a space otherwise, where it could be read as part of the
/// number.
pub(super) fn imaginary(text: &str) -> String {
    let (sign, body) = match text.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", text),
    };
    if body == "1" {
        return format!("{sign}i");
    }
    if body.chars().all(|c| c.is_ascii_digit() || c == '.') {
        format!("{sign}{body}i")
    } else {
        format!("{sign}{body} i")
    }
}

/// `re + im i` or `re - im i`, or only the imaginary part when there is no real one.
pub(super) fn rectangular(re: Option<&str>, im: &str) -> String {
    let im = imaginary(im);
    match re {
        None => im,
        Some(re) => match im.strip_prefix('-') {
            Some(rest) => format!("{re} - {rest}"),
            None => format!("{re} + {im}"),
        },
    }
}

/// The text of a part: the exact one if there is one, else the rounded one.
fn either(p: &Parts) -> &str {
    p.exact
        .as_deref()
        .or(p.approx.as_deref())
        .unwrap_or_default()
}

/// Two parts joined into one: exact if both are, rounded if either is.
fn combine(a: &Parts, b: &Parts, join: impl Fn(&str, &str) -> String) -> Parts {
    let exact = match (&a.exact, &b.exact) {
        (Some(x), Some(y)) => Some(join(x, y)),
        _ => None,
    };
    let rounded = a.approx.is_some() || b.approx.is_some();
    let approx = rounded.then(|| {
        let x = a.approx.as_deref().unwrap_or_else(|| either(a));
        let y = b.approx.as_deref().unwrap_or_else(|| either(b));
        join(x, y)
    });
    Parts {
        exact,
        approx,
        marked: a.marked || b.marked,
    }
}

/// The result format of re + im·i: rectangular, or polar with the `polar` setting.
pub(super) fn parts(x: &Number, style: Style, ctx: &Ctx) -> Result<Parts, Error> {
    let (re, im) = x.re_im();
    let mut p = match style.polar {
        Polar::Off => {
            let real = (!is_zero(&re))
                .then(|| format::parts(&re, style, ctx))
                .transpose()?;
            let imaginary_part = format::parts(&im, style, ctx)?;
            match real {
                Some(r) => combine(&r, &imaginary_part, |a, b| rectangular(Some(a), b)),
                None => combine(&imaginary_part, &imaginary_part, |a, _| {
                    rectangular(None, a)
                }),
            }
        }
        Polar::Angle | Polar::Exp => {
            let size = format::parts(&re.hypot(&im, ctx)?, style, ctx)?;
            let angle = Number::atan2(&im, &re, ctx)?;
            if style.polar == Polar::Angle {
                let degrees = angle
                    .mul(&Number::integer(180), ctx)?
                    .div(&Number::pi(), ctx)?;
                let degrees = format::parts(&degrees, style, ctx)?;
                combine(&size, &degrees, |m, d| format!("{m}∠{d}°"))
            } else {
                let angle = format::parts(&angle, style, ctx)?;
                combine(&size, &angle, |m, t| {
                    let power = format!("e^({})", imaginary(t));
                    if m == "1" {
                        power
                    } else {
                        format!("{m} {power}")
                    }
                })
            }
        }
    };
    p.marked |= x.marked;
    Ok(p)
}

/// Both parts rounded to `precision` digits, rectangular (spec §5.10.1).
pub(super) fn compact(
    x: &Number,
    precision: u32,
    scientific: bool,
    power: bool,
    ctx: &Ctx,
) -> Result<String, Error> {
    let (re, im) = x.re_im();
    let im = im.compact(precision, scientific, power, ctx)?;
    let re = if is_zero(&re) {
        None
    } else {
        Some(re.compact(precision, scientific, power, ctx)?)
    };
    Ok(rectangular(re.as_deref(), &im))
}

/// A short rendering for messages: `1 + 2i`, `≈ 0.54 + 0.84i`.
pub(super) fn brief(x: &Number, ctx: &Ctx) -> String {
    let (re, im) = x.re_im();
    let (re, im) = (format::brief(&re, ctx), format::brief(&im, ctx));
    let rounded = re.starts_with("≈ ") || im.starts_with("≈ ");
    let strip = |t: &str| t.strip_prefix("≈ ").unwrap_or(t).to_owned();
    let re = (re != "0").then(|| strip(&re));
    let text = rectangular(re.as_deref(), &strip(&im));
    if rounded { format!("≈ {text}") } else { text }
}

/// Each part in another base (spec §3.10.4): `0x3 + 0x4 i`.
pub(super) fn in_radix(
    x: &Number,
    radix: u32,
    precision: u32,
    ctx: &Ctx,
) -> Result<super::radix::Shown, Error> {
    let (re, im) = x.re_im();
    let mut i = im.in_radix(radix, precision, ctx)?;
    // `i`, not `0x1 i`.
    if let Some(unit) = im.as_rational().filter(|q| q.abs().is_one()) {
        let one = if unit.is_negative() { "-1" } else { "1" };
        one.clone_into(&mut i.text);
    }
    let r = (!is_zero(&re))
        .then(|| re.in_radix(radix, precision, ctx))
        .transpose()?;
    Ok(super::radix::Shown {
        text: rectangular(r.as_ref().map(|r| r.text.as_str()), &i.text),
        rounded: i.rounded || r.as_ref().is_some_and(|r| r.rounded),
        marked: i.marked || r.as_ref().is_some_and(|r| r.marked),
    })
}

/// Both parts rounded to `precision` digits in another base.
pub(super) fn compact_in_radix(
    x: &Number,
    radix: u32,
    precision: u32,
    scientific: bool,
    ctx: &Ctx,
) -> Result<String, Error> {
    let (re, im) = x.re_im();
    let im = im.compact_in_radix(radix, precision, scientific, ctx)?;
    let re = if is_zero(&re) {
        None
    } else {
        Some(re.compact_in_radix(radix, precision, scientific, ctx)?)
    };
    Ok(rectangular(re.as_deref(), &im))
}

impl Number {
    /// The size used to choose a display unit: |z| for a complex number (spec §7.5.2).
    pub(crate) fn magnitude(&self, ctx: &Ctx) -> Outcome {
        if self.is_complex() {
            let (a, b) = self.re_im();
            return a.hypot(&b, ctx);
        }
        Ok(self.clone())
    }
}
