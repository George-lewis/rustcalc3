//! Quantity arithmetic and display (spec chapter 7), beyond the spec transcripts.

use crate::text::{format_diagnostic, format_outcome};
use crate::{Config, Kind, Session};
use proptest::prelude::*;
use std::fmt::Write as _;

fn session() -> Session {
    Session::new(Config {
        seed: Some(0),
        ..Config::default()
    })
}

/// Runs each statement; all but the last must succeed. Returns the last one's output.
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

/// The value of the last statement, without the echo.
fn value(statements: &[&str]) -> String {
    let out = run(&mut session(), statements);
    out.split_once(" => ")
        .unwrap_or_else(|| panic!("no value: {out}"))
        .1
        .to_owned()
}

/// The error of the last statement: its kind and message.
fn error(statements: &[&str]) -> (Kind, String) {
    let mut s = session();
    let (last, setup) = statements.split_last().unwrap();
    for statement in setup {
        s.execute(statement).unwrap();
    }
    let d = s.execute(last).unwrap_err();
    (d.kind, d.message)
}

#[test]
fn quantity_literals_spec_7_3_2() {
    assert_eq!(value(&["5 km/h × 3 h"]), "15 km");
    assert_eq!(value(&["5 m / 2 s"]), "2.5 m/s");
    assert_eq!(value(&["$d = 100 km", "$d / 2 h"]), "50 km/h");
    assert_eq!(value(&["9.81 m/s² × 70 kg"]), "686.7 m·kg/s²");
    assert_eq!(value(&["1/2 m"]), "0.5 m⁻¹");
    assert_eq!(value(&["5 m/s/s"]), "5 m/s²");
    assert_eq!(value(&["9.81 m/s^2"]), "9.81 m/s²");
    assert_eq!(value(&["3²"]), "9");
    assert_eq!(value(&["2 m × m²"]), "2 m³");
}

#[test]
fn powers_spec_7_5_1() {
    assert_eq!(value(&["(4 m²)^(1/2)"]), "2 m");
    assert_eq!(value(&["(2 m)^3"]), "8 m³");
    assert_eq!(value(&["(2 m)^-1"]), "0.5 m⁻¹");
    assert_eq!(
        error(&["(2 m)^(1/2)"]),
        (
            Kind::InvalidPower,
            "^ needs powers divisible by 2, got m¹".into()
        )
    );
    assert_eq!(
        error(&["2^(1 m)"]),
        (
            Kind::NeedsDimensionless,
            "^ needs a dimensionless exponent, got length".into()
        )
    );
    assert_eq!(error(&["(2 m)^pi"]).0, Kind::InvalidPower);
    assert_eq!(
        error(&["5 m + 1"]),
        (
            Kind::DimensionMismatch,
            "cannot add length and a number without units".into()
        )
    );
    assert_eq!(error(&["1 m - 1 s"]).1, "cannot subtract time from length");
    // A plain number mixed with units: the hint suggests a unit for it.
    let mut s = crate::Session::new(crate::Config::default());
    let d = s.execute("(5 °C to K) + 0").unwrap_err();
    assert_eq!(
        d.message,
        "cannot add temperature and a number without units"
    );
    assert_eq!(d.hints, ["give the number a unit, such as 0 K"]);
    let d = s.execute("1 m + 1 s").unwrap_err();
    assert_eq!(d.hints, Vec::<String>::new());
    assert_eq!(error(&["1 m/s + 1 m"]).1, "cannot add m/s and length");
}

#[test]
fn written_display_spec_7_5_2() {
    assert_eq!(value(&["2 A × 3 V"]), "6 A·V");
    assert_eq!(value(&["1500 m"]), "1500 m");
    assert_eq!(value(&["5 km / 1 m"]), "5000");
    assert_eq!(value(&["2 h + 30 min"]), "2.5 h");
    assert_eq!(value(&["30 min + 2 h"]), "150 min");
    assert_eq!(value(&["3 N/m × 0.5 m"]), "1.5 N");
    assert_eq!(value(&["2 km × 3 m"]), "0.006 km²");
    assert_eq!(value(&["sin(30°)"]), "0.5");
}

#[test]
fn best_display_spec_7_5_2() {
    assert_eq!(value(&["10 A × 230 V to best"]), "2.3 kW");
    assert_eq!(value(&["2 h + 30 min to best"]), "9 kiloseconds");
    assert_eq!(value(&[":set precision 4", "999.9996 m to best"]), "≈ 1 km");
    assert_eq!(value(&["50 s⁻¹ to best"]), "50 Hz");
    assert_eq!(value(&["70 kg to best"]), "70 kg");
    assert_eq!(value(&["1000 kg to best"]), "1 megagram");
    assert_eq!(value(&["5000 kg to best"]), "5 megagrams");
    assert_eq!(value(&["0.001 g to best"]), "1 mg");
    assert_eq!(value(&["16 bit to best"]), "2 B");
    assert_eq!(value(&["0.5 B to best"]), "0.5 B");
    // Information uses binary prefixes, chosen after rounding.
    assert_eq!(value(&["1500 B to best"]), "1.46484375 KiB");
    assert_eq!(value(&["1023 B to best"]), "1023 B");
    assert_eq!(value(&["1024 B to best"]), "1 KiB");
    assert_eq!(value(&["1 GB to best"]), "≈ 953.6743164 MiB");
    assert_eq!(value(&["8 Gibit to best"]), "1 GiB");
    assert_eq!(
        value(&[":set precision 4", "1023.9999 B to best"]),
        "≈ 1 KiB"
    );
    assert_eq!(value(&["2^70 × 1 B to best"]), "1024 exbibytes");
    assert_eq!(value(&["3 m/s to best"]), "3 m/s");
    // No prefix gives [1, 1000): the nearest one is used.
    assert_eq!(value(&["1e40 m to best"]), "10000000000 quettameters");
    assert_eq!(value(&["1e-40 m to best"]), "1e-10 quectometers");
    assert_eq!(value(&["0 m to best"]), "0 m");
    // Angles are dimensionless: shown in radians, as plain numbers.
    assert_eq!(value(&["90° to best"]), "π/2 ≈ 1.570796327");
}

#[test]
fn base_display_spec_7_5_2() {
    assert_eq!(value(&["5 km/h to base"]), "≈ 1.388888889 m/s");
    assert_eq!(value(&["1 V to base"]), "1 kg·m²/(s³·A)");
    assert_eq!(value(&["2 km × 3 m to base"]), "6000 m²");
    assert_eq!(value(&["1 B to base"]), "8 bit");
}

#[test]
fn units_setting() {
    let mut s = session();
    assert_eq!(
        run(&mut s, &[":set units best"]),
        "display.units = \"best\""
    );
    assert_eq!(run(&mut s, &["5 km + 300 m"]), "[ 5 km + 300 m ] => 5.3 km");
    // An explicit `to` wins over the setting.
    assert_eq!(run(&mut s, &["5 km to m"]), "[ 5 km to m ] => 5000 m");
    assert_eq!(
        run(&mut s, &[":set units base", "5 km + 300 m"]),
        "[ 5 km + 300 m ] => 5300 m"
    );
    assert_eq!(
        run(&mut s, &["5 km + 300 m to written"]),
        "[ 5 km + 300 m to written ] => 5.3 km"
    );
}

#[test]
fn output_format_spec_7_5_3() {
    assert_eq!(value(&["90° to rad"]), "(π/2) rad ≈ 1.570796327 rad");
    // A fraction before a unit is parenthesized so that it reads back.
    assert_eq!(value(&["25π/4 × 1 m"]), "(25π/4) m ≈ 19.63495408 m");
    assert_eq!(value(&[":set format fraction", "0.75 m"]), "(3/4) m");
    assert_eq!(value(&[":set format fraction", "(1/3) × 1°"]), "(1/3)°");
    assert_eq!(
        value(&[":set format fraction", "2.5 h to 30 min"]),
        "5 × 30 min"
    );
    assert_eq!(value(&[":set format fraction", "0.75"]), "3/4");
    assert_eq!(value(&["45°"]), "45°");
    assert_eq!(value(&["50 s⁻¹"]), "50 s⁻¹");
    assert_eq!(value(&["2 m⁻¹ × 3 s⁻²"]), "6 m⁻¹·s⁻²");
    assert_eq!(value(&["9 kiloseconds"]), "9 kiloseconds");
    assert_eq!(value(&["1 kilosecond"]), "1 kilosecond");
    assert_eq!(value(&["3 kilometers"]), "3 km");
    assert_eq!(value(&["2 mi/gal"]), "2 mi/gal");
    assert_eq!(value(&["3 Ω"]), "3 Ω");
    assert_eq!(value(&["2 ohm"]), "2 Ω");
}

#[test]
fn functions_spec_7_6() {
    assert_eq!(value(&["round(2.567 km)"]), "3 km");
    assert_eq!(value(&["round(2.567 km to m)"]), "2567 m");
    assert_eq!(value(&["floor(2.5 h)"]), "2 h");
    assert_eq!(value(&["abs(-3 m)"]), "3 m");
    assert_eq!(value(&["sign(-3 m)"]), "-1");
    assert_eq!(value(&["max(1 km, 300 m)"]), "1 km");
    assert_eq!(value(&["min(1 km, 300 m)"]), "0.3 km");
    assert_eq!(value(&["hypot(3 m, 4 m)"]), "5 m");
    assert_eq!(value(&["sqrt(16 m²)"]), "4 m");
    assert_eq!(value(&["cbrt(8 m³)"]), "2 m");
    // ha is L²: its square root is shown in base units.
    assert_eq!(value(&["sqrt(4 ha)"]), "200 m");
    assert_eq!(value(&["if(1 m, 2 s, 3 kg)"]), "2 s");
    assert_eq!(value(&["1 km > 300 m"]), "1");
    assert_eq!(value(&["1 km == 1000 m"]), "1");
    assert_eq!(value(&["#double $x = 2 $x", "#double(3 km)"]), "6 km");
    for _ in 0..10 {
        let v = value(&["randi(1 km, 3 km)"]);
        assert!(["1 km", "2 km", "3 km"].contains(&v.as_str()), "{v}");
    }
    assert!(value(&["randf(1 m, 2 m)"]).ends_with(" m"));
    assert_eq!(
        error(&["sin(1 m)"]),
        (
            Kind::NeedsDimensionless,
            "sin needs a dimensionless argument, got length".into()
        )
    );
    assert_eq!(
        error(&["sqrt(2 m)"]),
        (Kind::InvalidPower, "sqrt needs even powers, got m¹".into())
    );
    assert_eq!(
        error(&["cbrt(2 m²)"]).1,
        "cbrt needs powers divisible by 3, got m²"
    );
    assert_eq!(
        error(&["max(1 m, 1 s)"]).1,
        "max needs equal dimensions, got length and time"
    );
    assert_eq!(error(&["1 m > 1 s"]).1, "cannot compare length and time");
    assert_eq!(error(&["(2 m)!"]).0, Kind::NeedsDimensionless);
    assert_eq!(error(&["band(1 m, 1)"]).0, Kind::NeedsDimensionless);
    assert_eq!(
        error(&["randi(3 km, 1 km)"]).1,
        "randi needs a non-empty range, got [3 km, 1 km]"
    );
}

#[test]
fn conversion_spec_7_7() {
    assert_eq!(value(&["3 h to 30 min"]), "6 × 30 min");
    assert_eq!(value(&["(5 km to m) + 1 m"]), "5001 m");
    assert_eq!(
        value(&["$a = 1 km", "$b = 500 m", "$a + $b to m"]),
        "1500 m"
    );
    assert_eq!(value(&["60 mph to km/h"]), "96.56064 km/h");
    assert_eq!(value(&["1 GiB to MB"]), "1073.741824 MB");
    assert_eq!(value(&["1 mi -> ft"]), "5280 ft");
    assert_eq!(
        error(&["1 m to s"]),
        (
            Kind::InvalidConversion,
            "cannot convert length to time".into()
        )
    );
    assert_eq!(
        error(&["1 to m"]).1,
        "cannot convert a number without units to length"
    );
    assert_eq!(
        error(&["3 m to hex"]),
        (
            Kind::InvalidConversion,
            "cannot show a value with units in another base".into()
        )
    );
}

#[test]
fn angles_spec_7_8() {
    assert_eq!(value(&["30° + 15°"]), "45°");
    assert_eq!(value(&["30° + 1"]), "≈ 87.29577951°");
    assert_eq!(value(&["1 + 30°"]), "≈ 1.523598776");
    assert_eq!(value(&["sin(30)"]), "≈ -0.9880316241");
    assert_eq!(value(&["cos(60°)"]), "0.5");
    assert_eq!(value(&["1 turn to °"]), "360°");
    assert_eq!(value(&["100 grad to °"]), "90°");
}

#[test]
fn temperature_spec_7_9() {
    assert_eq!(value(&["20 °C to °F"]), "68 °F");
    assert_eq!(value(&["-40 °F to °C"]), "-40 °C");
    assert_eq!(value(&["300 K to °C"]), "26.85 °C");
    assert_eq!(value(&["(20 °C to K) × 2"]), "586.3 K");
    assert_eq!(value(&["20 degC to degF"]), "68 °F");
    assert_eq!(value(&["0 K to °F"]), "-459.67 °F");
    assert_eq!(
        error(&["1 m to °C"]),
        (
            Kind::InvalidConversion,
            "cannot convert length to temperature".into()
        )
    );
}

#[test]
fn variables_keep_units() {
    let mut s = session();
    run(&mut s, &["$d = 100 km", "$t = 2 h"]);
    assert_eq!(
        run(&mut s, &["$"]),
        "[ $ans => 2 h ]\n[ $d => 100 km ]\n[ $t => 2 h ]"
    );
    assert_eq!(run(&mut s, &["$d / $t"]), "[ $d ÷ $t ] => 50 km/h");
}

// ---- spec §7.5.3: every displayed result reads back as the same value ----

const UNIT_WORDS: &[&str] = &[
    "m",
    "km",
    "cm",
    "g",
    "kg",
    "mg",
    "s",
    "ms",
    "min",
    "h",
    "d",
    "wk",
    "yr",
    "A",
    "mA",
    "K",
    "mol",
    "cd",
    "N",
    "kN",
    "Pa",
    "kPa",
    "J",
    "kJ",
    "W",
    "kW",
    "Hz",
    "MHz",
    "V",
    "Ω",
    "kΩ",
    "C",
    "F",
    "µF",
    "T",
    "Wb",
    "H",
    "lm",
    "lx",
    "sr",
    "Gy",
    "kat",
    "L",
    "mL",
    "ha",
    "bar",
    "eV",
    "Wh",
    "kWh",
    "in",
    "ft",
    "mi",
    "lb",
    "oz",
    "gal",
    "mph",
    "psi",
    "bit",
    "B",
    "kB",
    "KiB",
    "°",
    "rad",
    "turn",
    "kiloseconds",
    "megagrams",
];

fn exact_quantity() -> impl Strategy<Value = String> {
    let unit = (
        proptest::sample::select(UNIT_WORDS),
        prop_oneof![-3i32..=-1, 1i32..=3],
    );
    (
        -1_000_000i64..=1_000_000,
        proptest::sample::select(&[1i64, 2, 3, 4, 5, 7, 8, 10, 1000][..]),
        any::<bool>(),
        proptest::collection::vec(unit, 1..=3),
    )
        .prop_map(|(num, den, pi, units)| {
            let mut e = format!("({num}/{den})");
            if pi {
                e.push_str(" × π");
            }
            for (u, p) in units {
                let _ = write!(e, " × 1 {u}^{p}");
            }
            e
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    #[test]
    fn displayed_quantities_read_back(
        expr in exact_quantity(),
        mode in proptest::sample::select(&["written", "best", "base"][..]),
        fraction in any::<bool>(),
    ) {
        let mut s = session();
        if fraction {
            s.execute(":set format fraction").unwrap();
        }
        let statement = format!("$x = {expr} to {mode}");
        let shown = match s.execute(&statement) {
            Ok(crate::Outcome::Value { value, .. }) => value,
            Ok(other) => panic!("{other:?}"),
            // A value too large for the size limit is not a display question.
            Err(d) if d.kind == Kind::SizeLimit => return Ok(()),
            Err(d) => panic!("{statement}: {}", format_diagnostic(&d, &statement)),
        };
        // Only the exact part can read back exactly; a rounded value cannot.
        if shown.starts_with('≈') {
            return Ok(());
        }
        let exact = shown.split(" ≈ ").next().unwrap_or_default();
        let again = format!("$y = {exact}");
        let read = s.execute(&again);
        prop_assert!(read.is_ok(), "{statement} shows {shown:?}, which does not read back: {}",
            read.err().map_or_else(String::new, |d| format_diagnostic(&d, &again)));
        let same = run(&mut s, &["$x == $y"]);
        prop_assert_eq!(same, "[ $x == $y ] => 1", "{} shows {:?}", statement, shown);
    }
}
