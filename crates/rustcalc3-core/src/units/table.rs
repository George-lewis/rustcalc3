//! The unit and prefix tables (spec §7.2).
//!
//! The names and the prefix rules classify words (spec §2.2.4, §7.2.3). Dimensions and exact
//! factors are in `quantity.rs`.

/// Which prefixes a unit accepts (spec §7.2.1–§7.2.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Prefixable {
    No,
    /// Every SI prefix.
    Si,
    /// For `bit` and `B`: SI prefixes from `k` upward, and the binary prefixes.
    Information,
}

#[derive(Debug)]
pub(crate) struct UnitDef {
    /// Case-sensitive symbols. The first is the primary symbol.
    pub symbols: &'static [&'static str],
    /// Long names as (singular, plural), lowercase; matched without regard to case.
    pub long: &'static [(&'static str, &'static str)],
    pub prefixable: Prefixable,
    /// `°C` and `°F`: only allowed in `to` conversions (spec §7.9).
    pub temperature: bool,
}

const fn unit(
    symbols: &'static [&'static str],
    long: &'static [(&'static str, &'static str)],
    prefixable: Prefixable,
) -> UnitDef {
    UnitDef {
        symbols,
        long,
        prefixable,
        temperature: false,
    }
}

use Prefixable::{Information, No, Si};

/// Every unit of spec §7.2.1, in the order of its tables.
pub(crate) static UNITS: &[UnitDef] = &[
    // SI base units
    unit(&["m"], &[("meter", "meters"), ("metre", "metres")], Si),
    unit(&["g"], &[("gram", "grams")], Si),
    unit(&["s"], &[("second", "seconds")], Si),
    unit(&["A"], &[("ampere", "amperes"), ("amp", "amps")], Si),
    unit(&["K"], &[("kelvin", "kelvin")], Si),
    unit(&["mol"], &[("mole", "moles")], Si),
    unit(&["cd"], &[("candela", "candelas")], Si),
    // SI derived units
    unit(&["rad"], &[("radian", "radians")], Si),
    unit(&["sr"], &[("steradian", "steradians")], Si),
    unit(&["Hz"], &[("hertz", "hertz")], Si),
    unit(&["N"], &[("newton", "newtons")], Si),
    unit(&["Pa"], &[("pascal", "pascals")], Si),
    unit(&["J"], &[("joule", "joules")], Si),
    unit(&["W"], &[("watt", "watts")], Si),
    unit(&["C"], &[("coulomb", "coulombs")], Si),
    unit(&["V"], &[("volt", "volts")], Si),
    unit(&["F"], &[("farad", "farads")], Si),
    // `Ω` is U+03A9; the ohm sign U+2126 is accepted too (spec §7.4).
    unit(&["Ω", "\u{2126}", "ohm"], &[("ohm", "ohms")], Si),
    unit(&["S"], &[("siemens", "siemens")], Si),
    unit(&["Wb"], &[("weber", "webers")], Si),
    unit(&["T"], &[("tesla", "teslas")], Si),
    unit(&["H"], &[("henry", "henries")], Si),
    unit(&["lm"], &[("lumen", "lumens")], Si),
    unit(&["lx"], &[("lux", "lux")], Si),
    unit(&["Bq"], &[("becquerel", "becquerels")], Si),
    unit(&["Gy"], &[("gray", "grays")], Si),
    unit(&["Sv"], &[("sievert", "sieverts")], Si),
    unit(&["kat"], &[("katal", "katals")], Si),
    // Common non-SI units
    unit(&["min"], &[("minute", "minutes")], No),
    unit(&["h"], &[("hour", "hours")], No),
    unit(&["d"], &[("day", "days")], No),
    unit(&["wk"], &[("week", "weeks")], No),
    unit(&["yr"], &[("year", "years")], No),
    unit(&["L"], &[("liter", "liters"), ("litre", "litres")], Si),
    unit(&["t"], &[("tonne", "tonnes")], No),
    unit(&["°", "deg"], &[("degree", "degrees")], No),
    unit(&["grad"], &[("gradian", "gradians")], No),
    unit(&["turn"], &[("turn", "turns")], No),
    unit(&["ha"], &[("hectare", "hectares")], No),
    unit(&["bar"], &[("bar", "bars")], Si),
    unit(&["eV"], &[("electronvolt", "electronvolts")], Si),
    unit(&["Wh"], &[("watthour", "watthours")], Si),
    // US customary and imperial units
    unit(&["in"], &[("inch", "inches")], No),
    unit(&["ft"], &[("foot", "feet")], No),
    unit(&["yd"], &[("yard", "yards")], No),
    unit(&["mi"], &[("mile", "miles")], No),
    unit(&["oz"], &[("ounce", "ounces")], No),
    unit(&["lb"], &[("pound", "pounds")], No),
    unit(&["gal"], &[("gallon", "gallons")], No),
    unit(&["qt"], &[("quart", "quarts")], No),
    unit(&["pt"], &[("pint", "pints")], No),
    unit(&["floz"], &[("fluid_ounce", "fluid_ounces")], No),
    unit(&["mph"], &[], No),
    unit(&["psi"], &[], No),
    // Information units
    unit(&["bit"], &[("bit", "bits")], Information),
    unit(&["B"], &[("byte", "bytes")], Information),
    // Temperature scales
    UnitDef {
        symbols: &["°C", "degC"],
        long: &[("celsius", "celsius")],
        prefixable: No,
        temperature: true,
    },
    UnitDef {
        symbols: &["°F", "degF"],
        long: &[("fahrenheit", "fahrenheit")],
        prefixable: No,
        temperature: true,
    },
];

/// What a prefix multiplies by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Scale {
    /// 10 to this power.
    Decimal(i32),
    /// 2 to this power.
    Binary(i32),
}

#[derive(Debug)]
pub(crate) struct PrefixDef {
    /// Case-sensitive symbols. The first is the primary symbol.
    pub symbols: &'static [&'static str],
    /// The long prefix, lowercase.
    pub long: &'static str,
    pub scale: Scale,
}

const fn si(symbols: &'static [&'static str], long: &'static str, exp: i32) -> PrefixDef {
    PrefixDef {
        symbols,
        long,
        scale: Scale::Decimal(exp),
    }
}

const fn bin(symbol: &'static [&'static str], long: &'static str, exp: i32) -> PrefixDef {
    PrefixDef {
        symbols: symbol,
        long,
        scale: Scale::Binary(exp),
    }
}

/// The prefixes of spec §7.2.2.
pub(crate) static PREFIXES: &[PrefixDef] = &[
    si(&["Q"], "quetta", 30),
    si(&["R"], "ronna", 27),
    si(&["Y"], "yotta", 24),
    si(&["Z"], "zetta", 21),
    si(&["E"], "exa", 18),
    si(&["P"], "peta", 15),
    si(&["T"], "tera", 12),
    si(&["G"], "giga", 9),
    si(&["M"], "mega", 6),
    si(&["k"], "kilo", 3),
    si(&["h"], "hecto", 2),
    si(&["da"], "deca", 1),
    si(&["d"], "deci", -1),
    si(&["c"], "centi", -2),
    si(&["m"], "milli", -3),
    si(&["µ", "μ", "u"], "micro", -6),
    si(&["n"], "nano", -9),
    si(&["p"], "pico", -12),
    si(&["f"], "femto", -15),
    si(&["a"], "atto", -18),
    si(&["z"], "zepto", -21),
    si(&["y"], "yocto", -24),
    si(&["r"], "ronto", -27),
    si(&["q"], "quecto", -30),
    bin(&["Ki"], "kibi", 10),
    bin(&["Mi"], "mebi", 20),
    bin(&["Gi"], "gibi", 30),
    bin(&["Ti"], "tebi", 40),
    bin(&["Pi"], "pebi", 50),
    bin(&["Ei"], "exbi", 60),
];

/// An index into [`UNITS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct UnitId(pub u16);

/// An index into [`PREFIXES`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct PrefixId(pub u16);

/// A unit, possibly with a prefix: what a unit word means.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct UnitRef {
    pub unit: UnitId,
    pub prefix: Option<PrefixId>,
}

impl UnitId {
    pub(crate) fn def(self) -> &'static UnitDef {
        &UNITS[usize::from(self.0)]
    }
}

impl PrefixId {
    pub(crate) fn def(self) -> &'static PrefixDef {
        &PREFIXES[usize::from(self.0)]
    }
}

/// Whether `prefix` may be used with a unit that is `prefixable` (spec §7.2.2).
pub(crate) fn allows(prefixable: Prefixable, prefix: &PrefixDef) -> bool {
    match (prefixable, prefix.scale) {
        (Prefixable::No, _) | (Prefixable::Si, Scale::Binary(_)) => false,
        (Prefixable::Si, Scale::Decimal(_)) | (Prefixable::Information, Scale::Binary(_)) => true,
        (Prefixable::Information, Scale::Decimal(exp)) => exp >= 3,
    }
}

fn ids() -> impl Iterator<Item = (UnitId, &'static UnitDef)> {
    UNITS
        .iter()
        .enumerate()
        .map(|(i, d)| (UnitId(u16::try_from(i).unwrap_or(u16::MAX)), d))
}

fn prefix_ids() -> impl Iterator<Item = (PrefixId, &'static PrefixDef)> {
    PREFIXES
        .iter()
        .enumerate()
        .map(|(i, d)| (PrefixId(u16::try_from(i).unwrap_or(u16::MAX)), d))
}

/// Every reading of `word` as a prefixed unit symbol (case-sensitive).
fn prefixed_symbol_readings(word: &str) -> Vec<UnitRef> {
    let mut found = Vec::new();
    for (pid, prefix) in prefix_ids() {
        for psym in prefix.symbols {
            let Some(rest) = word.strip_prefix(psym) else {
                continue;
            };
            for (uid, unit) in ids() {
                if allows(unit.prefixable, prefix) && unit.symbols.contains(&rest) {
                    found.push(UnitRef {
                        unit: uid,
                        prefix: Some(pid),
                    });
                }
            }
        }
    }
    found
}

fn long_reading(folded: &str) -> Option<UnitId> {
    ids()
        .find(|(_, u)| u.long.iter().any(|&(s, p)| s == folded || p == folded))
        .map(|(id, _)| id)
}

/// A unit word as the lexer found it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct UnitWord {
    pub unit: UnitRef,
    /// True if it was written as a long name (`kilometers`), false for a symbol (`km`).
    pub long: bool,
}

/// What a word means as a unit (spec §7.2.3, steps 2 and 3), or `None`.
///
/// Builtin words are classified before units (spec §2.2.4), so the caller checks them first.
pub(crate) fn lookup_word(word: &str) -> Option<UnitWord> {
    let symbol = |unit| Some(UnitWord { unit, long: false });
    let long = |unit| Some(UnitWord { unit, long: true });
    // Step 2: a unit symbol, exactly; an exact unit name wins over a prefix split.
    if let Some((unit, _)) = ids().find(|(_, u)| u.symbols.contains(&word)) {
        return symbol(UnitRef { unit, prefix: None });
    }
    // Step 2: a prefixed unit symbol. The ambiguity test checks there is at most one reading.
    if let Some(&reading) = prefixed_symbol_readings(word).first() {
        return symbol(reading);
    }
    // Step 3: a long name, without regard to case, singular or plural, possibly prefixed.
    let folded = crate::builtins::fold_case(word);
    if let Some(unit) = long_reading(&folded) {
        return long(UnitRef { unit, prefix: None });
    }
    for (pid, prefix) in prefix_ids() {
        if let Some(rest) = folded.strip_prefix(prefix.long)
            && let Some(unit) = long_reading(rest)
            && allows(unit.def().prefixable, prefix)
        {
            return long(UnitRef {
                unit,
                prefix: Some(pid),
            });
        }
    }
    None
}

/// Unit words for "did you mean" hints (spec §7.2.3): `(word, is_long_name)`. Unprefixed
/// symbols and long names first, then prefixed symbols.
/// Every unit word for suggestions: symbols and long names, then prefixed symbols; `true` marks a
/// long name, compared without case.
#[cfg(test)]
pub(crate) fn suggestion_words() -> Vec<(String, bool)> {
    suggestion_words_near_list((0, 0), usize::MAX)
}

/// [`suggestion_words_near`] as a list of words.
#[cfg(test)]
pub(crate) fn suggestion_words_near_list(
    lengths: (usize, usize),
    limit: usize,
) -> Vec<(String, bool)> {
    let mut words = Vec::new();
    suggestion_words_near(lengths, limit, |prefix, symbol, long| {
        words.push((format!("{prefix}{symbol}"), long));
    });
    words
}

/// The unit words for suggestions, symbols and long names first and then prefixed symbols (`true`
/// marks a long name, compared without case), that can be within `limit` edits of a
/// word: symbols (and prefixed symbols) within `limit` chars of `lengths.0` long, long names
/// within `limit` of `lengths.1`. A prefixed symbol is only built if its length is near.
///
/// Each word goes to `visit` as a prefix (empty if none) and the rest, so that nothing is built
/// for a word that is not chosen.
pub(crate) fn suggestion_words_near(
    lengths: (usize, usize),
    limit: usize,
    mut visit: impl FnMut(&'static str, &'static str, bool),
) {
    let near = |n: usize, of: usize| n.abs_diff(of) <= limit;
    let len = |s: &str| s.chars().count();
    for (_, unit) in ids() {
        for s in unit.symbols {
            if near(len(s), lengths.0) {
                visit("", s, false);
            }
        }
        for (s, _) in unit.long {
            if near(len(s), lengths.1) {
                visit("", s, true);
            }
        }
    }
    for (_, unit) in ids() {
        for (_, prefix) in prefix_ids() {
            if allows(unit.prefixable, prefix) {
                for ps in prefix.symbols {
                    for s in unit.symbols {
                        if near(len(ps) + len(s), lengths.0) {
                            visit(ps, s, false);
                        }
                    }
                }
            }
        }
    }
}

/// [`lookup_word`] without the spelling.
#[cfg(test)]
pub(crate) fn lookup(word: &str) -> Option<UnitRef> {
    lookup_word(word).map(|w| w.unit)
}

/// Prefixed units that are shown as symbols (spec §7.5.3). Any other prefixed unit is spelled
/// out with its long name.
const COMMON_PREFIXED: &[&str] = &[
    "km",
    "cm",
    "mm",
    "\u{b5}m",
    "nm",
    "mg",
    "kg",
    "ms",
    "\u{b5}s",
    "ns",
    "ps",
    "kJ",
    "MJ",
    "GJ",
    "kWh",
    "MWh",
    "kW",
    "MW",
    "GW",
    "kHz",
    "MHz",
    "GHz",
    "THz",
    "hPa",
    "kPa",
    "MPa",
    "mbar",
    "mL",
    "kN",
    "mA",
    "kA",
    "mV",
    "kV",
    "k\u{3a9}",
    "M\u{3a9}",
    "\u{b5}F",
    "nF",
    "pF",
    "mmol",
    "\u{b5}mol",
    "keV",
    "MeV",
    "GeV",
    "kB",
    "MB",
    "GB",
    "TB",
    "PB",
    "KiB",
    "MiB",
    "GiB",
    "TiB",
    "kbit",
    "Mbit",
    "Gbit",
];

impl UnitRef {
    /// The primary symbol, with the primary prefix symbol: `km`, `µs`.
    pub(crate) fn symbol(self) -> String {
        let unit = self.unit.def().symbols[0];
        match self.prefix {
            Some(p) => format!("{}{unit}", p.def().symbols[0]),
            None => unit.to_owned(),
        }
    }

    /// The long name, singular or plural, with the long prefix: `kiloseconds`. `None` for units
    /// without a long name (`mph`).
    pub(crate) fn long_name(self, plural: bool) -> Option<String> {
        let &(singular, plural_name) = self.unit.def().long.first()?;
        let name = if plural { plural_name } else { singular };
        Some(match self.prefix {
            Some(p) => format!("{}{name}", p.def().long),
            None => name.to_owned(),
        })
    }

    /// True if this unit is shown as a symbol in output (spec §7.5.3): every unprefixed unit,
    /// and the common prefixed units.
    pub(crate) fn shown_as_symbol(self) -> bool {
        self.prefix.is_none() || COMMON_PREFIXED.contains(&self.symbol().as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The length filter keeps exactly the words a full list would offer at that distance.
    #[test]
    fn suggestion_words_near_is_the_full_list_filtered() {
        let all = suggestion_words();
        let len = |s: &str| s.chars().count();
        for lengths in [(1, 1), (2, 2), (3, 5), (6, 6), (12, 12)] {
            for limit in 0..=2 {
                let expected: Vec<_> = all
                    .iter()
                    .filter(|(w, long)| {
                        let of = if *long { lengths.1 } else { lengths.0 };
                        len(w).abs_diff(of) <= limit
                    })
                    .cloned()
                    .collect();
                assert_eq!(
                    suggestion_words_near_list(lengths, limit),
                    expected,
                    "{lengths:?} {limit}"
                );
            }
        }
    }
    use crate::builtins::{all_builtin_words, fold_case};
    use std::collections::{BTreeMap, BTreeSet};

    /// Every unit word: (spelling, is it case-sensitive, meaning).
    fn all_unit_words() -> Vec<(String, bool, UnitRef)> {
        let mut words = Vec::new();
        for (uid, unit) in ids() {
            let bare = UnitRef {
                unit: uid,
                prefix: None,
            };
            for s in unit.symbols {
                words.push(((*s).to_owned(), true, bare));
            }
            for (s, p) in unit.long {
                words.push(((*s).to_owned(), false, bare));
                words.push(((*p).to_owned(), false, bare));
            }
            for (pid, prefix) in prefix_ids() {
                if !allows(unit.prefixable, prefix) {
                    continue;
                }
                let r = UnitRef {
                    unit: uid,
                    prefix: Some(pid),
                };
                for ps in prefix.symbols {
                    for s in unit.symbols {
                        words.push((format!("{ps}{s}"), true, r));
                    }
                }
                for (s, p) in unit.long {
                    words.push((format!("{}{s}", prefix.long), false, r));
                    words.push((format!("{}{p}", prefix.long), false, r));
                }
            }
        }
        words
    }

    /// spec §7.2.3: "every prefix × unit combination resolves to exactly one unit".
    #[test]
    fn every_unit_word_has_one_meaning() {
        let mut meanings: BTreeMap<(String, bool), BTreeSet<UnitRef>> = BTreeMap::new();
        for (word, case_sensitive, r) in all_unit_words() {
            let key = if case_sensitive {
                word
            } else {
                fold_case(&word)
            };
            meanings.entry((key, case_sensitive)).or_default().insert(r);
        }
        let mut problems = Vec::new();
        for ((word, case_sensitive), refs) in &meanings {
            if refs.len() > 1 {
                // Allowed only when one reading is an unprefixed unit: that one wins.
                let bare: Vec<_> = refs.iter().filter(|r| r.prefix.is_none()).collect();
                if bare.len() != 1 {
                    problems.push(format!("`{word}` has {} meanings", refs.len()));
                }
            }
            // Each spelling must look up to one of its meanings.
            if *case_sensitive {
                let got = lookup(word);
                if !got.is_some_and(|g| refs.contains(&g)) {
                    problems.push(format!("`{word}` looks up to {got:?}"));
                }
            }
        }
        assert!(problems.is_empty(), "{problems:#?}");
    }

    /// spec §7.2.3: "There are no other overlaps between unit words and other builtin words"
    /// (the exception is `min`, settled by the rule in §2.2.4).
    #[test]
    fn no_unit_word_is_a_builtin_word() {
        let builtins: BTreeSet<_> = all_builtin_words().into_iter().collect();
        let mut clashes = BTreeSet::new();
        for (word, _, _) in all_unit_words() {
            let folded = fold_case(&word);
            if builtins.contains(folded.as_str()) && word != "min" {
                clashes.insert(word);
            }
        }
        assert!(
            clashes.is_empty(),
            "unit words that are builtin words: {clashes:?}"
        );
    }

    /// spec §7.2.3: plurals add `s`, except the listed ones.
    #[test]
    fn plurals_follow_the_spec_rule() {
        let irregular = [("inch", "inches"), ("foot", "feet"), ("henry", "henries")];
        let unchanged = ["hertz", "lux", "siemens", "kelvin", "celsius", "fahrenheit"];
        for unit in UNITS {
            for &(s, p) in unit.long {
                let expected = if let Some(&(_, ip)) = irregular.iter().find(|(is, _)| *is == s) {
                    ip.to_owned()
                } else if unchanged.contains(&s) {
                    s.to_owned()
                } else {
                    format!("{s}s")
                };
                assert_eq!(p, expected, "plural of {s}");
            }
        }
    }

    fn sym(word: &str) -> Option<(&'static str, Option<&'static str>)> {
        lookup(word).map(|r| {
            (
                r.unit.def().symbols[0],
                r.prefix.map(|p| p.def().symbols[0]),
            )
        })
    }

    #[test]
    fn lookup_examples_from_the_spec() {
        // §7.2.3 step 2: case-sensitive symbols
        assert_eq!(sym("mA"), Some(("A", Some("m"))));
        assert_eq!(sym("MA"), Some(("A", Some("M"))));
        assert_eq!(sym("pa"), None);
        assert_eq!(sym("Pa"), Some(("Pa", None)));
        // exact unit names win over prefix splits
        assert_eq!(sym("h"), Some(("h", None)));
        assert_eq!(sym("d"), Some(("d", None)));
        assert_eq!(sym("cd"), Some(("cd", None)));
        assert_eq!(sym("min"), Some(("min", None)));
        assert_eq!(sym("ft"), Some(("ft", None)));
        // §7.2.3 step 3: long names, any case, singular or plural, prefixed
        assert_eq!(sym("Meters"), Some(("m", None)));
        assert_eq!(sym("HOURS"), Some(("h", None)));
        assert_eq!(sym("kiloSeconds"), Some(("s", Some("k"))));
        assert_eq!(sym("microseconds"), Some(("s", Some("µ"))));
        // §7.2.2 examples
        assert_eq!(sym("km"), Some(("m", Some("k"))));
        assert_eq!(sym("µs"), Some(("s", Some("µ"))));
        assert_eq!(sym("μs"), Some(("s", Some("µ"))));
        assert_eq!(sym("us"), Some(("s", Some("µ"))));
        assert_eq!(sym("kWh"), Some(("Wh", Some("k"))));
        assert_eq!(sym("GiB"), Some(("B", Some("Gi"))));
        assert_eq!(sym("kg"), Some(("g", Some("k"))));
        assert_eq!(sym("kΩ"), Some(("Ω", Some("k"))));
        assert_eq!(sym("k\u{2126}"), Some(("Ω", Some("k"))));
        assert_eq!(sym("kohm"), Some(("Ω", Some("k"))));
        assert_eq!(sym("kiloohms"), Some(("Ω", Some("k"))));
        // B and bit: SI prefixes from k upward, and binary prefixes only
        assert_eq!(sym("dB"), None);
        assert_eq!(sym("mB"), None);
        assert_eq!(sym("kB"), Some(("B", Some("k"))));
        assert_eq!(sym("KiB"), Some(("B", Some("Ki"))));
        assert_eq!(sym("Kim"), None);
        // not prefixable
        assert_eq!(sym("kmin"), None);
        assert_eq!(sym("kft"), None);
        // temperature scales
        assert_eq!(sym("degC"), Some(("°C", None)));
        assert_eq!(sym("Celsius"), Some(("°C", None)));
        assert_eq!(sym("°"), Some(("°", None)));
        assert_eq!(sym("deg"), Some(("°", None)));
    }

    #[test]
    fn spelling_is_recorded() {
        assert!(!lookup_word("km").is_some_and(|w| w.long));
        assert!(lookup_word("kilometers").is_some_and(|w| w.long));
        assert!(!lookup_word("ohm").is_some_and(|w| w.long));
    }

    #[test]
    fn common_prefixed_units_spec_7_5_3() {
        for s in COMMON_PREFIXED {
            let r = lookup(s).unwrap_or_else(|| panic!("{s} is not a unit"));
            assert_eq!(r.symbol(), *s, "{s} must be written with primary symbols");
            assert!(r.prefix.is_some(), "{s} is not prefixed");
        }
        let ks = lookup("ks").unwrap();
        assert!(!ks.shown_as_symbol());
        assert_eq!(ks.long_name(true).as_deref(), Some("kiloseconds"));
        assert_eq!(
            lookup("Mg").unwrap().long_name(false).as_deref(),
            Some("megagram")
        );
        assert!(lookup("h").unwrap().shown_as_symbol());
    }
}
