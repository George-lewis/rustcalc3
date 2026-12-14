//! Settings changed by `:set` (spec §3.9).

use crate::{Compare, Display, UnitDisplay};

/// One `:set name value`, already checked against the ranges of spec §3.9.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Setting {
    Precision(u16),
    Display(Display),
    Base(u8),
    Units(UnitDisplay),
    Compare(Compare),
    CompareDigits(u32),
    ExactBits(u32),
    MaxDepth(u32),
    Seed(u64),
    ShowInputs(bool),
}

/// The setting names, in the order of spec §3.9 (`:set` lists them in this order).
pub(crate) const NAMES: &[&str] = &[
    "precision",
    "display",
    "base",
    "units",
    "compare",
    "compare_digits",
    "exact_bits",
    "max_depth",
    "seed",
    "show_inputs",
];

/// The inclusive range of each numeric setting (spec §3.9).
pub(crate) const PRECISION: (u64, u64) = (1, 1000);
pub(crate) const BASE: (u64, u64) = (2, 36);
pub(crate) const COMPARE_DIGITS: (u64, u64) = (10, 10_000);
pub(crate) const EXACT_BITS: (u64, u64) = (1024, 16_777_216);
pub(crate) const MAX_DEPTH: (u64, u64) = (1, 10_000);
pub(crate) const SEED: (u64, u64) = (0, u64::MAX);
