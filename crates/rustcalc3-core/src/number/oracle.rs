//! The `realistic` crate as an oracle for computed reals (implementation plan, stage 3).
//!
//! Random expressions are built in both engines and approximated at 2^-200. Each answer is
//! within 2^-200 of the true value, so the two may differ by at most 2 units. `realistic` has
//! no atan, which is checked by an identity instead.

use super::real::{self, Real};
use num_bigint::BigInt;
use num_rational::BigRational;
use proptest::prelude::*;
use realistic::{Computable, Rational};

#[derive(Clone, Debug)]
enum Expr {
    Literal(i64, u64),
    Add(Box<Expr>, Box<Expr>),
    Mul(Box<Expr>, Box<Expr>),
    Neg(Box<Expr>),
    Sin(Box<Expr>),
    Cos(Box<Expr>),
    /// exp(sin x): bounded, so nesting cannot overflow.
    ExpSin(Box<Expr>),
    /// √(x² + 1), ln(x² + 1), 1/(x² + 1): defined everywhere.
    SqrtSq(Box<Expr>),
    LnSq(Box<Expr>),
    InvSq(Box<Expr>),
}

fn expr() -> impl Strategy<Value = Expr> {
    let leaf = (-1_000_000_i64..1_000_000, 1_u64..10_000).prop_map(|(n, d)| Expr::Literal(n, d));
    leaf.prop_recursive(4, 24, 2, |inner| {
        prop_oneof![
            (inner.clone(), inner.clone()).prop_map(|(a, b)| Expr::Add(a.into(), b.into())),
            (inner.clone(), inner.clone()).prop_map(|(a, b)| Expr::Mul(a.into(), b.into())),
            inner.clone().prop_map(|a| Expr::Neg(a.into())),
            inner.clone().prop_map(|a| Expr::Sin(a.into())),
            inner.clone().prop_map(|a| Expr::Cos(a.into())),
            inner.clone().prop_map(|a| Expr::ExpSin(a.into())),
            inner.clone().prop_map(|a| Expr::SqrtSq(a.into())),
            inner.clone().prop_map(|a| Expr::LnSq(a.into())),
            inner.prop_map(|a| Expr::InvSq(a.into())),
        ]
    })
}

fn ours(e: &Expr) -> Real {
    let square_plus_one = |a: &Expr| {
        let x = ours(a);
        real::add(&real::mul(&x, &x).unwrap(), &real::integer(1)).unwrap()
    };
    match e {
        Expr::Literal(n, d) => real::rational(BigRational::new(BigInt::from(*n), BigInt::from(*d))),
        Expr::Add(a, b) => real::add(&ours(a), &ours(b)).unwrap(),
        Expr::Mul(a, b) => real::mul(&ours(a), &ours(b)).unwrap(),
        Expr::Neg(a) => real::neg(&ours(a)).unwrap(),
        Expr::Sin(a) => real::sin(&ours(a)).unwrap(),
        Expr::Cos(a) => real::cos(&ours(a)).unwrap(),
        Expr::ExpSin(a) => real::exp(&real::sin(&ours(a)).unwrap()).unwrap(),
        Expr::SqrtSq(a) => real::sqrt(&square_plus_one(a)).unwrap(),
        Expr::LnSq(a) => real::ln(&square_plus_one(a)).unwrap(),
        Expr::InvSq(a) => real::inv(&square_plus_one(a)).unwrap(),
    }
}

fn theirs(e: &Expr) -> Computable {
    let square_plus_one = |a: &Expr| theirs(a).square().add(Computable::one());
    match e {
        Expr::Literal(n, d) => Computable::rational(Rational::fraction(*n, *d).unwrap()),
        Expr::Add(a, b) => theirs(a).add(theirs(b)),
        Expr::Mul(a, b) => theirs(a).multiply(theirs(b)),
        Expr::Neg(a) => theirs(a).negate(),
        Expr::Sin(a) => theirs(a).sin(),
        Expr::Cos(a) => theirs(a).cos(),
        Expr::ExpSin(a) => theirs(a).sin().exp(),
        Expr::SqrtSq(a) => square_plus_one(a).sqrt(),
        Expr::LnSq(a) => square_plus_one(a).ln(),
        Expr::InvSq(a) => square_plus_one(a).inverse(),
    }
}

const P: i32 = -200;

proptest! {
    #![proptest_config(ProptestConfig { cases: 96, ..ProptestConfig::default() })]

    #[test]
    fn agrees_with_realistic(e in expr()) {
        let m = real::approx(&ours(&e), i64::from(P)).unwrap();
        let expected = theirs(&e).approx(P);
        // `realistic` uses its own copy of num-bigint; compare through text.
        let expected: BigInt = expected.to_string().parse().unwrap();
        let difference = (m - expected).magnitude().clone();
        prop_assert!(difference <= 2u32.into(), "{e:?}: differ by {difference}");
    }

    /// `realistic` has no atan: check tan(atan x) = x instead.
    #[test]
    fn atan_identity(n in -1_000_000_i64..1_000_000, d in 1_u64..10_000) {
        let x = real::rational(BigRational::new(BigInt::from(n), BigInt::from(d)));
        let a = real::atan(&x).unwrap();
        let tan = real::mul(&real::sin(&a).unwrap(), &real::inv(&real::cos(&a).unwrap()).unwrap()).unwrap();
        let back = real::approx(&tan, i64::from(P)).unwrap();
        let direct = real::approx(&x, i64::from(P)).unwrap();
        prop_assert!((back - direct).magnitude() <= &2u32.into());
    }
}
