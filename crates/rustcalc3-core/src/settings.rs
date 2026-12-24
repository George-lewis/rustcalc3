//! Settings changed by `:set` (spec §3.9).

use crate::{Compare, Display, Exponent, Polar, UnitDisplay};

/// One `:set name value`, already checked against the ranges of spec §3.9.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Setting {
    Precision(u16),
    Display(Display),
    Exponent(Exponent),
    Polar(Polar),
    Base(u8),
    Units(UnitDisplay),
    Complex(bool),
    Compare(Compare),
    CompareDigits(u32),
    ExactBits(u32),
    MaxDepth(u32),
    Seed(u64),
    ShowInputs(bool),
    Timing(bool),
}

/// The setting names, in the order of spec §3.9 (`:set` lists them in this order).
pub(crate) const NAMES: &[&str] = &[
    "precision",
    "display",
    "exponent",
    "polar",
    "base",
    "units",
    "complex",
    "compare",
    "compare_digits",
    "exact_bits",
    "max_depth",
    "seed",
    "show_inputs",
    "timing",
];

/// The inclusive range of each numeric setting (spec §3.9).
pub(crate) const PRECISION: (u64, u64) = (1, 1000);
pub(crate) const BASE: (u64, u64) = (2, 36);
pub(crate) const COMPARE_DIGITS: (u64, u64) = (10, 10_000);
pub(crate) const EXACT_BITS: (u64, u64) = (1024, 16_777_216);
pub(crate) const MAX_DEPTH: (u64, u64) = (1, 10_000);
pub(crate) const SEED: (u64, u64) = (0, u64::MAX);

/// The value of `polar` as `:set` writes it.
pub(crate) fn polar_word(p: Polar) -> &'static str {
    match p {
        Polar::Off => "off",
        Polar::Angle => "angle",
        Polar::Exp => "exp",
    }
}

impl Setting {
    /// The name and the value as `:set` lists them (spec §3.9): `precision 5`, `base hex`.
    pub(crate) fn parts(self) -> (&'static str, String) {
        match self {
            Setting::Precision(p) => ("precision", p.to_string()),
            Setting::Display(Display::Decimal) => ("display", "decimal".to_owned()),
            Setting::Display(Display::Fraction) => ("display", "fraction".to_owned()),
            Setting::Exponent(Exponent::E) => ("exponent", "e".to_owned()),
            Setting::Exponent(Exponent::Power) => ("exponent", "power".to_owned()),
            Setting::Polar(p) => ("polar", polar_word(p).to_owned()),
            Setting::Complex(on) => ("complex", if on { "on" } else { "off" }.to_owned()),
            Setting::Base(b) => (
                "base",
                match b {
                    10 => "dec".to_owned(),
                    16 => "hex".to_owned(),
                    8 => "oct".to_owned(),
                    2 => "bin".to_owned(),
                    n => n.to_string(),
                },
            ),
            Setting::Units(UnitDisplay::Written) => ("units", "written".to_owned()),
            Setting::Units(UnitDisplay::Best) => ("units", "best".to_owned()),
            Setting::Units(UnitDisplay::Base) => ("units", "base".to_owned()),
            Setting::Compare(Compare::Tolerant) => ("compare", "tolerant".to_owned()),
            Setting::Compare(Compare::Strict) => ("compare", "strict".to_owned()),
            Setting::CompareDigits(n) => ("compare_digits", n.to_string()),
            Setting::ExactBits(n) => ("exact_bits", n.to_string()),
            Setting::MaxDepth(n) => ("max_depth", n.to_string()),
            Setting::Seed(s) => ("seed", s.to_string()),
            Setting::ShowInputs(on) => ("show_inputs", if on { "on" } else { "off" }.to_owned()),
            Setting::Timing(on) => ("timing", if on { "on" } else { "off" }.to_owned()),
        }
    }
}
