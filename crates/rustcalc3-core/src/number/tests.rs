//! The tables of spec §3.1.1, §3.1.2 and §3.2.1, and the numeric examples of chapter 4.

use super::format::Style;
use super::*;
use std::cmp::Ordering;

fn ctx() -> Ctx {
    Ctx::default()
}

fn n(v: i64) -> Number {
    Number::integer(v)
}

fn r(num: i64, den: i64) -> Number {
    Number::rational(BigRational::new(num.into(), den.into()))
}

/// 1.5e-7 and the like.
fn dec(digits: i64, exponent: i32) -> Number {
    Number::rational(rational::decimal(digits, exponent))
}

fn show(x: &Number) -> String {
    format::result(x, Style::default(), &ctx()).unwrap().0
}

fn show_with(x: &Number, precision: u32, fraction: bool) -> String {
    format::result(
        x,
        Style {
            precision,
            fraction,
            power: false,
            polar: crate::Polar::Off,
        },
        &ctx(),
    )
    .unwrap()
    .0
}

fn pi() -> Number {
    Number::pi()
}

fn sqrt(x: &Number) -> Number {
    x.sqrt(&ctx()).unwrap()
}

/// √2 + √3 − √(5 + 2√6): a computed real equal to 0 that the exact rules cannot show.
fn hidden_zero() -> Number {
    let c = ctx();
    let left = sqrt(&n(2)).add(&sqrt(&n(3)), &c).unwrap();
    let right = sqrt(&n(5).add(&n(2).mul(&sqrt(&n(6)), &c).unwrap(), &c).unwrap());
    left.sub(&right, &c).unwrap()
}

fn is_real(x: &Number) -> bool {
    matches!(x.value, Value::Real(_))
}

#[test]
fn result_format_spec_3_2_1() {
    let c = ctx();
    assert_eq!(show(&n(14)), "14");
    assert_eq!(show(&r(1, 10).add(&r(2, 10), &c).unwrap()), "0.3");
    assert_eq!(show(&r(2, 3)), "≈ 0.6666666667");
    assert_eq!(show(&dec(1, -5)), "0.00001");
    assert_eq!(show(&dec(15, -8)), "1.5e-7");
    assert_eq!(show(&n(2).pow(&n(60), &c).unwrap()), "≈ 1.152921505e18");
    assert_eq!(show(&n(1_234_567_890)), "1234567890");
    assert_eq!(show(&n(123_456_789_012)), "≈ 123456789000");
    assert_eq!(show(&n(171).factorial(&c).unwrap()), "≈ 1.24101807e309");
    assert_eq!(show(&sqrt(&n(8))), "2√2 ≈ 2.828427125");
    assert_eq!(show(&pi().div(&n(2), &c).unwrap()), "π/2 ≈ 1.570796327");
    assert_eq!(show(&n(1).sin(&c).unwrap()), "≈ 0.8414709848");
    // More shapes.
    assert_eq!(show(&n(-2)), "-2");
    assert_eq!(show(&r(1, 4)), "0.25");
    assert_eq!(show(&n(0)), "0");
    assert_eq!(show(&dec(1, 15)), "1e15");
    assert_eq!(show(&dec(1, -6)), "0.000001");
    assert_eq!(show(&dec(-25, -9)), "-2.5e-8");
    assert_eq!(show(&r(-1, 3)), "≈ -0.3333333333");
    // Rounding carries into the next power of 10.
    assert_eq!(show(&r(99_999_999_999, 10)), "≈ 10000000000");
    // Ties to even.
    assert_eq!(show_with(&r(5, 2), 1, false), "≈ 2");
    assert_eq!(show_with(&r(7, 2), 1, false), "≈ 4");
    // Fraction display.
    assert_eq!(show_with(&r(1, 3), 10, true), "1/3");
    assert_eq!(show_with(&r(-7, 2), 10, true), "-7/2");
    assert_eq!(
        show_with(&n(171).factorial(&c).unwrap(), 10, true).len(),
        310
    );
    assert_eq!(
        show_with(
            &Number::form(rational::decimal(625, -2), Constant::Pi),
            10,
            true
        ),
        "25π/4 ≈ 19.63495408"
    );
}

#[test]
fn form_display_spec_3_2_1() {
    let c = ctx();
    let form =
        |num: i64, den: i64, k: Constant| Number::form(BigRational::new(num.into(), den.into()), k);
    let e = |num: i64, den: i64| Constant::Exp(BigRational::new(num.into(), den.into()));
    let text = |x: &Number| show(x).split(" ≈").next().unwrap().to_owned();
    assert_eq!(text(&pi()), "π");
    assert_eq!(text(&pi().neg()), "-π");
    assert_eq!(text(&Number::tau()), "2π");
    assert_eq!(text(&form(25, 4, Constant::Pi)), "25π/4");
    assert_eq!(text(&form(1, 2, Constant::Pi)), "π/2");
    assert_eq!(text(&form(-3, 2, Constant::Sqrt(2.into()))), "-3√2/2");
    assert_eq!(text(&form(-3, 1, Constant::Sqrt(2.into()))), "-3√2");
    assert_eq!(text(&form(3, 1, e(2, 1))), "3 e^2");
    assert_eq!(text(&Number::integer(4).ln(&c).unwrap()), "2 ln(2)");
    assert_eq!(text(&form(1, 3, Constant::Pi)), "π/3");
    assert_eq!(text(&form(2, 3, Constant::Pi)), "2π/3");
    assert_eq!(text(&form(1, 2, Constant::Sqrt(2.into()))), "√2/2");
    assert_eq!(text(&form(-1, 2, Constant::Sqrt(3.into()))), "-√3/2");
    assert_eq!(text(&Number::e()), "e");
    assert_eq!(text(&form(1, 1, e(1, 2))), "e^(1/2)");
    assert_eq!(text(&form(1, 1, e(-1, 3))), "e^(-1/3)");
    assert_eq!(text(&form(1, 1, e(-1, 1))), "e^-1");
    assert_eq!(text(&form(1, 1, e(1, 3))), "e^(1/3)");
    assert_eq!(text(&form(2, 3, e(1, 3))), "2 e^(1/3)/3");
}

#[test]
fn exactness_rules_spec_3_1_1() {
    let c = ctx();
    let text = |x: &Number| show(x);
    // + − × ÷ % on rationals, integer powers, !
    assert_eq!(text(&r(1, 3).add(&r(1, 6), &c).unwrap()), "0.5");
    assert_eq!(text(&n(5).rem(&n(-3), &c).unwrap()), "2");
    assert_eq!(text(&n(-5).rem(&n(3), &c).unwrap()), "-2");
    assert_eq!(text(&n(0).pow(&n(0), &c).unwrap()), "1");
    assert_eq!(text(&n(5).factorial(&c).unwrap()), "120");
    // form × ÷ rational; ÷ of same constants; × of square roots
    assert_eq!(text(&n(2).mul(&pi(), &c).unwrap()), "2π ≈ 6.283185307");
    assert_eq!(text(&Number::tau().div(&pi(), &c).unwrap()), "2");
    assert_eq!(text(&sqrt(&n(2)).mul(&sqrt(&n(2)), &c).unwrap()), "2");
    assert_eq!(
        text(&sqrt(&n(2)).mul(&sqrt(&n(3)), &c).unwrap()),
        "√6 ≈ 2.449489743"
    );
    // sqrt of rationals
    assert_eq!(text(&sqrt(&n(8))), "2√2 ≈ 2.828427125");
    assert_eq!(text(&sqrt(&r(9, 2))), "3√2/2 ≈ 2.121320344");
    assert_eq!(text(&sqrt(&r(9, 4))), "1.5");
    // powers of forms
    let root2 = sqrt(&n(2));
    assert_eq!(text(&root2.pow(&n(2), &c).unwrap()), "2");
    assert_eq!(text(&root2.pow(&n(3), &c).unwrap()), "2√2 ≈ 2.828427125");
    assert_eq!(text(&root2.pow(&n(-1), &c).unwrap()), "√2/2 ≈ 0.7071067812");
    let e2 = n(2).exp(&c).unwrap();
    assert_eq!(text(&e2.pow(&n(3), &c).unwrap()), "e^6 ≈ 403.4287935");
    assert_eq!(
        text(&Number::tau().pow(&n(1), &c).unwrap()),
        "2π ≈ 6.283185307"
    );
    assert!(is_real(&pi().pow(&n(2), &c).unwrap()));
    // rational ^ rational
    assert_eq!(text(&n(8).pow(&r(2, 3), &c).unwrap()), "4");
    assert_eq!(text(&n(2).pow(&r(1, 2), &c).unwrap()), "√2 ≈ 1.414213562");
    assert_eq!(text(&n(2).pow(&r(3, 2), &c).unwrap()), "2√2 ≈ 2.828427125");
    let cube_root = n(2).pow(&r(1, 3), &c).unwrap();
    assert!(is_real(&cube_root));
    assert_eq!(text(&cube_root), "≈ 1.25992105");
    // exp and ln
    assert_eq!(text(&n(0).exp(&c).unwrap()), "1");
    assert_eq!(text(&n(1).ln(&c).unwrap()), "0");
    assert_eq!(text(&e2), "e^2 ≈ 7.389056099");
    assert_eq!(text(&n(4).ln(&c).unwrap()), "2 ln(2) ≈ 1.386294361");
    assert_eq!(text(&r(1, 2).ln(&c).unwrap()), "-ln(2) ≈ -0.6931471806");
    assert_eq!(text(&n(3).ln(&c).unwrap().exp(&c).unwrap()), "3");
    assert_eq!(text(&n(4).ln(&c).unwrap().exp(&c).unwrap()), "4");
    assert_eq!(text(&e2.ln(&c).unwrap()), "2");
    assert!(is_real(&r(2, 3).ln(&c).unwrap()));
    // trigonometric table
    let at =
        |num: i64, den: i64| Number::form(BigRational::new(num.into(), den.into()), Constant::Pi);
    assert_eq!(text(&at(1, 6).sin(&c).unwrap()), "0.5");
    assert_eq!(text(&at(1, 4).cos(&c).unwrap()), "√2/2 ≈ 0.7071067812");
    assert_eq!(text(&at(1, 3).tan(&c).unwrap()), "√3 ≈ 1.732050808");
    assert_eq!(text(&at(1, 4).tan(&c).unwrap()), "1");
    assert_eq!(text(&pi().cos(&c).unwrap()), "-1");
    assert_eq!(text(&r(1, 2).asin(&c).unwrap()), "π/6 ≈ 0.5235987756");
    assert_eq!(text(&r(1, 2).acos(&c).unwrap()), "π/3 ≈ 1.047197551");
    assert_eq!(text(&n(1).acos(&c).unwrap()), "0");
    assert_eq!(text(&n(1).atan(&c).unwrap()), "π/4 ≈ 0.7853981634");
    assert_eq!(text(&sqrt(&n(3)).atan(&c).unwrap()), "π/3 ≈ 1.047197551");
    let half_root2 = sqrt(&n(2)).div(&n(2), &c).unwrap();
    assert_eq!(text(&half_root2.asin(&c).unwrap()), "π/4 ≈ 0.7853981634");
    assert!(is_real(&at(1, 5).sin(&c).unwrap()));
    // rounding and extremes on exact kinds
    assert_eq!(text(&pi().floor(&c).unwrap()), "3");
    assert_eq!(text(&pi().ceil(&c).unwrap()), "4");
    assert_eq!(text(&pi().neg().trunc(&c).unwrap()), "-3");
    assert_eq!(text(&r(5, 2).round(&c).unwrap()), "3");
    assert_eq!(text(&r(-5, 2).round(&c).unwrap()), "-3");
    assert_eq!(text(&pi().sign(&c).unwrap()), "1");
    assert_eq!(text(&pi().neg().abs(&c).unwrap()), "π ≈ 3.141592654");
    let m = Number::extreme(&[n(3), n(9), n(-1)], Ordering::Greater, &c).unwrap();
    assert_eq!(text(&m), "9");
    let m = Number::extreme(&[pi(), n(3)], Ordering::Less, &c).unwrap();
    assert_eq!(text(&m), "3");
    // anything else is a computed real
    assert!(is_real(&pi().sub(&n(3), &c).unwrap()));
    assert!(is_real(&sqrt(&n(2)).add(&sqrt(&n(3)), &c).unwrap()));
    assert!(is_real(&Number::phi().unwrap()));
    assert_eq!(text(&pi().sub(&n(3), &c).unwrap()), "≈ 0.1415926536");
    // same constants add
    assert_eq!(text(&pi().add(&pi(), &c).unwrap()), "2π ≈ 6.283185307");
    assert_eq!(text(&pi().sub(&pi(), &c).unwrap()), "0");
}

#[test]
fn builtin_examples_chapter_4() {
    let c = ctx();
    let text = |x: &Number| show(x);
    assert_eq!(text(&n(-8).cbrt(&c).unwrap()), "-2");
    assert_eq!(text(&n(1000).log10(&c).unwrap()), "3");
    assert_eq!(text(&n(8).log2(&c).unwrap()), "3");
    assert_eq!(text(&n(2).log10(&c).unwrap()), "≈ 0.3010299957");
    assert_eq!(text(&n(3).hypot(&n(4), &c).unwrap()), "5");
    assert_eq!(
        text(&Number::atan2(&n(1), &n(-1), &c).unwrap()),
        "3π/4 ≈ 2.35619449"
    );
    assert_eq!(
        text(&Number::atan2(&n(0), &n(-1), &c).unwrap()),
        "π ≈ 3.141592654"
    );
    assert_eq!(text(&n(0).sinh(&c).unwrap()), "0");
    assert_eq!(text(&n(0).cosh(&c).unwrap()), "1");
    assert_eq!(text(&n(1).tanh(&c).unwrap()), "≈ 0.761594156");
    // phi^2 - phi
    let phi = Number::phi().unwrap();
    let v = phi.pow(&n(2), &c).unwrap().sub(&phi, &c).unwrap();
    assert_eq!(text(&v), "≈ 1");
    // sin(π/6) + cos(π)
    let v = Number::form(BigRational::new(1.into(), 6.into()), Constant::Pi)
        .sin(&c)
        .unwrap()
        .add(&pi().cos(&c).unwrap(), &c)
        .unwrap();
    assert_eq!(text(&v), "-0.5");
    // exp of a large rational is cheap to show
    let big = n(10_000_000).exp(&c).unwrap();
    assert!(
        text(&big).starts_with("e^10000000 ≈ 6.59"),
        "{}",
        text(&big)
    );
    assert!(text(&big).ends_with("e4342944"), "{}", text(&big));
}

#[test]
fn decisions_spec_3_1_3() {
    let c = ctx();
    let eq = [Ordering::Equal];
    // Exact comparisons.
    let sum = r(1, 10).add(&r(2, 10), &c).unwrap();
    let v = Number::compare(&sum, &r(3, 10), &eq, &c).unwrap();
    assert_eq!((show(&v), v.is_marked()), ("1".to_owned(), false));
    let v = Number::compare(&sqrt(&n(2)).pow(&n(2), &c).unwrap(), &n(2), &eq, &c).unwrap();
    assert_eq!((show(&v), v.is_marked()), ("1".to_owned(), false));
    let v = Number::compare(&pi(), &r(355, 113), &[Ordering::Less], &c).unwrap();
    assert_eq!((show(&v), v.is_marked()), ("1".to_owned(), false));
    // √2 + √3 == √(5 + 2√6): approximately decided.
    let zero = hidden_zero();
    let v = Number::compare(&zero, &n(0), &eq, &c).unwrap();
    assert_eq!((show(&v), v.is_marked()), ("≈ 1".to_owned(), true));
    let v = Number::compare(&zero, &n(0), &[Ordering::Less], &c).unwrap();
    assert_eq!(show(&v), "≈ 0");
    // The mark spreads.
    let spread = v.add(&n(1), &c).unwrap();
    assert!(spread.is_marked());
    assert_eq!(show(&spread), "≈ 1");
    // Strict: undecidable.
    let strict = Ctx { strict: true, ..c };
    assert_eq!(
        Number::compare(&zero, &n(0), &eq, &strict).unwrap_err(),
        Error::Undecidable(100)
    );
    // Dividing by a value that agrees with 0 is a domain error, with a note.
    let e = n(1).div(&zero, &c).unwrap_err();
    assert_eq!(e.message(), "division by zero");
    assert_eq!(
        e,
        Error::Domain {
            message: "division by zero".to_owned(),
            note: Some("the divisor agrees with 0 to 100 digits".to_owned())
        }
    );
    // floor of a value just at an integer: 5 + hidden zero
    let five = n(5).add(&zero, &c).unwrap();
    let f = five.floor(&c).unwrap();
    assert_eq!((show(&f), f.is_marked()), ("≈ 5".to_owned(), true));
    // A value very close to, but not at, an integer is decided exactly.
    let close = n(5)
        .sub(&pi().sub(&r(355, 113), &c).unwrap().abs(&c).unwrap(), &c)
        .unwrap();
    let f = close.floor(&c).unwrap();
    assert_eq!((show(&f), f.is_marked()), ("4".to_owned(), false));
    // A difference of 10^-1000 agrees to 100 digits, but not to 1100.
    let tiny = zero.add(&dec(1, -1000), &c).unwrap();
    let v = Number::compare(&tiny, &n(0), &eq, &c).unwrap();
    assert_eq!((show(&v), v.is_marked()), ("≈ 1".to_owned(), true));
    let many = Ctx {
        compare_digits: 1100,
        ..c
    };
    let v = Number::compare(&tiny, &n(0), &[Ordering::Greater], &many).unwrap();
    assert_eq!((show(&v), v.is_marked()), ("1".to_owned(), false));
    // A rounding tie that cannot be decided goes to even and is marked.
    let tie = r(5, 2).add(&zero, &c).unwrap();
    let (text, marked) = format::result(
        &tie,
        Style {
            precision: 1,
            fraction: false,
            power: false,
            polar: crate::Polar::Off,
        },
        &c,
    )
    .unwrap();
    assert_eq!((text.as_str(), marked), ("≈ 2", true));
}

#[test]
fn errors_spec_chapter_4() {
    let c = ctx();
    let message = |e: Error| e.message();
    assert_eq!(
        message(n(1).div(&n(0), &c).unwrap_err()),
        "division by zero"
    );
    assert_eq!(
        message(n(0).ln(&c).unwrap_err()),
        "ln needs a positive argument, got 0"
    );
    assert_eq!(
        message(n(-4).sqrt(&c).unwrap_err()),
        "sqrt needs a non-negative argument, got -4"
    );
    assert_eq!(
        message(r(5, 2).factorial(&c).unwrap_err()),
        "factorial needs a non-negative integer, got 2.5"
    );
    assert_eq!(
        message(n(2).pow(&n(2).pow(&n(30), &c).unwrap(), &c).unwrap_err()),
        "the result would have about 323228497 digits, more than limits.exact_digits allows \
         (19728)"
    );
    assert_eq!(
        message(n(0).pow(&n(-1), &c).unwrap_err()),
        "division by zero"
    );
    assert!(n(-8).pow(&r(1, 3), &c).is_err());
    assert_eq!(
        message(n(2).asin(&c).unwrap_err()),
        "asin needs an argument in [-1, 1], got 2"
    );
    let half_pi = Number::form(BigRational::new(1.into(), 2.into()), Constant::Pi);
    assert_eq!(
        message(half_pi.tan(&c).unwrap_err()),
        "tan is undefined at odd multiples of π/2"
    );
    assert_eq!(
        message(Number::atan2(&n(0), &n(0), &c).unwrap_err()),
        "atan2 needs a point other than (0, 0)"
    );
    assert_eq!(
        message(
            n(1).div(&hidden_zero(), &Ctx { strict: true, ..c })
                .unwrap_err()
        ),
        "cannot decide whether the two sides are equal (they agree to 100 digits)"
    );
}

/// Checked against mpmath (60 digits).
fn exp_digits(x: &Number) -> String {
    show_with(&x.exp(&ctx()).unwrap(), 30, false)
}

#[test]
fn huge_exponential() {
    assert_eq!(
        exp_digits(&n(10_000_000)),
        "e^10000000 ≈ 6.59223253461843948956088613107e4342944"
    );
}

#[test]
fn tiny_exponential() {
    assert_eq!(
        exp_digits(&n(-10_000_000)),
        "e^-10000000 ≈ 1.51693678089873435758946378226e-4342945"
    );
}

#[test]
fn huge_fractional_exponential() {
    let x = Number::rational(BigRational::new(3_000_001.into(), 3.into()));
    assert_eq!(
        exp_digits(&x),
        "e^(3000001/3) ≈ 4.23319309573942672759859434382e434294"
    );
}

#[test]
fn enormous_exponential() {
    assert_eq!(
        exp_digits(&Number::integer(1_000_000_000_000_i64)),
        "e^1000000000000 ≈ 1.78577875159255934888089506038e434294481903"
    );
}
