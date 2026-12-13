//! Output in other bases (spec §3.2.3, §4.2.6), beyond the spec transcripts.

use crate::text::{format_diagnostic, format_outcome};
use crate::{Config, Session};
use proptest::prelude::*;

fn session() -> Session {
    Session::new(Config {
        seed: Some(0),
        ..Config::default()
    })
}

fn run(s: &mut Session, statements: &[&str]) -> String {
    let (last, setup) = statements.split_last().unwrap();
    for statement in setup {
        s.execute(statement)
            .unwrap_or_else(|d| panic!("{statement}: {}", format_diagnostic(&d, statement)));
    }
    match s.execute(last) {
        Ok(outcome) => format_outcome(&outcome),
        Err(d) => format_diagnostic(&d, last),
    }
}

fn value(statements: &[&str]) -> String {
    let out = run(&mut session(), statements);
    out.split_once(" => ")
        .unwrap_or_else(|| panic!("no value: {out}"))
        .1
        .to_owned()
}

#[test]
fn table_spec_3_2_3() {
    assert_eq!(value(&["255.5 to hex"]), "16'ff.8");
    assert_eq!(value(&["255.5 to oct"]), "8'377.4");
    assert_eq!(value(&["255 to radix 16"]), "0xff");
    assert_eq!(value(&["255 to radix 8"]), "0o377");
    assert_eq!(value(&["5 to radix 2"]), "0b101");
    assert_eq!(value(&["-255.5 to hex"]), "-16'ff.8");
    assert_eq!(value(&["0 to hex"]), "0x0");
    assert_eq!(value(&["0.1 to bin"]), "≈ 2'0.0001100110011");
    assert_eq!(value(&["π to hex"]), "≈ 16'3.243f6a888");
    assert_eq!(value(&["2^-40 to hex"]), "16'0.0000000001");
    assert_eq!(value(&["2^200 to hex"]), format!("0x1{}", "0".repeat(50)));
    assert_eq!(value(&["1295 to radix 36"]), "36'zz");
}

#[test]
fn rounding() {
    assert_eq!(value(&[":set precision 4", "1/3 to hex"]), "≈ 16'0.5555");
    assert_eq!(value(&[":set precision 4", "2/3 to hex"]), "≈ 16'0.aaab");
    // Rounding carries into a new digit.
    assert_eq!(
        value(&[":set precision 4", "16'ffff.f8 to hex"]),
        "≈ 0x10000"
    );
    // Ties go to even.
    assert_eq!(value(&[":set precision 1", "16'0.18 to hex"]), "≈ 16'0.2");
    assert_eq!(value(&[":set precision 1", "16'0.28 to hex"]), "≈ 16'0.2");
    // More than P digits before the point: zeros, never scientific notation.
    assert_eq!(value(&[":set precision 2", "16'fff.8 to hex"]), "≈ 0x1000");
    let big = value(&["exp(1000) to hex"]);
    assert!(
        big.starts_with("≈ 0x679c8de6bb0") && big.chars().count() == 4 + 361,
        "{big}"
    );
    // 1.011010100|0001… in binary: trailing zeros are removed.
    assert_eq!(value(&["sqrt(2) to bin"]), "≈ 2'1.0110101");
}

#[test]
fn base_follows_values() {
    assert_eq!(value(&["0b1010 + 0xf"]), "0b11001");
    assert_eq!(value(&["2 × 0x10"]), "0x20");
    assert_eq!(value(&["-0x10"]), "-0x10");
    assert_eq!(value(&["0x3!"]), "0x6");
    assert_eq!(value(&["0x10^2"]), "0x100");
    assert_eq!(value(&["abs(-0x10)"]), "0x10");
    assert_eq!(value(&["max(1, 0x10, 0b1)"]), "0x10");
    assert_eq!(value(&["round(0x10 / 3)"]), "0x5");
    assert_eq!(value(&["if(1, 0x10, 2)"]), "0x10");
    assert_eq!(value(&["band(0xff, 0b1111)"]), "0xf");
    // Dropped by comparisons, logical functions, `sign` and plain-number functions.
    assert_eq!(value(&["0x10 > 1"]), "1");
    assert_eq!(value(&["not 0x0"]), "1");
    assert_eq!(value(&["sign(0x10)"]), "1");
    assert_eq!(value(&["sqrt(0x10)"]), "4");
    assert_eq!(value(&["fact(0x3)"]), "6");
    // Not combined with units.
    assert_eq!(value(&["0x10 KiB"]), "16 KiB");
    assert_eq!(value(&["0x10 × 1 m"]), "16 m");
    assert_eq!(value(&["$m = 255 to hex", "$m"]), "0xff");
}

#[test]
fn base_setting() {
    let mut s = session();
    run(
        &mut s,
        &[":set base bin", "$x = 5", "$y = 0x10", "$z = 3 m"],
    );
    assert_eq!(
        run(&mut s, &["$"]),
        "[ $ans => 3 m ]\n[ $x => 0b101 ]\n[ $y => 0x10 ]\n[ $z => 3 m ]"
    );
    // Input does not change: 10 is ten.
    assert_eq!(run(&mut s, &["10"]), "[ 10 ] => 0b1010");
    assert_eq!(run(&mut s, &["0.5"]), "[ 0.5 ] => 2'0.1");
    assert_eq!(run(&mut s, &["5 to dec"]), "[ 5 to dec ] => 5");
    assert_eq!(run(&mut s, &[":set base dec", "$x"]), "[ $x ] => 5");
}

/// A value whose base digits terminate: n/d with d a power of a factor of the radix.
fn based_value() -> impl Strategy<Value = (String, u32)> {
    (
        -1_000_000_000i64..=1_000_000_000,
        (2u32..=35).prop_map(|r| if r == 10 { 36 } else { r }),
        0u32..=4,
        any::<bool>(),
    )
        .prop_map(|(n, radix, k, pi)| {
            let mut e = format!("({n} / {radix}^{k})");
            if pi {
                e.push_str(" × π");
            }
            (e, radix)
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    /// Spec §3.2.3: every base output reads back as the same value. A rounded output reads
    /// back as its rounded value, which must be within one unit in the last place.
    #[test]
    fn base_output_reads_back(
        (expr, radix) in based_value(),
        precision in 1u32..=20,
    ) {
        let mut s = session();
        s.execute(&format!(":set precision {precision}")).unwrap();
        let statement = format!("$x = {expr} to radix {radix}");
        let shown = match s.execute(&statement) {
            Ok(crate::Outcome::Value { value, .. }) => value,
            other => panic!("{statement}: {other:?}"),
        };
        let (rounded, digits) = match shown.strip_prefix("≈ ") {
            Some(d) => (true, d.to_owned()),
            None => (false, shown.clone()),
        };
        let again = format!("$y = {digits}");
        let read = s.execute(&again);
        prop_assert!(read.is_ok(), "{statement} shows {shown:?}, which does not read back: {}",
            read.err().map_or_else(String::new, |d| format_diagnostic(&d, &again)));
        if rounded {
            // |x − y| ≤ |y|·radix^(1−P): within the last digit.
            let check = format!("abs($x - $y) <= abs($y) × {radix}^(1 - {precision}) + 0");
            prop_assert_eq!(value_of(&mut s, &check), "1", "{} shows {:?}", statement, shown);
        } else {
            prop_assert_eq!(value_of(&mut s, "$x == $y"), "1", "{} shows {:?}", statement, shown);
        }
    }
}

fn value_of(s: &mut Session, statement: &str) -> String {
    let out = run(s, &[statement]);
    out.split_once(" => ")
        .map_or(out.clone(), |(_, v)| v.to_owned())
}
