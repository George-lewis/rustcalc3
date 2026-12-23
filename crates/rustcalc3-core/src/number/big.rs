//! The big-number types: integers and rationals of any size, from `dashu`.
//!
//! [`Fraction`] and [`Bits`] give them the few operations the engine names differently.

use dashu_base::BitTest;

/// An integer of any size.
pub(crate) type BigInt = dashu_int::IBig;
/// A rational of any size, always in lowest terms with a positive denominator.
pub(crate) type BigRational = dashu_ratio::RBig;

/// Rational operations under the names the engine uses.
pub(crate) trait Fraction: Sized {
    /// n/d in lowest terms. Panics if d is 0.
    fn new(n: BigInt, d: BigInt) -> Self;
    /// The integer n as a rational.
    fn from_integer(n: BigInt) -> Self;
    /// The numerator, with the sign of the value.
    fn numer(&self) -> &BigInt;
    /// The denominator, positive.
    fn denom(&self) -> &BigInt;
    /// Whether the denominator is 1.
    fn is_integer(&self) -> bool;
    /// The value truncated toward zero.
    fn to_integer(&self) -> BigInt;
    /// 1/x. Panics if x is 0.
    fn recip(&self) -> Self;
}

impl Fraction for BigRational {
    fn new(n: BigInt, d: BigInt) -> Self {
        BigRational::from_parts_signed(n, d)
    }
    fn from_integer(n: BigInt) -> Self {
        BigRational::from(n)
    }
    fn numer(&self) -> &BigInt {
        self.numerator()
    }
    fn denom(&self) -> &BigInt {
        self.denominator().as_ibig()
    }
    fn is_integer(&self) -> bool {
        self.is_int()
    }
    fn to_integer(&self) -> BigInt {
        self.trunc()
    }
    fn recip(&self) -> Self {
        BigRational::from_parts_signed(self.denom().clone(), self.numer().clone())
    }
}

/// The bit length of an integer's magnitude: 0 for 0.
pub(crate) trait Bits {
    fn bits(&self) -> u64;
}

impl Bits for BigInt {
    fn bits(&self) -> u64 {
        self.bit_len() as u64
    }
}

/// A shift amount as `dashu` takes it. On 64-bit targets every u64 fits; elsewhere an amount
/// that does not fit could never be allocated anyway.
pub(crate) fn by(n: u64) -> usize {
    usize::try_from(n).unwrap_or(usize::MAX)
}
