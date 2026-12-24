//! Computed reals (spec §3.1): values that produce as many correct digits as are asked for.
//!
//! A computed real is a graph of operations ([`Node`]). Its digits are found with **ball
//! arithmetic**: the whole graph is evaluated bottom-up at one working precision *W*, and every
//! intermediate result is a midpoint with about *W* significant bits plus a proven bound on its
//! error (the radius). If the result's radius is too wide for the digits needed, *W* is doubled
//! and the graph is evaluated again. Digits are only given once the radius proves them, so the
//! result is always correct; a poor bound only costs another pass.
//!
//! - **No recursion.** Evaluation is a loop over the graph in post-order, with an explicit
//!   stack, and so is dropping a value, so the native stack does not grow with its depth.
//! - **Work limits** (spec §3.1, decision 0011): nodes and depth are counted when a node is made,
//!   and no step may work at more bits than `limits.work_digits` allows. The limits are the
//!   settings of the statement running, in [`RealLimits`].
//!
//! The kernels in `fixed.rs` compute the functions; this module tracks the error bounds.

use super::fixed::{self, bits, div_round, shift};
use crate::number::big::{BigInt, by};
use crate::number::big::{BigRational, Fraction};
use num_traits::{Signed, ToPrimitive, Zero};
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;

/// The work limits of computed reals (spec §3.1), from the `limits.*` settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RealLimits {
    /// The most nodes a computed real may be built from, counting shared parts once.
    pub nodes: u32,
    /// The deepest a computed real may be nested.
    pub depth: u32,
    /// The working precision any single step may use.
    pub step_bits: i64,
    /// The most bits a computed real's value may take when written out as an exact number.
    pub number_bits: u64,
}

impl RealLimits {
    /// The limits with the settings' defaults.
    pub(crate) const DEFAULT: RealLimits = RealLimits {
        nodes: 100_000,
        depth: 10_000,
        step_bits: 262_144,
        number_bits: 16_777_216,
    };

    /// The working precision past which [`enclose`] gives up.
    pub(crate) fn working_bits(self) -> u64 {
        2 * self.step_bits.unsigned_abs()
    }
}

thread_local! {
    /// The limits of the statement running on this thread. A session sets them before it
    /// computes anything, so sessions on one thread do not see each other's.
    static LIMITS: Cell<RealLimits> = const { Cell::new(RealLimits::DEFAULT) };
}

/// Sets the limits for what this thread computes next.
pub(crate) fn set_limits(limits: RealLimits) {
    LIMITS.with(|l| l.set(limits));
}

/// The limits in effect.
pub(crate) fn limits() -> RealLimits {
    LIMITS.with(Cell::get)
}

/// The bound on a kernel's own error, in units of its last place. The kernels work with 64
/// guard bits, so their real error is far smaller; the fixture tests check the digits.
const KERNEL_ULPS: u64 = 4;

/// A computation went past a work limit (spec §3.1): the *too complex* error, with the limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TooComplex {
    /// More than [`RealLimits::nodes`] operations.
    Nodes,
    /// More than [`RealLimits::depth`] levels.
    Depth,
    /// A step would need more than [`RealLimits::step_bits`] bits.
    Precision,
    /// A value written out exactly would need more than [`RealLimits::number_bits`] bits,
    /// such as 31^(π·10^12) compared with 5.
    Size,
}

/// Fails if m·2^e, written out as an integer or a fraction, would need more than
/// [`RealLimits::number_bits`] bits.
pub(crate) fn check_size(m: &BigInt, e: i64) -> Result<(), TooComplex> {
    let bits = crate::number::big::Bits::bits(m).saturating_add(e.max(0).unsigned_abs());
    let most = limits().number_bits;
    if bits > most || e.unsigned_abs() > most {
        return Err(TooComplex::Size);
    }
    crate::usage::real_limit(
        crate::settings::Limit::WrittenDigits,
        bits.max(e.unsigned_abs()),
    );
    Ok(())
}

/// Why evaluating a real stopped: a work limit, or the user cancelled the statement (spec
/// §5.3). Building a real can only hit a limit; only evaluating it can be interrupted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EvalError {
    TooComplex(TooComplex),
    Interrupted,
}

impl From<TooComplex> for EvalError {
    fn from(e: TooComplex) -> Self {
        EvalError::TooComplex(e)
    }
}

pub(crate) type Real = Rc<Node>;

#[derive(Debug)]
pub(crate) enum Op {
    Rational(BigRational),
    Pi,
    Add(Real, Real),
    Neg(Real),
    Abs(Real),
    Mul(Real, Real),
    /// 1/x. Only made for a value proven non-zero.
    Inv(Real),
    /// x·2^n.
    Shift(Real, i64),
    /// √x. Only made for a value proven non-negative.
    Sqrt(Real),
    Exp(Real),
    /// ln x. Only made for a value proven positive.
    Ln(Real),
    Sin(Real),
    Cos(Real),
    Atan(Real),
}

#[derive(Debug)]
pub(crate) struct Node {
    op: Op,
    /// An upper bound on the number of distinct nodes, exact once it has been counted.
    size: u32,
    depth: u32,
    /// The ball from the most precise evaluation so far, with its working precision.
    ball: RefCell<Option<(u64, Ball)>>,
}

impl Op {
    fn children(&self) -> Vec<&Real> {
        match self {
            Op::Rational(_) | Op::Pi => Vec::new(),
            Op::Add(a, b) | Op::Mul(a, b) => vec![a, b],
            Op::Neg(a)
            | Op::Abs(a)
            | Op::Inv(a)
            | Op::Shift(a, _)
            | Op::Sqrt(a)
            | Op::Exp(a)
            | Op::Ln(a)
            | Op::Sin(a)
            | Op::Cos(a)
            | Op::Atan(a) => vec![a],
        }
    }
}

/// The number of distinct nodes reachable from `children` plus one, or `None` past the limit.
fn count_distinct(children: &[&Real], most: u32) -> Option<u32> {
    let mut seen: HashSet<*const Node> = HashSet::new();
    let mut stack: Vec<&Real> = children.to_vec();
    while let Some(node) = stack.pop() {
        if seen.insert(Rc::as_ptr(node)) {
            if seen.len() >= most as usize {
                return None;
            }
            stack.extend(node.op.children());
        }
    }
    u32::try_from(seen.len() + 1).ok()
}

/// Makes a node, checking the node and depth limits.
pub(crate) fn make(op: Op) -> Result<Real, TooComplex> {
    let children = op.children();
    let depth = 1 + children.iter().map(|c| c.depth).max().unwrap_or(0);
    let most = limits();
    if depth > most.depth {
        return Err(TooComplex::Depth);
    }
    crate::usage::real_limit(crate::settings::Limit::RealDepth, u64::from(depth));
    let bound = children
        .iter()
        .fold(1_u32, |acc, c| acc.saturating_add(c.size));
    let size = if bound <= most.nodes {
        bound
    } else {
        // The bound counts shared parts more than once; count them exactly.
        count_distinct(&children, most.nodes).ok_or(TooComplex::Nodes)?
    };
    crate::usage::real_limit(crate::settings::Limit::RealSize, u64::from(size));
    drop(children);
    Ok(Rc::new(Node {
        op,
        size,
        depth,
        ball: RefCell::new(None),
    }))
}

impl Drop for Node {
    /// Drops deep values without recursion.
    fn drop(&mut self) {
        let mut stack: Vec<Real> = Vec::new();
        take_children(&mut self.op, &mut stack);
        while let Some(child) = stack.pop() {
            if let Ok(mut node) = Rc::try_unwrap(child) {
                take_children(&mut node.op, &mut stack);
            }
        }
    }
}

fn take_children(op: &mut Op, out: &mut Vec<Real>) {
    match std::mem::replace(op, Op::Pi) {
        Op::Rational(_) | Op::Pi => {}
        Op::Add(a, b) | Op::Mul(a, b) => {
            out.push(a);
            out.push(b);
        }
        Op::Neg(a)
        | Op::Abs(a)
        | Op::Inv(a)
        | Op::Shift(a, _)
        | Op::Sqrt(a)
        | Op::Exp(a)
        | Op::Ln(a)
        | Op::Sin(a)
        | Op::Cos(a)
        | Op::Atan(a) => out.push(a),
    }
}

// ---- radii ----

/// An upper bound m·2^e on an error, with a 32-bit mantissa. Every operation rounds up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Rad {
    m: u64,
    e: i64,
}

impl Rad {
    const ZERO: Rad = Rad { m: 0, e: 0 };

    /// 2^e.
    fn pow2(e: i64) -> Rad {
        Rad { m: 1, e }
    }

    /// Rounds a mantissa up to 32 bits.
    fn normalize(v: u128, e: i64) -> Rad {
        let b = 128 - i64::from(v.leading_zeros());
        if b <= 32 {
            return Rad {
                m: u64::try_from(v).unwrap_or(u64::MAX),
                e,
            };
        }
        let s = b - 32;
        let mut m = v >> s;
        if m << s != v {
            m += 1;
        }
        Rad {
            m: u64::try_from(m).unwrap_or(u64::MAX),
            e: e + s,
        }
    }

    /// An upper bound on |m|·2^e.
    fn of(m: &BigInt, e: i64) -> Rad {
        let b = bits(m);
        if b <= 64 {
            return Rad::normalize(u128::from(m.abs().to_u64().unwrap_or(u64::MAX)), e);
        }
        let s = b - 40;
        let top = (m.abs() >> by(s.unsigned_abs()))
            .to_u64()
            .unwrap_or(u64::MAX)
            + 1;
        Rad::normalize(u128::from(top), e + s)
    }

    fn is_zero(self) -> bool {
        self.m == 0
    }

    fn add(self, other: Rad) -> Rad {
        if self.is_zero() {
            return other;
        }
        if other.is_zero() {
            return self;
        }
        let (a, b) = if self.e >= other.e {
            (self, other)
        } else {
            (other, self)
        };
        let d = a.e - b.e;
        if d >= 64 {
            // b < 2^(b.e + 32) ≤ 2^(a.e - 32): add that, at a 2^-32 step below a's unit.
            return Rad::normalize((u128::from(a.m) << 32) + 1, a.e - 32);
        }
        Rad::normalize((u128::from(a.m) << d) + u128::from(b.m), b.e)
    }

    fn mul(self, other: Rad) -> Rad {
        Rad::normalize(u128::from(self.m) * u128::from(other.m), self.e + other.e)
    }

    fn shl(self, n: i64) -> Rad {
        Rad {
            m: self.m,
            e: self.e + n,
        }
    }

    /// The smallest k with self ≤ 2^k.
    fn exponent(self) -> i64 {
        if self.m <= 1 {
            return self.e;
        }
        self.e + 64 - i64::from((self.m - 1).leading_zeros())
    }

    /// ⌈self / 2^s⌉ as an integer.
    fn ceil_at(self, s: i64) -> BigInt {
        let m = BigInt::from(self.m);
        let k = self.e - s;
        if k >= 0 {
            m << by(k.unsigned_abs())
        } else {
            let k = k.unsigned_abs();
            let q: BigInt = &m >> by(k);
            if &q << by(k) == m { q } else { q + 1 }
        }
    }
}

// ---- balls ----

/// A value in [m·2^e − r, m·2^e + r]. `r = None` means the bound is unknown (for example the
/// ball for 1/x when x's ball still contains 0); a wider precision is then needed.
#[derive(Clone, Debug)]
pub(crate) struct Ball {
    m: BigInt,
    e: i64,
    r: Option<Rad>,
}

impl Ball {
    fn unknown() -> Ball {
        Ball {
            m: BigInt::zero(),
            e: 0,
            r: None,
        }
    }

    /// m·2^e rounded to `w` significant bits, with `r` plus the rounding error.
    fn rounded(m: BigInt, e: i64, r: Option<Rad>, w: u64) -> Ball {
        let b = bits(&m);
        let w = i64::try_from(w).unwrap_or(i64::MAX);
        if b <= w {
            return Ball { m, e, r };
        }
        let s = b - w;
        Ball {
            m: shift(&m, -s),
            e: e + s,
            r: r.map(|r| r.add(Rad::pow2(e + s - 1))),
        }
    }

    /// An upper bound on |x|.
    fn upper(&self) -> Option<Rad> {
        Some(Rad::of(&self.m, self.e).add(self.r?))
    }

    /// (L, k) with 0 < L·2^e ≤ |x|, and 2^k ≤ |x|: a lower bound, if the ball excludes 0.
    fn lower(&self) -> Option<(BigInt, i64)> {
        let r = self.r?.ceil_at(self.e);
        let l = self.m.abs() - r;
        if !l.is_positive() {
            return None;
        }
        let k = bits(&l) - 1 + self.e;
        Some((l, k))
    }
}

// ---- evaluation ----

/// The kernel precision for a result near 2^`magnitude` with `w` significant bits, at least as
/// fine as the input's scale `e`.
fn kernel_scale(w: u64, magnitude: i64, e: i64) -> Result<u64, TooComplex> {
    let wi = i64::try_from(w).unwrap_or(i64::MAX);
    let scale = (wi - magnitude).max(-e).max(0) + 8;
    if scale > limits().step_bits + 64 {
        return Err(TooComplex::Precision);
    }
    crate::usage::real_limit(
        crate::settings::Limit::WorkDigits,
        scale.saturating_sub(64).unsigned_abs(),
    );
    Ok(u64::try_from(scale).unwrap_or(0))
}

/// m·2^e as an `f64`: 0 below its range, infinite above it.
fn to_f64(m: &BigInt, e: i64) -> f64 {
    let s = (bits(m) - 64).max(0);
    let top = ToPrimitive::to_f64(&(m >> by(s.unsigned_abs()))).unwrap_or(0.0);
    let e = (e + s).clamp(-2000, 2000);
    top * 2f64.powi(i32::try_from(e).unwrap_or(0))
}

/// Applies a kernel at kernel scale `scale`. `lip` gives a bound on |f'| over the ball, from
/// the ball's total radius and the kernel's result (as m·2^-scale).
fn apply(
    x: &Ball,
    w: u64,
    scale: u64,
    f: impl Fn(&BigInt, u64) -> BigInt,
    lip: impl Fn(Rad, &BigInt, i64) -> Rad,
) -> Result<Ball, TooComplex> {
    let Some(r) = x.r else {
        return Ok(Ball::unknown());
    };
    let s = i64::try_from(scale).unwrap_or(0);
    // The input at the kernel's scale; exact when scale ≥ -e. For sin of 31^(π·10^12) that is
    // the whole integer part, too large to write out.
    check_size(&x.m, x.e + s)?;
    let input = shift(&x.m, x.e + s);
    let input_error = if x.e + s >= 0 {
        Rad::ZERO
    } else {
        Rad::pow2(-s - 1)
    };
    let result = f(&input, scale);
    let r = r.add(input_error);
    let radius = r
        .mul(lip(r, &result, s))
        .add(Rad::normalize(u128::from(KERNEL_ULPS), -s));
    Ok(Ball::rounded(result, -s, Some(radius), w))
}

/// The ball of a kernel `f` that takes an exact argument and returns its value at a scale s
/// with an error of at most `KERNEL_ULPS` units. The result is at least 2^-`tiny` in size, so
/// scale w + 8 + `tiny` gives w significant bits.
fn exact_kernel(w: u64, tiny: i64, f: impl Fn(u64) -> BigInt) -> Ball {
    let s = w + 8 + tiny.unsigned_abs();
    let m = f(s);
    let si = i64::try_from(s).unwrap_or(i64::MAX);
    Ball::rounded(
        m,
        -si,
        Some(Rad::normalize(u128::from(KERNEL_ULPS), -si)),
        w,
    )
}

/// (p, q) if `x` is an exact rational p/q with p and q of at most 64 bits (q > 0).
fn small_rational(x: &Real) -> Option<(&BigInt, &BigInt)> {
    let Op::Rational(r) = &x.op else {
        return None;
    };
    let (p, q) = (r.numer(), r.denom());
    (bits(p) <= 64 && bits(q) <= 64).then_some((p, q))
}

/// A small exact p/q with |p/q| ≤ 1 (see `fixed::exp_rational`).
fn small_exponent(x: &Real) -> Option<(&BigInt, &BigInt)> {
    small_rational(x).filter(|(p, q)| p.abs() <= **q)
}

/// A small exact p/q with 0 < |p/q| ≤ 1/2.
fn small_atan_argument(x: &Real) -> Option<(&BigInt, &BigInt)> {
    small_rational(x).filter(|(p, q)| !p.is_zero() && p.abs() * 2 <= **q)
}

/// A small exact p/q > 0 other than 1.
fn small_log_argument(x: &Real) -> Option<(&BigInt, &BigInt)> {
    small_rational(x).filter(|(p, q)| p.is_positive() && p != q)
}

/// |f'| ≤ 1 (sin, cos, atan).
fn one(_: Rad, _: &BigInt, _: i64) -> Rad {
    Rad::pow2(0)
}

/// An upper bound on 1/(L·2^e), for L > 0.
fn recip(l: &BigInt, e: i64) -> Rad {
    let s = (bits(l) - 32).max(0);
    // L ≥ t·2^s, so 1/L ≤ ⌈2^64/t⌉·2^(-64-s).
    let t = (l >> by(s.unsigned_abs())).to_u128().unwrap_or(1).max(1);
    let q = (1u128 << 64).div_ceil(t);
    Rad::normalize(q, -64 - s - e)
}

// One arm per operation; splitting them up would scatter the error-bound reasoning.
#[allow(clippy::too_many_lines)]
fn evaluate(node: &Node, w: u64, ball_of: &dyn Fn(&Real) -> Ball) -> Result<Ball, TooComplex> {
    let wi = i64::try_from(w).unwrap_or(i64::MAX);
    Ok(match &node.op {
        Op::Rational(q) => {
            let (n, d) = (q.numer(), q.denom());
            if n.is_zero() {
                return Ok(Ball {
                    m: BigInt::zero(),
                    e: 0,
                    r: Some(Rad::ZERO),
                });
            }
            // q ≈ m·2^-k with about w bits
            let k = wi + bits(d) - bits(n) + 2;
            let m = if k >= 0 {
                div_round(&(n << by(k.unsigned_abs())), d)
            } else {
                div_round(n, &(d << by(k.unsigned_abs())))
            };
            let exact = (&m * d) == shift(n, k) && k >= 0;
            let r = if exact { Rad::ZERO } else { Rad::pow2(-k - 1) };
            Ball::rounded(m, -k, Some(r), w)
        }
        Op::Pi => {
            let s = w + 8;
            let m = fixed::pi(s);
            let si = i64::try_from(s).unwrap_or(0);
            Ball::rounded(
                m,
                -si,
                Some(Rad::normalize(u128::from(KERNEL_ULPS), -si)),
                w,
            )
        }
        Op::Add(a, b) => {
            let (a, b) = (ball_of(a), ball_of(b));
            let (Some(ra), Some(rb)) = (a.r, b.r) else {
                return Ok(Ball::unknown());
            };
            let r = ra.add(rb);
            // A part far below the other's last place only widens the radius.
            let (big, small) = if a.e >= b.e { (&a, &b) } else { (&b, &a) };
            let small_top = bits(&small.m) + small.e;
            if !big.m.is_zero() && small_top < big.e - 2 {
                let r = r.add(Rad::of(&small.m, small.e));
                Ball::rounded(big.m.clone(), big.e, Some(r), w)
            } else {
                let e = a.e.min(b.e);
                let m = shift(&a.m, a.e - e) + shift(&b.m, b.e - e);
                Ball::rounded(m, e, Some(r), w)
            }
        }
        Op::Neg(a) => {
            let a = ball_of(a);
            Ball { m: -a.m, ..a }
        }
        Op::Abs(a) => {
            // ||x| − |m|| ≤ |x − m|, so the radius carries over.
            let a = ball_of(a);
            Ball { m: a.m.abs(), ..a }
        }
        Op::Shift(a, n) => {
            let a = ball_of(a);
            Ball {
                e: a.e + n,
                r: a.r.map(|r| r.shl(*n)),
                m: a.m,
            }
        }
        Op::Mul(a, b) => {
            let (a, b) = (ball_of(a), ball_of(b));
            let (Some(ra), Some(rb)) = (a.r, b.r) else {
                return Ok(Ball::unknown());
            };
            // |xy − mamb| ≤ |ma|·rb + |mb|·ra + ra·rb
            let r = Rad::of(&a.m, a.e)
                .mul(rb)
                .add(Rad::of(&b.m, b.e).mul(ra))
                .add(ra.mul(rb));
            Ball::rounded(&a.m * &b.m, a.e + b.e, Some(r), w)
        }
        Op::Inv(a) => {
            let a = ball_of(a);
            let (Some(r), Some((_, k))) = (a.r, a.lower()) else {
                return Ok(Ball::unknown());
            };
            // 1/(m·2^e) = 2^(-e)/m, with about w bits: scale 2^(-e - bits(m) - w)
            let er = -a.e - bits(&a.m) - wi;
            let num = a.m.signum() << by(u64::try_from(-a.e - er).unwrap_or(0));
            let m = div_round(&num, &a.m.abs());
            // |1/x − 1/mid| ≤ r / (|x|·|mid|) ≤ r·2^(-2k)
            let radius = r.shl(-2 * k).add(Rad::pow2(er - 1));
            Ball::rounded(m, er, Some(radius), w)
        }
        Op::Sqrt(a) => {
            let a = ball_of(a);
            let Some(r) = a.r else {
                return Ok(Ball::unknown());
            };
            match a.lower() {
                Some((_, k)) if a.m.is_positive() => {
                    // Make the exponent even and the mantissa at least 2w + 2 bits.
                    let need = (2 * wi + 2 - bits(&a.m)).max(0);
                    let t = need + (a.e - need).rem_euclid(2);
                    let m = &a.m << by(t.unsigned_abs());
                    let e = (a.e - t) / 2;
                    let root = num_integer::Roots::sqrt(&m);
                    // √ has slope 1/(2√x) ≤ 2^(-1 - ⌊k/2⌋)
                    let lip = -1 - k.div_euclid(2);
                    let radius = r.shl(lip).add(Rad::pow2(e));
                    Ball::rounded(root, e, Some(radius), w)
                }
                _ => {
                    // The ball touches 0 (x ≥ 0 is known): √x is in [0, √upper].
                    let Some(up) = a.upper() else {
                        return Ok(Ball::unknown());
                    };
                    let half = (up.exponent() + 1).div_euclid(2);
                    Ball {
                        m: BigInt::zero(),
                        e: 0,
                        r: Some(Rad::pow2(half)),
                    }
                }
            }
        }
        // e^q for a small exact q, |q| ≤ 1, such as e itself: binary splitting of the series,
        // without reducing the argument. The result is in [1/e, e], so scale w + 8 gives w
        // significant bits.
        Op::Exp(a) if small_exponent(a).is_some() => {
            let Some((p, q)) = small_exponent(a) else {
                unreachable!("checked by the guard")
            };
            exact_kernel(w, 0, |s| fixed::exp_rational(p, q, s))
        }
        Op::Exp(a) => {
            let a = ball_of(a);
            let Some(radius) = a.r else {
                return Ok(Ball::unknown());
            };
            // exp x = 2^k·exp(x − k ln 2): the kernel only sees a small argument, and the
            // result's size goes into the exponent, so exp(10^7) costs no more than exp(1).
            let mid = to_f64(&a.m, a.e);
            if mid.is_nan() || mid.abs() >= 2f64.powi(50) {
                return Err(TooComplex::Precision);
            }
            #[allow(clippy::cast_possible_truncation)]
            let k = (mid * std::f64::consts::LOG2_E).round() as i64;
            let reduced = if k == 0 {
                a
            } else {
                let k_bits = 64 - i64::from(k.unsigned_abs().leading_zeros());
                let s = wi + k_bits + 16;
                let l = fixed::ln2(u64::try_from(s).unwrap_or(0));
                // k ln 2 ≈ k·l·2^-s, with error at most |k|·ulps·2^-s
                let e = a.e.min(-s);
                let m = shift(&a.m, a.e - e) - shift(&(BigInt::from(k) * l), -s - e);
                let error =
                    Rad::normalize(u128::from(k.unsigned_abs()) * u128::from(KERNEL_ULPS), -s);
                Ball::rounded(m, e, Some(radius.add(error)), w + 8)
            };
            let scale = kernel_scale(w, 1, reduced.e)?;
            let b = apply(&reduced, w, scale, fixed::exp, |r, result, s| {
                // exp' = exp ≤ exp(mid)·exp(r), with exp(mid) ≤ (|m| + ulps)·2^-s and
                // exp(r) ≤ 1 + 2r for r ≤ 1.
                let at_mid = Rad::of(&(result.abs() + KERNEL_ULPS), -s);
                if r.exponent() <= 0 {
                    at_mid.mul(Rad::pow2(0).add(r.shl(1)))
                } else {
                    // A wide ball: exp(r) < 2^(2r).
                    let wide = r
                        .ceil_at(0)
                        .to_i64()
                        .unwrap_or(limits().step_bits)
                        .saturating_mul(2);
                    at_mid.shl(wide.min(limits().step_bits))
                }
            })?;
            Ball {
                m: b.m,
                e: b.e + k,
                r: b.r.map(|r| r.shl(k)),
            }
        }
        // ln q for a small exact q > 0 other than 1: binary splitting (see fixed::ln_rational).
        // |ln(p/q)| ≥ |p − q|/max(p, q), so the scale grows by that many bits to keep w
        // significant ones.
        Op::Ln(a) if small_log_argument(a).is_some() => {
            let Some((p, q)) = small_log_argument(a) else {
                unreachable!("checked by the guard")
            };
            let tiny = (bits(p).max(bits(q)) - bits(&(p - q)) + 1).max(0);
            exact_kernel(w, tiny, |s| fixed::ln_rational(p, q, s))
        }
        Op::Ln(a) => {
            let a = ball_of(a);
            let Some((l, _)) = a.lower() else {
                return Ok(Ball::unknown());
            };
            let scale = kernel_scale(w, 0, a.e)?;
            // ln' = 1/x ≤ 1/lower
            let lip = recip(&l, a.e);
            apply(&a, w, scale, fixed::ln, |_, _, _| lip)?
        }
        // atan q for a small exact q, 0 < |q| ≤ 1/2: binary splitting of its series.
        // |atan q| ≥ 0.9|q| ≥ 2^(bits(p) − bits(q) − 2).
        Op::Atan(a) if small_atan_argument(a).is_some() => {
            let Some((p, q)) = small_atan_argument(a) else {
                unreachable!("checked by the guard")
            };
            let tiny = (bits(q) - bits(p) + 2).max(0);
            exact_kernel(w, tiny, |s| fixed::odd_series(p, q, s, true))
        }
        Op::Sin(a) | Op::Cos(a) | Op::Atan(a) => {
            let a = ball_of(a);
            // For sin and atan the result can be as small as the input.
            let magnitude = (bits(&a.m) + a.e).min(0);
            let scale = kernel_scale(w, magnitude, a.e)?;
            match &node.op {
                Op::Sin(_) => apply(&a, w, scale, |x, s| fixed::sin_cos(x, s).0, one)?,
                Op::Cos(_) => apply(&a, w, scale, |x, s| fixed::sin_cos(x, s).1, one)?,
                _ => apply(&a, w, scale, fixed::atan, one)?,
            }
        }
    })
}

/// The ball of `node` at working precision `w`, evaluating its graph bottom-up.
fn ball(root: &Real, w: u64) -> Result<Ball, EvalError> {
    let done = |node: &Node| node.ball.borrow().as_ref().is_some_and(|(bw, _)| *bw >= w);
    // Post-order without recursion: (node, children already pushed).
    let mut stack: Vec<(&Real, bool)> = vec![(root, false)];
    while let Some((node, expanded)) = stack.pop() {
        if crate::interrupt::requested() {
            return Err(EvalError::Interrupted);
        }
        if done(node) {
            continue;
        }
        if !expanded {
            stack.push((node, true));
            for child in node.op.children() {
                if !done(child) {
                    stack.push((child, false));
                }
            }
            continue;
        }
        let ball_of = |child: &Real| -> Ball {
            child
                .ball
                .borrow()
                .as_ref()
                .map_or_else(Ball::unknown, |(_, b)| b.clone())
        };
        let b = evaluate(node, w, &ball_of)?;
        *node.ball.borrow_mut() = Some((w, b));
    }
    let result = root.ball.borrow().as_ref().map(|(_, b)| b.clone());
    result.ok_or(EvalError::TooComplex(TooComplex::Precision))
}

/// An interval (m − R)·2^e ≤ x ≤ (m + R)·2^e from x's ball at working precision `w`, as
/// (m − R, m + R, e); `None` while the bound is unknown (a wider precision is needed).
pub(crate) fn enclose(x: &Real, w: u64) -> Result<Option<(BigInt, BigInt, i64)>, EvalError> {
    if w > limits().working_bits() {
        return Err(TooComplex::Precision.into());
    }
    crate::usage::real_limit(crate::settings::Limit::WorkDigits, w.div_ceil(2));
    let b = ball(x, w)?;
    let Some(r) = b.r else {
        return Ok(None);
    };
    let r = r.ceil_at(b.e);
    Ok(Some((&b.m - &r, &b.m + &r, b.e)))
}

/// m with |x − m·2^p| < 2^p.
#[cfg(test)]
pub(crate) fn approx(x: &Real, p: i64) -> Result<BigInt, EvalError> {
    if p < -limits().step_bits {
        return Err(TooComplex::Precision.into());
    }
    // Start with the precision of the last evaluation, or enough bits for 2^p near 1.
    let last = x.ball.borrow().as_ref().map_or(0, |(w, _)| *w);
    let mut w = last
        .max(u64::try_from((-p).max(0)).unwrap_or(0) + 32)
        .max(64);
    loop {
        let b = ball(x, w)?;
        if let Some(r) = b.r
            && r.exponent() <= p - 2
        {
            // |x − m·2^p| ≤ r + 2^(p-1) < 2^p
            check_size(&b.m, b.e - p)?;
            return Ok(shift(&b.m, b.e - p));
        }
        w *= 2;
        if w > limits().working_bits() {
            return Err(TooComplex::Precision.into());
        }
    }
}

/// The magnitude of a real at precision p, for tests and display: m·2^p as text.
#[cfg(test)]
pub(crate) fn digits(x: &Real, decimals: u32) -> Result<String, EvalError> {
    // floor-ish decimal digits: round(x·10^decimals)
    let bits_needed = -i64::from(decimals) * 4 - 16;
    let m = approx(x, bits_needed)?;
    let scaled = m * BigInt::from(10).pow(decimals as usize);
    let v = shift(&scaled, bits_needed);
    Ok(v.to_string())
}

/// Builds a rational leaf.
pub(crate) fn rational(r: BigRational) -> Real {
    Rc::new(Node {
        op: Op::Rational(r),
        size: 1,
        depth: 1,
        ball: RefCell::new(None),
    })
}

pub(crate) fn integer(n: i64) -> Real {
    rational(BigRational::from_integer(BigInt::from(n)))
}

pub(crate) fn pi() -> Real {
    Rc::new(Node {
        op: Op::Pi,
        size: 1,
        depth: 1,
        ball: RefCell::new(None),
    })
}

pub(crate) fn add(a: &Real, b: &Real) -> Result<Real, TooComplex> {
    make(Op::Add(Rc::clone(a), Rc::clone(b)))
}

pub(crate) fn sub(a: &Real, b: &Real) -> Result<Real, TooComplex> {
    add(a, &neg(b)?)
}

pub(crate) fn neg(a: &Real) -> Result<Real, TooComplex> {
    make(Op::Neg(Rc::clone(a)))
}

pub(crate) fn abs(a: &Real) -> Result<Real, TooComplex> {
    make(Op::Abs(Rc::clone(a)))
}

pub(crate) fn mul(a: &Real, b: &Real) -> Result<Real, TooComplex> {
    make(Op::Mul(Rc::clone(a), Rc::clone(b)))
}

/// 1/a, for `a` proven non-zero.
pub(crate) fn inv(a: &Real) -> Result<Real, TooComplex> {
    make(Op::Inv(Rc::clone(a)))
}

/// a·2^n.
pub(crate) fn scale(a: &Real, n: i64) -> Result<Real, TooComplex> {
    make(Op::Shift(Rc::clone(a), n))
}

/// √a, for `a` proven non-negative.
pub(crate) fn sqrt(a: &Real) -> Result<Real, TooComplex> {
    make(Op::Sqrt(Rc::clone(a)))
}

pub(crate) fn exp(a: &Real) -> Result<Real, TooComplex> {
    make(Op::Exp(Rc::clone(a)))
}

/// ln a, for `a` proven positive.
pub(crate) fn ln(a: &Real) -> Result<Real, TooComplex> {
    make(Op::Ln(Rc::clone(a)))
}

pub(crate) fn sin(a: &Real) -> Result<Real, TooComplex> {
    make(Op::Sin(Rc::clone(a)))
}

pub(crate) fn cos(a: &Real) -> Result<Real, TooComplex> {
    make(Op::Cos(Rc::clone(a)))
}

pub(crate) fn atan(a: &Real) -> Result<Real, TooComplex> {
    make(Op::Atan(Rc::clone(a)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::number::big::Bits;

    fn r(n: i64, d: i64) -> Real {
        rational(BigRational::new(BigInt::from(n), BigInt::from(d)))
    }

    fn op(o: Op) -> Real {
        make(o).unwrap()
    }

    #[test]
    fn basic_values() {
        let pi = op(Op::Pi);
        assert_eq!(digits(&pi, 30).unwrap(), "3141592653589793238462643383280");
        let e = op(Op::Exp(integer(1)));
        assert_eq!(digits(&e, 20).unwrap(), "271828182845904523536");
        let s2 = op(Op::Sqrt(integer(2)));
        assert_eq!(digits(&s2, 20).unwrap(), "141421356237309504880");
        let third = op(Op::Inv(integer(3)));
        assert_eq!(digits(&third, 10).unwrap(), "3333333333");
        let sum = op(Op::Add(Rc::clone(&pi), op(Op::Neg(integer(3)))));
        assert_eq!(digits(&sum, 10).unwrap(), "1415926536");
        let prod = op(Op::Mul(Rc::clone(&s2), Rc::clone(&s2)));
        assert_eq!(digits(&prod, 10).unwrap(), "20000000000");
        let ln3 = op(Op::Ln(integer(3)));
        assert_eq!(digits(&ln3, 15).unwrap(), "1098612288668110");
        let sin1 = op(Op::Sin(integer(1)));
        assert_eq!(digits(&sin1, 15).unwrap(), "841470984807897");
        let atan_half = op(Op::Atan(r(1, 2)));
        assert_eq!(digits(&atan_half, 15).unwrap(), "463647609000806");
        let tiny = op(Op::Inv(op(Op::Exp(integer(-50)))));
        assert_eq!(digits(&tiny, 0).unwrap(), "5184705528587072464087");
    }

    #[test]
    fn work_limits_spec_3_1() {
        // A chain at the depth limit is built and evaluated without overflowing the stack.
        let mut x = integer(0);
        let root2 = op(Op::Sqrt(integer(2)));
        for _ in 1..RealLimits::DEFAULT.depth / 2 {
            x = op(Op::Add(x, Rc::clone(&root2)));
        }
        let expected = (RealLimits::DEFAULT.depth / 2 - 1) as usize;
        assert!(
            digits(&x, 5)
                .unwrap()
                .starts_with(&(expected * 141_421 / 100_000).to_string()[..3])
        );
        // One step past the depth limit is too complex.
        let mut y = integer(0);
        let mut result = Ok(());
        for _ in 0..=RealLimits::DEFAULT.depth {
            match make(Op::Neg(y.clone())) {
                Ok(n) => y = n,
                Err(e) => {
                    result = Err(e);
                    break;
                }
            }
        }
        assert_eq!(result, Err(TooComplex::Depth));
        // A wide value: a balanced sum of 50,000 distinct leaves is 99,999 nodes but only 17
        // levels deep. One more node reaches the node limit exactly; the next passes it.
        let mut level: Vec<Real> = (0..50_000).map(integer).collect();
        while level.len() > 1 {
            level = level
                .chunks(2)
                .map(|pair| match pair {
                    [a, b] => op(Op::Add(Rc::clone(a), Rc::clone(b))),
                    _ => Rc::clone(&pair[0]),
                })
                .collect();
        }
        let wide = op(Op::Neg(Rc::clone(&level[0])));
        assert_eq!(wide.size, RealLimits::DEFAULT.nodes);
        assert!(wide.depth < 20);
        assert_eq!(make(Op::Neg(wide)).unwrap_err(), TooComplex::Nodes);
        // Shared parts count once: doubling 30 times is 31 nodes, not 2^30.
        let mut z = integer(1);
        for _ in 0..30 {
            z = op(Op::Add(Rc::clone(&z), Rc::clone(&z)));
        }
        assert_eq!(digits(&z, 0).unwrap(), (1_u64 << 30).to_string());
        // Very high precision is too complex.
        assert_eq!(
            approx(&root2, -RealLimits::DEFAULT.step_bits - 1),
            Err(EvalError::TooComplex(TooComplex::Precision))
        );
        // A huge exponential is cheap: its size goes into the exponent.
        let big = op(Op::Exp(integer(10_000_000)));
        let m = approx(&big, 14_426_950 - 40).unwrap();
        assert_eq!(m.bits(), 41, "exp(10^7) ≈ 1.39·2^14426950");
        // Past 2^50 the exponent itself is out of range.
        let huge = op(Op::Exp(integer(1 << 52)));
        assert_eq!(
            approx(&huge, 0),
            Err(EvalError::TooComplex(TooComplex::Precision))
        );
    }

    /// The value of a fixture case such as `exp -5/2`.
    fn case(name: &str) -> Real {
        let (f, arg) = name.split_once(' ').unwrap_or((name, "0"));
        let (n, d) = arg.split_once('/').unwrap_or((arg, "1"));
        let x = rational(BigRational::new(n.parse().unwrap(), d.parse().unwrap()));
        op(match f {
            "pi" => Op::Pi,
            "exp" => Op::Exp(x),
            "sqrt" => Op::Sqrt(x),
            "ln" => Op::Ln(x),
            "sin" => Op::Sin(x),
            "cos" => Op::Cos(x),
            "atan" => Op::Atan(x),
            "inv" => Op::Inv(x),
            other => panic!("unknown case {other}"),
        })
    }

    /// The result format at 1000 digits (spec §3.2.1, the maximum precision) agrees with the
    /// fixtures, rounded.
    #[test]
    fn result_format_at_1000_digits() {
        use super::super::{Ctx, Number, format};
        let style = format::Style {
            precision: 1000,
            fraction: false,
            power: false,
            polar: crate::Polar::Off,
        };
        for line in include_str!("../../tests/fixtures/digits.txt").lines() {
            let (name, value) = line.split_once('\t').unwrap();
            let (mantissa, _) = value.split_once('e').unwrap();
            let negative = mantissa.starts_with('-');
            let Some(expected) = round_digits(mantissa.trim_start_matches('-'), 1000) else {
                continue;
            };
            let expected = expected.to_string();
            let expected = expected.trim_end_matches('0');
            let shown = format::result(&Number::real(case(name)), style, &Ctx::default())
                .unwrap()
                .0;
            let body = shown.trim_start_matches("≈ ");
            assert_eq!(body.starts_with('-'), negative, "{name}: {shown}");
            let digits: String = body
                .split('e')
                .next()
                .unwrap()
                .chars()
                .filter(char::is_ascii_digit)
                .collect();
            assert_eq!(digits.trim_start_matches('0'), expected, "{name}");
        }
    }

    /// Rounds a digit string to `n` digits; `None` if the rest is too close to a half.
    fn round_digits(digits: &str, n: usize) -> Option<BigInt> {
        let (head, rest) = digits.split_at(n);
        let rest = &rest[..rest.len().min(40)];
        if rest.starts_with("4999999999") || rest.starts_with("5000000000") {
            return None;
        }
        let head: BigInt = head.parse().ok()?;
        Some(if rest.as_bytes()[0] >= b'5' {
            head + 1
        } else {
            head
        })
    }

    /// Every fixture case to 1000 significant digits (docs/design/testing.md §2).
    #[test]
    fn digits_match_reference_fixtures() {
        const N: i64 = 1000;
        let fixtures = include_str!("../../tests/fixtures/digits.txt");
        for line in fixtures.lines() {
            let (name, value) = line.split_once('\t').unwrap();
            let (digits, exponent) = value.rsplit_once('e').unwrap();
            let negative = digits.starts_with('-');
            let digits = digits.trim_start_matches('-');
            let exponent: i64 = exponent.parse().unwrap();
            let Some(mut expected) = round_digits(digits, usize::try_from(N).unwrap()) else {
                continue;
            };
            if negative {
                expected = -expected;
            }
            // round(x·10^(N − exponent))
            let k = N - exponent;
            let p = -(k.max(0) * 4) - 8 - 3400;
            let x = case(name);
            let m = approx(&x, p).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            let scaled = if k >= 0 {
                m * BigInt::from(10).pow(usize::try_from(k).unwrap())
            } else {
                m / BigInt::from(10).pow(usize::try_from(-k).unwrap())
            };
            let got = shift(&scaled, p);
            assert_eq!(got, expected, "{name}");
        }
    }
}

#[cfg(test)]
mod timing {
    use super::*;
    use crate::number::big::Bits;

    /// Applies `f` until one more step would pass `depth`.
    fn chain(depth: u32, f: impl Fn(Real) -> Real) -> Real {
        let mut x = integer(1);
        loop {
            let next = f(Rc::clone(&x));
            // The shapes fall back to a leaf when a step passes the limit.
            if next.depth > depth || next.depth <= x.depth {
                return x;
            }
            x = next;
        }
    }

    #[test]
    #[ignore = "timing helper"]
    fn nested_sin() {
        type Shape = Box<dyn Fn(Real) -> Real>;
        let root2 = make(Op::Sqrt(integer(2))).unwrap();
        let shapes: Vec<(&str, Shape)> = vec![
            (
                "sin",
                Box::new(|x| make(Op::Sin(x)).unwrap_or_else(|_| make(Op::Pi).unwrap())),
            ),
            (
                "cos",
                Box::new(|x| make(Op::Cos(x)).unwrap_or_else(|_| make(Op::Pi).unwrap())),
            ),
            (
                "atan",
                Box::new(|x| make(Op::Atan(x)).unwrap_or_else(|_| make(Op::Pi).unwrap())),
            ),
            (
                "x+√2",
                Box::new(move |x| {
                    make(Op::Add(x, Rc::clone(&root2))).unwrap_or_else(|_| make(Op::Pi).unwrap())
                }),
            ),
            (
                "√(x+1)",
                Box::new(|x| {
                    make(Op::Add(x, integer(1)))
                        .and_then(|y| make(Op::Sqrt(y)))
                        .unwrap_or_else(|_| make(Op::Pi).unwrap())
                }),
            ),
            (
                "ln(exp x)",
                Box::new(|x| {
                    make(Op::Exp(x))
                        .and_then(|y| make(Op::Ln(y)))
                        .unwrap_or_else(|_| make(Op::Pi).unwrap())
                }),
            ),
            (
                "1/(1+x)",
                Box::new(|x| {
                    make(Op::Add(x, integer(1)))
                        .and_then(|y| make(Op::Inv(y)))
                        .unwrap_or_else(|_| make(Op::Pi).unwrap())
                }),
            ),
        ];
        for (name, f) in &shapes {
            for depth in [400_u32, RealLimits::DEFAULT.depth] {
                let x = chain(depth, f);
                let start = std::time::Instant::now();
                let m = approx(&x, -40).unwrap();
                let coarse = start.elapsed();
                let fine = approx(&x, -3400).unwrap();
                eprintln!(
                    "{name:>10} {depth:>5}: {:.12}  40 bits {coarse:?}, then 1000 digits ({} bits) {:?}",
                    num_traits::ToPrimitive::to_f64(&m).unwrap() / 2f64.powi(40),
                    fine.bits(),
                    start.elapsed().saturating_sub(coarse)
                );
            }
        }
    }
}
