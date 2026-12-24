//! Exact rationals with the size limit (spec §3.1), and the integer helpers that forms need.
//!
//! Every operation estimates the size of its result from the sizes of its operands, and refuses
//! past `limits.exact_digits` **before** computing anything, so that `2^2^30` fails at once.

use crate::number::big::{BigInt, Bits, by};
use crate::number::big::{BigRational, Fraction};
use num_integer::Integer;
use num_traits::{One, Signed, ToPrimitive, Zero};
use std::sync::LazyLock;

/// The result of an operation would pass the size limit of this many bits; it would need
/// about the second many bits, if that is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SizeLimit(pub u64, pub Option<u64>);

pub(crate) type Sized<T> = Result<T, SizeLimit>;

/// The number of bits of |n|; 0 for 0.
pub(crate) fn bits(n: &BigInt) -> u64 {
    n.bits()
}

fn check(limit: u64, estimate: u64) -> Sized<()> {
    if estimate > limit {
        Err(SizeLimit(limit, Some(estimate)))
    } else {
        crate::usage::exact_size(estimate);
        Ok(())
    }
}

/// Checks a rational's numerator and denominator against the limit.
pub(crate) fn check_size(limit: u64, q: &BigRational) -> Sized<()> {
    check(limit, bits(q.numer()).max(bits(q.denom())))
}

pub(crate) fn add(limit: u64, a: &BigRational, b: &BigRational) -> Sized<BigRational> {
    if a.is_integer() && b.is_integer() {
        // The estimate below with both denominators 1, without its gcd and divisions, and
        // without the sum's own gcd: common in loops and recursion.
        check(limit, bits(a.numer()).max(bits(b.numer())) + 2)?;
        return Ok(BigRational::from_integer(a.numer() + b.numer()));
    }
    // a/b + c/d = (a·(d/g) + c·(b/g)) / (b/g·d), g = gcd(b, d)
    let g = a.denom().gcd(b.denom());
    let bd = b.denom() / &g;
    let ad = a.denom() / &g;
    let numer = (bits(a.numer()) + bits(&bd)).max(bits(b.numer()) + bits(&ad)) + 1;
    check(limit, numer.max(bits(&ad) + bits(b.denom())))?;
    Ok(a + b)
}

pub(crate) fn sub(limit: u64, a: &BigRational, b: &BigRational) -> Sized<BigRational> {
    if a.is_integer() && b.is_integer() {
        check(limit, bits(a.numer()).max(bits(b.numer())) + 2)?;
        return Ok(BigRational::from_integer(a.numer() - b.numer()));
    }
    add(limit, a, &-b)
}

pub(crate) fn mul(limit: u64, a: &BigRational, b: &BigRational) -> Sized<BigRational> {
    if a.is_integer() && b.is_integer() {
        // The estimate below with both denominators 1.
        check(limit, (bits(a.numer()) + bits(b.numer())).max(2))?;
        return Ok(BigRational::from_integer(a.numer() * b.numer()));
    }
    // Cancel across first: (a/b)·(c/d) with g1 = gcd(a, d), g2 = gcd(c, b).
    let g1 = a.numer().gcd(b.denom());
    let g2 = b.numer().gcd(a.denom());
    let numer = bits(&(a.numer() / &g1)) + bits(&(b.numer() / &g2));
    let denom = bits(&(a.denom() / &g2)) + bits(&(b.denom() / &g1));
    check(limit, numer.max(denom))?;
    Ok(a * b)
}

/// a ÷ b, for b ≠ 0.
pub(crate) fn div(limit: u64, a: &BigRational, b: &BigRational) -> Sized<BigRational> {
    mul(limit, a, &b.recip())
}

/// log2 |n| for n ≠ 0, from its top 64 bits, rounded up past them.
fn log2_upper(n: &BigInt) -> f64 {
    let b = bits(n);
    let s = b.saturating_sub(64);
    let top = ToPrimitive::to_f64(&(n.abs() >> by(s))).unwrap_or(f64::MAX);
    // Exact when nothing was shifted out; otherwise one more unit of the top bits.
    let top = if s == 0 { top } else { top + 1.0 };
    #[allow(clippy::cast_precision_loss)]
    let s = s as f64;
    top.log2() + s
}

/// The bits of |n|^k, estimated from above.
fn power_bits(n: &BigInt, k: &BigInt) -> u64 {
    if n.abs().is_one() || n.is_zero() {
        return 1;
    }
    let k = ToPrimitive::to_f64(&k.abs()).unwrap_or(f64::MAX);
    let estimate = (log2_upper(n) * k * (1.0 + 1e-12)).floor() + 1.0;
    if estimate >= 1.8e19 {
        u64::MAX
    } else {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let estimate = estimate as u64;
        estimate
    }
}

/// a^k for an integer k; `None` for 0 to a negative power.
pub(crate) fn pow(limit: u64, a: &BigRational, k: &BigInt) -> Sized<Option<BigRational>> {
    if a.is_zero() {
        return Ok(if k.is_negative() {
            None
        } else if k.is_zero() {
            Some(BigRational::one())
        } else {
            Some(BigRational::zero())
        });
    }
    check(
        limit,
        power_bits(a.numer(), k).max(power_bits(a.denom(), k)),
    )?;
    // Past the check, |k| is small unless the base is ±1.
    let base = if k.is_negative() {
        a.recip()
    } else {
        a.clone()
    };
    let k = k.abs();
    if base.numer().abs().is_one() && base.denom().is_one() {
        return Ok(Some(if k.is_even() { base.abs() } else { base }));
    }
    let k = k.to_u32().ok_or(SizeLimit(limit, None))?;
    Ok(Some(num_traits::pow(base, k as usize)))
}

/// n! for n ≥ 0.
pub(crate) fn factorial(limit: u64, n: &BigInt) -> Sized<BigInt> {
    let small = n.to_u64().ok_or(SizeLimit(limit, None))?;
    if small >= 2 {
        // Stirling: log2 n! ≤ n log2 n − n log2 e + log2(2πn)/2 + 1
        #[allow(clippy::cast_precision_loss)]
        let x = small as f64;
        let estimate =
            x * x.log2() - x * std::f64::consts::LOG2_E + (std::f64::consts::TAU * x).log2() / 2.0;
        #[allow(clippy::cast_precision_loss)]
        if estimate > limit as f64 + 1.0 {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            return Err(SizeLimit(limit, Some(estimate as u64)));
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        crate::usage::exact_size((estimate - 1.0).max(0.0) as u64);
    }
    Ok(product(1, small))
}

/// lo·(lo+1)·…·hi by splitting in halves, which keeps the multiplications balanced.
fn product(lo: u64, hi: u64) -> BigInt {
    if hi < lo {
        return BigInt::one();
    }
    if hi - lo < 16 {
        return (lo..=hi).fold(BigInt::one(), |acc, k| acc * k);
    }
    let mid = lo + (hi - lo) / 2;
    product(lo, mid) * product(mid + 1, hi)
}

/// The exact k-th root of n ≥ 0, if n is a perfect k-th power.
pub(crate) fn exact_root(n: &BigInt, k: u64) -> Option<BigInt> {
    if n.is_negative() {
        return None;
    }
    if n.is_zero() || n.is_one() {
        return Some(n.clone());
    }
    if k == 1 {
        return Some(n.clone());
    }
    // A k-th power other than 0 and 1 has at least k + 1 bits.
    if k >= bits(n) {
        return None;
    }
    let root = n.nth_root(usize::try_from(k).ok()?);
    (num_traits::pow(root.clone(), usize::try_from(k).ok()?) == *n).then_some(root)
}

/// Small primes for trial division, in order: those up to 97 from a table, then the rest below
/// 2^16 from a sieve that is built once, and only when a number needs them. (The sieve was
/// rebuilt on every call: two thirds of the time of `sqrt(2) + sqrt(3) == sqrt(5 + 2 sqrt(6))`.)
fn small_primes() -> impl Iterator<Item = u32> {
    const FIRST: [u32; 25] = [
        2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61, 67, 71, 73, 79, 83, 89,
        97,
    ];
    static REST: LazyLock<Vec<u32>> = LazyLock::new(|| {
        const LIMIT: usize = 1 << 16;
        let mut sieve = vec![true; LIMIT];
        let mut i = 2;
        while i * i < LIMIT {
            if sieve[i] {
                let mut j = i * i;
                while j < LIMIT {
                    sieve[j] = false;
                    j += i;
                }
            }
            i += 1;
        }
        (101..LIMIT)
            .filter(|&p| sieve[p])
            .filter_map(|p| u32::try_from(p).ok())
            .collect()
    });
    // `flat_map` forces REST only when the table runs out.
    FIRST
        .into_iter()
        .chain(std::iter::once(()).flat_map(|()| REST.iter().copied()))
}

/// n = s²·k for n > 0, with k square-free as far as can be found.
///
/// Primes below 2^16 are divided out; what is left is checked for being a perfect square.
/// A cofactor with a repeated prime factor above 2^16 that is not itself a square is kept in
/// k: finding that factor needs factoring, which is not feasible for large numbers. The value
/// is exact either way; only the shape of the form is affected.
pub(crate) fn square_split(n: &BigInt) -> (BigInt, BigInt) {
    let mut rest = n.abs();
    let mut s = BigInt::one();
    let mut k = BigInt::one();
    for p in small_primes() {
        let p = BigInt::from(p);
        if &p * &p > rest {
            break;
        }
        let mut count = 0_u32;
        loop {
            let (q, r) = rest.div_rem(&p);
            if !r.is_zero() {
                break;
            }
            rest = q;
            count += 1;
        }
        if count >= 2 {
            s *= num_traits::pow(p.clone(), (count / 2) as usize);
        }
        if count % 2 == 1 {
            k *= &p;
        }
    }
    let root = num_integer::Roots::sqrt(&rest);
    if &root * &root == rest {
        s *= root;
    } else {
        k *= rest;
    }
    (s, k)
}

/// Whether ℓ is prime (ℓ small).
fn is_small_prime(l: u64) -> bool {
    if l < 2 {
        return false;
    }
    let mut d = 2;
    while d * d <= l {
        if l.is_multiple_of(d) {
            return false;
        }
        d += 1;
    }
    true
}

/// a^e mod m, for m < 2^32.
fn pow_mod(mut a: u64, mut e: u64, m: u64) -> u64 {
    let mut result = 1 % m;
    a %= m;
    while e > 0 {
        if e & 1 == 1 {
            result = result * a % m;
        }
        a = a * a % m;
        e >>= 1;
    }
    result
}

/// Whether n can be a perfect k-th power (k prime): a quick test that rejects almost every
/// n that is not. For a prime ℓ ≡ 1 (mod k), a k-th power is 0 or a k-th power residue mod ℓ.
fn may_be_power(n: &BigInt, k: u64) -> bool {
    const TESTS: usize = 6;
    let mut found = 0;
    let mut j = 1;
    while found < TESTS {
        let Some(l) = k.checked_mul(2 * j).and_then(|l| l.checked_add(1)) else {
            return true;
        };
        j += 1;
        if l >= 1 << 32 {
            return true;
        }
        if !is_small_prime(l) {
            continue;
        }
        found += 1;
        let r = (n % BigInt::from(l)).to_u64().unwrap_or(0);
        if r != 0 && pow_mod(r, (l - 1) / k, l) != 1 {
            return false;
        }
    }
    true
}

/// n = b^k for n ≥ 2, with the largest such k (so b is not a perfect power).
pub(crate) fn perfect_power(n: &BigInt) -> (BigInt, u64) {
    let mut base = n.clone();
    let mut exponent = 1_u64;
    // Try each prime exponent; a found root is tried again from the start.
    let mut changed = true;
    while changed {
        changed = false;
        for p in small_primes() {
            let p = u64::from(p);
            if p >= bits(&base) {
                break;
            }
            if !may_be_power(&base, p) {
                continue;
            }
            if let Some(root) = exact_root(&base, p) {
                base = root;
                exponent *= p;
                changed = true;
                break;
            }
        }
    }
    (base, exponent)
}

/// The value of an exact decimal literal: digits × 10^exponent.
#[cfg(test)]
pub(crate) fn decimal(digits: i64, exponent: i32) -> BigRational {
    let power = BigRational::from_integer(BigInt::from(10).pow(exponent.unsigned_abs() as usize));
    let digits = BigRational::from_integer(BigInt::from(digits));
    if exponent < 0 {
        digits / power
    } else {
        digits * power
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The table and the sieve together are exactly the primes below 2^16, in order.
    #[test]
    fn small_primes_are_the_primes_below_65536() {
        let primes: Vec<u32> = small_primes().collect();
        let expected: Vec<u32> = (2..1 << 16)
            .filter(|&n| is_small_prime(u64::from(n)))
            .collect();
        assert_eq!(primes, expected);
    }

    fn q(n: i64, d: i64) -> BigRational {
        BigRational::new(BigInt::from(n), BigInt::from(d))
    }

    const LIMIT: u64 = 65_536;

    #[test]
    fn size_limit_is_checked_first() {
        let two = q(2, 1);
        let big: BigInt = BigInt::from(1) << 30;
        assert!(matches!(
            pow(LIMIT, &two, &big),
            Err(SizeLimit(LIMIT, Some(_)))
        ));
        // 2^65535 has 65536 bits: allowed. 2^65536 is not.
        assert!(pow(LIMIT, &two, &BigInt::from(65_535)).is_ok());
        assert!(matches!(
            pow(LIMIT, &two, &BigInt::from(65_536)),
            Err(SizeLimit(LIMIT, Some(_)))
        ));
        // ±1 to any power is small.
        assert_eq!(pow(LIMIT, &q(-1, 1), &big).unwrap(), Some(q(1, 1)));
        assert_eq!(pow(LIMIT, &q(0, 1), &BigInt::from(-1)).unwrap(), None);
        assert_eq!(
            pow(LIMIT, &q(0, 1), &BigInt::from(0)).unwrap(),
            Some(q(1, 1))
        );
        assert_eq!(
            pow(LIMIT, &q(2, 3), &BigInt::from(-2)).unwrap(),
            Some(q(9, 4))
        );
        // 171! has 1027 bits; 10000! has 118459 bits.
        assert_eq!(factorial(LIMIT, &BigInt::from(171)).unwrap().bits(), 1027);
        assert!(matches!(
            factorial(LIMIT, &BigInt::from(10_000)),
            Err(SizeLimit(LIMIT, Some(_)))
        ));
        assert_eq!(factorial(LIMIT, &BigInt::from(0)).unwrap(), BigInt::from(1));
        let half: BigInt = BigInt::from(1) << 40_000;
        let x = BigRational::from_integer(half.clone());
        assert!(matches!(mul(LIMIT, &x, &x), Err(SizeLimit(LIMIT, Some(_)))));
        assert!(mul(LIMIT, &x, &BigRational::new(BigInt::from(1), half)).is_ok());
        assert_eq!(add(LIMIT, &q(1, 10), &q(2, 10)).unwrap(), q(3, 10));
    }

    #[test]
    fn integer_helpers() {
        let split = |n: i64| {
            let (s, k) = square_split(&BigInt::from(n));
            (s.to_i64().unwrap(), k.to_i64().unwrap())
        };
        assert_eq!(split(8), (2, 2));
        assert_eq!(split(18), (3, 2));
        assert_eq!(split(12), (2, 3));
        assert_eq!(split(49), (7, 1));
        assert_eq!(split(1), (1, 1));
        // A square of a prime above 2^16.
        let p = 1_000_003_i64;
        assert_eq!(split(p * p * 6), (p, 6));
        let pp = |n: i64| {
            let (b, k) = perfect_power(&BigInt::from(n));
            (b.to_i64().unwrap(), k)
        };
        assert_eq!(pp(4), (2, 2));
        assert_eq!(pp(64), (2, 6));
        assert_eq!(pp(1000), (10, 3));
        assert_eq!(pp(12), (12, 1));
        assert_eq!(pp(2), (2, 1));
        assert_eq!(exact_root(&BigInt::from(27), 3), Some(BigInt::from(3)));
        assert_eq!(exact_root(&BigInt::from(28), 3), None);
        assert_eq!(decimal(15, -1), q(3, 2));
    }
}

#[cfg(test)]
mod timing {
    use super::*;

    #[test]
    #[ignore = "timing helper"]
    fn big_integer_helpers() {
        let three = BigInt::from(3);
        let power = num_traits::pow(three.clone(), 41_000);
        let plain = &power + 2;
        for (name, n) in [("3^41000", &power), ("3^41000 + 2", &plain)] {
            let start = std::time::Instant::now();
            let (b, k) = perfect_power(n);
            eprintln!(
                "perfect_power({name}): base bits {}, k {k}, {:?}",
                b.bits(),
                start.elapsed()
            );
            let start = std::time::Instant::now();
            let (s, k) = square_split(n);
            eprintln!(
                "square_split({name}): {} / {} bits, {:?}",
                s.bits(),
                k.bits(),
                start.elapsed()
            );
        }
    }
}
