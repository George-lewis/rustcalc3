//! Fixed-point kernels for the computed reals.
//!
//! A value *v* is held as an integer *V* = round(*v*·2^*w*) for a working precision *w*. Every
//! kernel works with guard bits and returns its result at scale *w* with an error of a few
//! units at most. Callers add their own guard bits on top (see `real.rs`). All loops are
//! iterative; nothing here recurses.

use crate::number::big::{BigInt, Bits, by};
use num_traits::{One, Signed, ToPrimitive, Zero};
use std::cell::RefCell;

/// Guard bits used inside the kernels.
const GUARD: u64 = 64;

/// The number of bits of |m| (0 for 0).
pub(crate) fn bits(m: &BigInt) -> i64 {
    i64::try_from(m.bits()).unwrap_or(i64::MAX)
}

/// m·2^n. When n < 0 the result is rounded to nearest (ties upward).
pub(crate) fn shift(m: &BigInt, n: i64) -> BigInt {
    if n >= 0 {
        m << by(n.unsigned_abs())
    } else {
        let k = n.unsigned_abs();
        (m + (BigInt::one() << by(k - 1))) >> by(k)
    }
}

/// round(a / b) for b > 0 (ties upward).
pub(crate) fn div_round(a: &BigInt, b: &BigInt) -> BigInt {
    let twice: BigInt = a << 1;
    num_integer::Integer::div_floor(&(twice + b), &(b << 1))
}

fn one(w: u64) -> BigInt {
    BigInt::one() << by(w)
}

/// Σ sign^k · (1/n)^(2k+1) / (2k+1), at scale w: atan(1/n) for `alternate`, atanh(1/n)
/// otherwise. n ≥ 2.
fn inverse_series(n: u32, w: u64, alternate: bool) -> BigInt {
    odd_series(&BigInt::one(), &BigInt::from(n), w, alternate)
}

/// Σ sign^k · (p/q)^(2k+1) / (2k+1), at scale w: atan(p/q) for `alternate`, atanh(p/q)
/// otherwise. 0 < |p| < q; fast when |p/q| is well below 1.
///
/// By binary splitting: the terms are summed exactly as one fraction T/(B·Q) by merging
/// neighbouring runs of terms, pairwise, level by level, and divided once at the end. That
/// costs a few large multiplications instead of a division per term. The error is below one
/// unit at scale w: the terms left out sum to less than half a unit, and the final division
/// rounds.
pub(crate) fn odd_series(p: &BigInt, q: &BigInt, w: u64, alternate: bool) -> BigInt {
    // Enough terms that the first one left out, below |p/q|^(2N+1) ≤ 2^-(w+2), is negligible.
    // log₂(q/|p|) from the leading 64 bits of each, rounded down a little.
    let shift_to_f64 = |m: &BigInt| {
        let s = (bits(m) - 64).max(0);
        let top = ToPrimitive::to_f64(&(m.abs() >> by(s.unsigned_abs()))).unwrap_or(1.0);
        #[allow(clippy::cast_precision_loss)]
        let s = s as f64;
        top.log2() + s
    };
    let log = (shift_to_f64(q) - shift_to_f64(p)) * 0.999 - 1e-9;
    #[allow(clippy::cast_precision_loss)]
    let need = (w + 2) as f64;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let terms = if log > 0.0 {
        (need / (2.0 * log)).ceil().min(1e12) as u64 + 1
    } else {
        // |p/q| too close to 1 to bound; the callers never pass it.
        need as u64 + 1
    };
    let p2 = p * p;
    let q2 = q * q;
    // Term k is a_k/b_k · Π_{j≤k} p_j/q_j with a_k = 1, b_k = 2k + 1, p_0 = p, q_0 = q and,
    // for k ≥ 1, p_k = ±p² and q_k = q². A run [i, j) of terms is (P, Q, B, T): P and Q are
    // the products of its p and q, B of its b, and T its sum times B·Q.
    let runs: Vec<Run> = (0..terms)
        .map(|k| {
            let (p, q) = if k == 0 {
                (p.clone(), q.clone())
            } else if alternate {
                (-&p2, q2.clone())
            } else {
                (p2.clone(), q2.clone())
            };
            Run {
                t: p.clone(),
                p,
                q,
                b: BigInt::from(2 * k + 1),
            }
        })
        .collect();
    split_sum(runs, w)
}

/// ln(p/q)·2^w for p, q > 0: p/q = 2^k·y with y in (1/2, 2), and ln y = 2 atanh(z) with
/// z = (y − 1)/(y + 1) = (p − q·2^k)/(p + q·2^k), |z| < 1/3. Both parts are computed at scale
/// w + 2: 2 atanh(z) with an error of at most 2 units there, k·ln 2 with less than 1; the sum
/// shifted to scale w has an error below 2 units.
pub(crate) fn ln_rational(p: &BigInt, q: &BigInt, w: u64) -> BigInt {
    let k = bits(p) - bits(q);
    let (num, den) = if k >= 0 {
        (p.clone(), q << by(k.unsigned_abs()))
    } else {
        (p << by(k.unsigned_abs()), q.clone())
    };
    let z_num = &num - &den;
    let mut sum = if z_num.is_zero() {
        BigInt::zero()
    } else {
        odd_series(&z_num, &(&num + &den), w + 2, false) << 1
    };
    if k != 0 {
        // ln 2 with k's bits and 2 more, so that k·ln 2 has an error below a unit at w + 2.
        let k_bits = u64::try_from(bits(&BigInt::from(k))).unwrap_or(0);
        sum += shift(
            &(BigInt::from(k) * ln2(w + 2 + k_bits + 2)),
            -wi(k_bits + 2),
        );
    }
    shift(&sum, -2)
}

/// exp(p/q)·2^w for |p/q| ≤ 1 and q > 0, by binary splitting of Σ (p/q)^k/k!. The error is at
/// most one unit at scale w: with N terms, N! > 2^(w+2), the terms left out sum to less than
/// 2/N! (|p/q| ≤ 1), half a unit, and the final division rounds.
pub(crate) fn exp_rational(p: &BigInt, q: &BigInt, w: u64) -> BigInt {
    // The smallest N with log₂ N! ≥ w + 2 (f64 is close enough: one more term is harmless).
    #[allow(clippy::cast_precision_loss)]
    let target = (w + 2) as f64 + 1.0;
    let mut terms: u64 = 1;
    let mut log_factorial = 0.0_f64;
    while log_factorial < target {
        terms += 1;
        #[allow(clippy::cast_precision_loss)]
        let k = terms as f64;
        log_factorial += k.log2();
    }
    // Term k is Π_{j≤k} p_j/q_j with p_0 = q_0 = 1 and p_k = p, q_k = k·q: (p/q)^k / k!.
    let runs: Vec<Run> = (0..=terms)
        .map(|k| {
            let (p, q) = if k == 0 {
                (BigInt::one(), BigInt::one())
            } else {
                (p.clone(), q * BigInt::from(k))
            };
            Run {
                t: p.clone(),
                p,
                q,
                b: BigInt::one(),
            }
        })
        .collect();
    split_sum(runs, w)
}

/// T·2^w/(B·Q) for the runs merged into one: neighbouring runs are merged pairwise, level by
/// level.
fn split_sum(mut runs: Vec<Run>, w: u64) -> BigInt {
    while runs.len() > 1 {
        let mut merged = Vec::with_capacity(runs.len().div_ceil(2));
        let mut pairs = runs.into_iter();
        while let Some(left) = pairs.next() {
            merged.push(match pairs.next() {
                Some(right) => left.then(right),
                None => left,
            });
        }
        runs = merged;
    }
    let Some(sum) = runs.pop() else {
        return BigInt::zero();
    };
    div_round(&(sum.t << by(w)), &(sum.b * sum.q))
}

/// A run of series terms in binary splitting (see [`inverse_series`]).
struct Run {
    p: BigInt,
    q: BigInt,
    b: BigInt,
    t: BigInt,
}

impl Run {
    /// The run of `self`'s terms followed by `next`'s: S = S₁ + (P₁/Q₁)·S₂, so
    /// T = B₂Q₂T₁ + B₁P₁T₂.
    fn then(self, next: Run) -> Run {
        let t = &next.b * &next.q * self.t + &self.b * &self.p * next.t;
        Run {
            p: self.p * next.p,
            q: self.q * next.q,
            b: self.b * next.b,
            t,
        }
    }
}

thread_local! {
    static PI: RefCell<(u64, BigInt)> = RefCell::new((0, BigInt::zero()));
    static LN2: RefCell<(u64, BigInt)> = RefCell::new((0, BigInt::zero()));
}

/// A constant at scale w, from a cache that keeps the most precise value computed so far.
fn cached(
    cache: &'static std::thread::LocalKey<RefCell<(u64, BigInt)>>,
    w: u64,
    compute: fn(u64) -> BigInt,
) -> BigInt {
    cache.with(|c| {
        let mut c = c.borrow_mut();
        if c.0 < w || c.1.is_zero() {
            // Compute with some headroom, so that slowly growing requests do not recompute
            // every time.
            let target = w + w / 4 + 64;
            *c = (target, compute(target));
        }
        shift(
            &c.1,
            i64::try_from(w).unwrap_or(i64::MAX) - i64::try_from(c.0).unwrap_or(0),
        )
    })
}

/// π·2^w (Machin's formula).
pub(crate) fn pi(w: u64) -> BigInt {
    cached(&PI, w, |w| {
        let wg = w + GUARD;
        let x = inverse_series(5, wg, true) * 16 - inverse_series(239, wg, true) * 4;
        shift(&x, -i64::try_from(GUARD).unwrap_or(0))
    })
}

/// ln 2·2^w (ln 2 = 2 atanh(1/3)).
pub(crate) fn ln2(w: u64) -> BigInt {
    cached(&LN2, w, |w| {
        let wg = w + GUARD;
        let x = inverse_series(3, wg, false) * 2;
        shift(&x, -i64::try_from(GUARD).unwrap_or(0))
    })
}

fn wi(w: u64) -> i64 {
    i64::try_from(w).unwrap_or(i64::MAX)
}

/// How many times to halve (or take the square root of) an argument before summing a series at
/// `w` bits. About √w balances the series terms against the steps that undo the reduction.
fn reductions(w: u64) -> u64 {
    num_integer::Roots::sqrt(&w) + 4
}

/// exp(x)·2^w for x = X/2^w. The caller keeps the result size within the work limit.
pub(crate) fn exp(x: &BigInt, w: u64) -> BigInt {
    let halvings = reductions(w);
    // x = k ln 2 + r, |r| ≤ ln 2 / 2. The result is about 2^k, so k more bits keep its
    // absolute error below 2^-w.
    let k = div_round(&shift(x, 64), &ln2(w + 64));
    let extra = u64::try_from(i64::try_from(&k).unwrap_or(0).max(0)).unwrap_or(0);
    let wg = w + GUARD + halvings + extra;
    let xg = shift(x, wi(wg - w));
    let k_bits = u64::try_from(bits(&k)).unwrap_or(0);
    let fine_ln2 = ln2(wg + k_bits + 2);
    let r = xg - shift(&(&k * fine_ln2), -wi(k_bits + 2));
    // r / 2^halvings, then a Taylor series, then square `halvings` times.
    let r = shift(&r, -wi(halvings));
    let unit = one(wg);
    let mut sum = unit.clone();
    let mut term = unit;
    let mut i: u64 = 1;
    loop {
        term = shift(&(&term * &r), -wi(wg)) / BigInt::from(i);
        if term.is_zero() {
            break;
        }
        sum += &term;
        i += 1;
    }
    for _ in 0..halvings {
        sum = shift(&(&sum * &sum), -wi(wg));
    }
    let k = i64::try_from(&k).unwrap_or(0);
    shift(&sum, k - wi(wg - w))
}

/// ln(x)·2^w for x = X/2^w > 0.
pub(crate) fn ln(x: &BigInt, w: u64) -> BigInt {
    let roots = reductions(w);
    let wg = w + GUARD + roots;
    // x = y·2^b with y in [1/2, 1).
    let b = bits(x) - wi(w);
    let mut y = shift(x, wi(wg) - bits(x));
    // ln y = 2^roots · ln(y^(1/2^roots)), and y^(1/2^roots) is close to 1.
    for _ in 0..roots {
        y = num_integer::Roots::sqrt(&(y << by(wg)));
    }
    let unit = one(wg);
    // ln y = 2 atanh(z), z = (y - 1)/(y + 1).
    let z = div_round(&((&y - &unit) << by(wg)), &(&y + &unit));
    let z2 = shift(&(&z * &z), -wi(wg));
    let mut power = z;
    let mut sum = BigInt::zero();
    let mut k: u64 = 0;
    while !power.is_zero() {
        sum += &power / BigInt::from(2 * k + 1);
        power = shift(&(&power * &z2), -wi(wg));
        k += 1;
    }
    let b_bits = u64::try_from(bits(&BigInt::from(b))).unwrap_or(0);
    let scaled_ln2 = shift(&ln2(wg + b_bits + 2), -wi(b_bits + 2));
    let total = (sum << by(roots + 1)) + scaled_ln2 * b;
    shift(&total, -wi(wg - w))
}

/// (sin x·2^w, cos x·2^w) for x = X/2^w.
pub(crate) fn sin_cos(x: &BigInt, w: u64) -> (BigInt, BigInt) {
    let most = reductions(w);
    // Guard bits: 2 per halving (the recurrence below multiplies errors by about 4 per step),
    // and up to `most` more for the square root that gives sin (see below).
    let wg = w + GUARD + 3 * most;
    let xg = shift(x, wi(wg - w));
    // x = n·π/2 + r, |r| ≤ π/4. π/2 needs about as many more bits as n has, both to find n
    // (an error of 2^-wg in π/2 moves x/(π/2) by |n|·2^-wg) and to subtract n·π/2 exactly
    // enough. n has at most the bits of x's integer part, plus one.
    let int_bits = u64::try_from(bits(&xg) - wi(wg)).unwrap_or(0) + 2;
    let half_pi = pi(wg + int_bits) >> 1;
    let n = div_round(&shift(&xg, wi(int_bits)), &half_pi);
    let r = xg - shift(&(&n * half_pi), -wi(int_bits));
    // |r| ≈ 2^-small. A small r already makes the series converge fast, so it needs fewer
    // halvings; a tiny r needs none.
    let small = u64::try_from(wi(wg) - bits(&r)).unwrap_or(0);
    let halvings = most.saturating_sub(small);
    let unit = one(wg);
    let r2 = shift(&(&r * &r), -wi(wg));
    let (sin, cos) = if halvings == 0 {
        // Direct series for sin r and cos r.
        let mut sin = BigInt::zero();
        let mut term = r.clone();
        let mut k: u64 = 1;
        while !term.is_zero() {
            sin += &term;
            term = -(shift(&(&term * &r2), -wi(wg)) / BigInt::from((k + 1) * (k + 2)));
            k += 2;
        }
        let mut cos = BigInt::zero();
        let mut term = unit.clone();
        let mut k: u64 = 0;
        while !term.is_zero() {
            cos += &term;
            term = -(shift(&(&term * &r2), -wi(wg)) / BigInt::from((k + 1) * (k + 2)));
            k += 2;
        }
        (sin, cos)
    } else {
        // d = 1 − cos(r/2^h) by its series, then d ← 2d(2 − d) h times gives 1 − cos r:
        // one multiplication per step, and d keeps its relative precision.
        let t = shift(&r, -wi(halvings));
        let t2 = shift(&(&t * &t), -wi(wg));
        let mut d = BigInt::zero();
        let mut term = &t2 >> 1; // t²/2!
        let mut k: u64 = 2;
        while !term.is_zero() {
            d += &term;
            term = -(shift(&(&term * &t2), -wi(wg)) / BigInt::from((k + 1) * (k + 2)));
            k += 2;
        }
        let two = &unit << 1;
        for _ in 0..halvings {
            d = shift(&(&d * (&two - &d)), 1 - wi(wg));
        }
        // sin r = ±√(d(2 − d)); |r| > 2^-most here, so the root loses at most `most` bits.
        let mut sin = num_integer::Roots::sqrt(&(&d * (&two - &d)));
        if r.is_negative() {
            sin = -sin;
        }
        (sin, &unit - d)
    };
    let quadrant = num_integer::Integer::mod_floor(&n, &BigInt::from(4));
    let quadrant = u32::try_from(&quadrant).unwrap_or(0);
    let (s, c) = match quadrant {
        0 => (sin, cos),
        1 => (cos, -sin),
        2 => (-sin, -cos),
        _ => (-cos, sin),
    };
    let g = -wi(wg - w);
    (shift(&s, g), shift(&c, g))
}

/// atan(x)·2^w for x = X/2^w.
pub(crate) fn atan(x: &BigInt, w: u64) -> BigInt {
    let halvings = reductions(w);
    let wg = w + GUARD + halvings;
    let unit = one(wg);
    let mut xg = shift(x, wi(wg - w));
    let negative = xg.is_negative();
    xg = xg.abs();
    // For x > 1, atan x = π/2 - atan(1/x).
    let inverted = xg > unit;
    if inverted {
        xg = div_round(&(BigInt::one() << by(2 * wg)), &xg);
    }
    // atan x = 2 atan(x / (1 + √(1 + x²))), applied `halvings` times.
    for _ in 0..halvings {
        let x2 = shift(&(&xg * &xg), -wi(wg));
        let root = num_integer::Roots::sqrt(&((&unit + x2) << by(wg)));
        xg = div_round(&(&xg << by(wg)), &(&unit + root));
    }
    let x2 = shift(&(&xg * &xg), -wi(wg));
    let mut power = xg;
    let mut sum = BigInt::zero();
    let mut k: u64 = 0;
    while !power.is_zero() {
        let term = &power / BigInt::from(2 * k + 1);
        if k % 2 == 1 {
            sum -= term;
        } else {
            sum += term;
        }
        power = shift(&(&power * &x2), -wi(wg));
        k += 1;
    }
    let mut result = sum << by(halvings);
    if inverted {
        result = (pi(wg) >> 1) - result;
    }
    if negative {
        result = -result;
    }
    shift(&result, -wi(wg - w))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The series term by term, as it was summed before binary splitting.
    fn inverse_series_by_terms(n: u32, w: u64, alternate: bool) -> BigInt {
        let n = BigInt::from(n);
        let n2 = &n * &n;
        let mut power = one(w) / &n;
        let mut sum = BigInt::zero();
        let mut k: u64 = 0;
        while !power.is_zero() {
            let term = &power / BigInt::from(2 * k + 1);
            if alternate && k % 2 == 1 {
                sum -= term;
            } else {
                sum += term;
            }
            power /= &n2;
            k += 1;
        }
        sum
    }

    /// Binary splitting is within one unit at scale w of the series summed term by term with
    /// 64 more bits (whose own error is then far below a unit), for the series that π and ln 2
    /// use and others, at many precisions.
    /// The general kernel's value of p/q at scale w + 64, shifted to scale w.
    fn general(kernel: fn(&BigInt, u64) -> BigInt, p: i64, q: i64, w: u64) -> BigInt {
        let wg = w + 64;
        let x = div_round(&(BigInt::from(p) << by(wg)), &BigInt::from(q));
        shift(&kernel(&x, wg), -64)
    }

    #[test]
    fn atan_by_splitting_is_within_a_unit() {
        let cases = [
            (1, 7),
            (-1, 7),
            (1, 2),
            (-1, 2),
            (3, 7),
            (1, 1_000_000),
            (12_345, 98_765),
        ];
        for (p, q) in cases {
            for w in [1, 2, 10, 64, 100, 1000, 3500] {
                let split = odd_series(&BigInt::from(p), &BigInt::from(q), w, true);
                let reference = general(atan, p, q, w);
                assert!(
                    (&split - &reference).abs() <= BigInt::one(),
                    "{p}/{q} w={w}"
                );
            }
        }
    }

    #[test]
    fn ln_by_splitting_is_within_two_units() {
        let cases = [
            (2, 1),
            (3, 1),
            (10, 1),
            (1, 3),
            (7, 8),
            (8, 7),
            (1_000_001, 1_000_000),
            (1, 1_000_000_007),
            (u32::MAX.into(), 3),
        ];
        for (p, q) in cases {
            for w in [1, 2, 10, 64, 100, 1000, 3500] {
                let split = ln_rational(&BigInt::from(p), &BigInt::from(q), w);
                let reference = general(ln, p, q, w);
                assert!(
                    (&split - &reference).abs() <= BigInt::from(2),
                    "{p}/{q} w={w}"
                );
            }
        }
    }

    #[test]
    fn exp_rational_is_within_a_unit() {
        for (p, q) in [
            (1, 1),
            (-1, 1),
            (3, 5),
            (-3, 5),
            (1, 2),
            (0, 1),
            (1, 1000),
            (-999, 1000),
        ] {
            let (pb, qb) = (BigInt::from(p), BigInt::from(q));
            for w in [1, 2, 10, 64, 100, 1000, 3500, 10_000] {
                let split = exp_rational(&pb, &qb, w);
                // The general kernel, given p/q exactly at 64 more bits, and its own error of a
                // few units there.
                let wg = w + 64;
                let x = div_round(&(&pb << by(wg)), &qb);
                let reference = shift(&exp(&x, wg), -64);
                assert!(
                    (&split - &reference).abs() <= BigInt::one(),
                    "{p}/{q} w={w}"
                );
            }
        }
    }

    #[test]
    fn binary_splitting_is_within_a_unit() {
        for (n, alternate) in [(5, true), (239, true), (3, false), (2, false), (7, true)] {
            for w in [1, 2, 3, 10, 63, 64, 65, 100, 1000, 3500, 10_000] {
                let split = inverse_series(n, w, alternate);
                let reference = shift(&inverse_series_by_terms(n, w + 64, alternate), -64);
                assert!((&split - &reference).abs() <= BigInt::one(), "n={n} w={w}");
            }
        }
    }

    fn to_f64(v: &BigInt, w: u64) -> f64 {
        num_traits::ToPrimitive::to_f64(v).unwrap_or(f64::NAN)
            / 2f64.powi(i32::try_from(w).unwrap_or(0))
    }

    fn fixed(v: f64, w: u64) -> BigInt {
        #[allow(clippy::cast_possible_truncation)]
        let i = (v * 2f64.powi(52)) as i64;
        shift(&BigInt::from(i), wi(w) - 52)
    }

    #[test]
    fn kernels_match_f64() {
        let w = 200;
        let close = |a: f64, b: f64| (a - b).abs() < 1e-12 * b.abs().max(1.0);
        assert!(close(to_f64(&pi(w), w), std::f64::consts::PI));
        assert!(close(to_f64(&ln2(w), w), std::f64::consts::LN_2));
        for v in [-30.0, -2.5, -1e-9, 0.0, 0.3, 1.0, 7.0, 100.0] {
            let x = fixed(v, w);
            assert!(close(to_f64(&exp(&x, w), w), v.exp()), "exp {v}");
            let (s, c) = sin_cos(&x, w);
            assert!(close(to_f64(&s, w), v.sin()), "sin {v}");
            assert!(close(to_f64(&c, w), v.cos()), "cos {v}");
            assert!(close(to_f64(&atan(&x, w), w), v.atan()), "atan {v}");
            if v > 0.0 {
                assert!(close(to_f64(&ln(&x, w), w), v.ln()), "ln {v}");
            }
        }
    }

    /// An argument whose integer part has more bits than the working precision: the reduction
    /// by π/2 must still leave |r| ≤ π/4. Reference values from a 400-digit computation.
    #[test]
    fn sin_cos_of_huge_arguments() {
        let close = |a: f64, b: f64| (a - b).abs() < 1e-12;
        for (exponent, sine) in [
            (62, 0.557_451_220_581_189_8),
            (80, -0.056_589_924_428_181_88),
            (100, -0.372_376_123_661_276_7),
        ] {
            // At 72 bits the integer part of 10^62 (206 bits) is far wider than the precision.
            let w: u64 = 72;
            let x = num_traits::pow(BigInt::from(10), exponent) << by(w);
            let (s, c) = sin_cos(&x, w);
            let (s, c) = (to_f64(&s, w), to_f64(&c, w));
            assert!(close(s, sine), "sin 10^{exponent} = {s}");
            assert!(close(s * s + c * c, 1.0), "cos 10^{exponent} = {c}");
        }
    }

    #[test]
    fn shift_rounds_to_nearest() {
        assert_eq!(shift(&BigInt::from(5), -1), BigInt::from(3));
        assert_eq!(shift(&BigInt::from(-5), -1), BigInt::from(-2));
        assert_eq!(shift(&BigInt::from(-7), -2), BigInt::from(-2));
        assert_eq!(
            div_round(&BigInt::from(7), &BigInt::from(2)),
            BigInt::from(4)
        );
        assert_eq!(
            div_round(&BigInt::from(-7), &BigInt::from(2)),
            BigInt::from(-3)
        );
    }
}
