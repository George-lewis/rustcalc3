//! Settings (spec §3.9): their names, what they hold, and where their values came from.
//!
//! Every setting has a full name in a namespace, such as `display.precision`, and a short name,
//! the part after the dot. Either may be written wherever a setting is named; output and errors
//! use the full name.

use crate::{Compare, Display, Exponent, Polar, UnitDisplay};

/// One `:set name value`, already checked against the ranges of spec §3.9.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Setting {
    Precision(u16),
    Format(Display),
    Exponent(Exponent),
    Polar(Polar),
    Base(u8),
    Units(UnitDisplay),
    Complex(bool),
    Compare(Compare),
    CompareDigits(u32),
    Limit(Limit, u32),
    /// A seed, or `None` for `random`: a new seed each time.
    Seed(Option<u64>),
    ShowInputs(bool),
    Timing(bool),
}

/// What a setting is, for `:config` and for programs that show settings (spec §3.9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettingInfo {
    /// The full name, such as `display.precision`.
    pub name: &'static str,
    /// The values it takes, in words: `[1, 1000]`, `"decimal" or "fraction"`.
    pub values: &'static str,
    /// What it does, in a few words.
    pub about: &'static str,
}

impl SettingInfo {
    /// The namespace: `display` for `display.precision`.
    #[must_use]
    pub fn namespace(&self) -> &'static str {
        self.name.split_once('.').map_or("", |(ns, _)| ns)
    }

    /// The short name: `precision` for `display.precision`.
    #[must_use]
    pub fn short(&self) -> &'static str {
        self.name
            .split_once('.')
            .map_or(self.name, |(_, short)| short)
    }

    /// True for a setting of the session, which `with` cannot change (spec §2.5.3).
    #[must_use]
    pub fn session_only(&self) -> bool {
        self.namespace() == "session"
    }
}

/// Every setting, in the order that `:config` lists them (spec §3.9).
pub const SETTINGS: &[SettingInfo] = &[
    SettingInfo {
        name: "display.precision",
        values: "[1, 1000]",
        about: "significant digits in results",
    },
    SettingInfo {
        name: "display.format",
        values: "\"decimal\" or \"fraction\"",
        about: "how exact fractions are shown: 0.75 or 3/4",
    },
    SettingInfo {
        name: "display.exponent",
        values: "\"e\" or \"power\"",
        about: "how scientific notation is written: 1.5e-7 or 1.5×10⁻⁷",
    },
    SettingInfo {
        name: "display.polar",
        values: "\"off\", \"angle\" or \"exp\"",
        about: "how complex numbers are shown: 3 + 4i, 5∠53.13° or 5 e^(0.93i)",
    },
    SettingInfo {
        name: "display.base",
        values: "\"dec\", \"hex\", \"oct\", \"bin\", or a base in [2, 36]",
        about: "the base of results without units",
    },
    SettingInfo {
        name: "display.units",
        values: "\"written\", \"best\" or \"base\"",
        about: "the unit of results with units",
    },
    SettingInfo {
        name: "compute.complex",
        values: "\"on\" or \"off\"",
        about: "complex results where a real function has none: sqrt(-4) = 2i",
    },
    SettingInfo {
        name: "compute.compare",
        values: "\"tolerant\" or \"strict\"",
        about: "what happens when a comparison cannot be decided",
    },
    SettingInfo {
        name: "compute.compare_digits",
        values: "[10, 10000]",
        about: "digits computed before a comparison counts as undecided",
    },
    SettingInfo {
        name: "limits.exact_digits",
        values: "[300, 100000000]",
        about: "the most digits an exact number may have",
    },
    SettingInfo {
        name: "limits.call_depth",
        values: "[1, 1000000]",
        about: "how deeply user functions may call each other",
    },
    SettingInfo {
        name: "limits.real_size",
        values: "[100, 10000000]",
        about: "the most operations a computed real may be built from",
    },
    SettingInfo {
        name: "limits.real_depth",
        values: "[100, 10000000]",
        about: "how deeply the operations of a computed real may nest",
    },
    SettingInfo {
        name: "limits.work_digits",
        values: "[100, 10000000]",
        about: "the most digits one step of computing a real may work with",
    },
    SettingInfo {
        name: "limits.written_digits",
        values: "[1000, 100000000]",
        about: "the most digits a computed real may need when written out exactly",
    },
    SettingInfo {
        name: "session.seed",
        values: "\"random\" or [0, 18446744073709551615]",
        about: "the seed of randi and randf; random takes a new seed from the system",
    },
    SettingInfo {
        name: "session.show_inputs",
        values: "\"on\" or \"off\"",
        about: "after a result, show the values it read",
    },
    SettingInfo {
        name: "session.timing",
        values: "\"on\" or \"off\"",
        about: "after a result, show how long it took",
    },
];

/// The setting of the session named `name`, full or short, without regard to case.
pub(crate) fn find(name: &str) -> Option<&'static SettingInfo> {
    find_in(SETTINGS, name)
}

/// The setting in `list` named `name`, full or short, without regard to case.
pub(crate) fn find_in<'a>(list: &'a [SettingInfo], name: &str) -> Option<&'a SettingInfo> {
    let folded = name.to_ascii_lowercase();
    list.iter()
        .find(|s| s.name == folded || s.short() == folded)
}

/// Why `front`, the settings a front end registers, cannot be used: a name that is not
/// `namespace.name`, a namespace or a name that the session or another of them already has.
pub(crate) fn check_front_end(front: &[SettingInfo]) -> Result<(), String> {
    let mut seen: Vec<&str> = Vec::new();
    for s in front {
        if s.namespace().is_empty() || s.short().is_empty() || s.name != s.name.to_ascii_lowercase()
        {
            return Err(format!("`{}` is not a lowercase `namespace.name`", s.name));
        }
        if SETTINGS.iter().any(|c| c.namespace() == s.namespace()) {
            return Err(format!(
                "the namespace of `{}` belongs to the session",
                s.name
            ));
        }
        for name in [s.name, s.short()] {
            let taken = SETTINGS
                .iter()
                .any(|c| c.name == name || c.short() == name || c.namespace() == name)
                || seen.contains(&name);
            if taken {
                return Err(format!("the name `{name}` of `{}` is already used", s.name));
            }
        }
        seen.extend([s.name, s.short()]);
    }
    Ok(())
}

/// What a `:config` command asks of the front end's own settings (spec §3.9).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum FrontEndAction {
    /// Show them, as `:config get` does: one setting, or a namespace.
    Get,
    /// Set one to `value`, the rest of the line as written, without surrounding quotes. `span`
    /// is where the value is, for errors.
    Set { value: String, span: crate::Span },
    /// Put them back to their defaults. `all` for `:config reset` without a name, which has
    /// already reset the session's settings.
    Reset { all: bool },
}

/// A `:config` command about settings that a front end registered (spec §3.9): the session
/// passes it on, as it passes on the commands of the program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrontEndRequest {
    /// The settings, by full name.
    pub names: Vec<&'static str>,
    pub action: FrontEndAction,
    /// Where the setting is named in the statement, for errors.
    pub span: crate::Span,
}

/// The inclusive range of each numeric setting (spec §3.9).
pub(crate) const PRECISION: (u64, u64) = (1, 1000);
pub(crate) const BASE: (u64, u64) = (2, 36);
pub(crate) const COMPARE_DIGITS: (u64, u64) = (10, 10_000);
pub(crate) const SEED: (u64, u64) = (0, u64::MAX);

/// A work limit (spec §3.1): how much work or memory a statement may take.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Limit {
    /// `limits.exact_digits`: the size of exact numbers.
    ExactDigits,
    /// `limits.call_depth`: nested calls of user functions.
    CallDepth,
    /// `limits.real_size`: the operations a computed real is built from.
    RealSize,
    /// `limits.real_depth`: how deeply those operations nest.
    RealDepth,
    /// `limits.work_digits`: the precision of one step of computing a real.
    WorkDigits,
    /// `limits.written_digits`: the size of a computed real written out exactly.
    WrittenDigits,
}

impl Limit {
    /// Every limit, in the order of `:config`.
    pub const ALL: [Limit; 6] = [
        Limit::ExactDigits,
        Limit::CallDepth,
        Limit::RealSize,
        Limit::RealDepth,
        Limit::WorkDigits,
        Limit::WrittenDigits,
    ];

    /// The full name, such as `limits.exact_digits`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Limit::ExactDigits => "limits.exact_digits",
            Limit::CallDepth => "limits.call_depth",
            Limit::RealSize => "limits.real_size",
            Limit::RealDepth => "limits.real_depth",
            Limit::WorkDigits => "limits.work_digits",
            Limit::WrittenDigits => "limits.written_digits",
        }
    }

    /// The limit with full name `name`.
    pub(crate) fn named(name: &str) -> Option<Limit> {
        Limit::ALL.into_iter().find(|l| l.name() == name)
    }

    /// The values it takes. The tops keep a statement within memory: the evaluator needs no
    /// native stack for deep calls or deep reals.
    pub(crate) fn range(self) -> (u64, u64) {
        match self {
            Limit::ExactDigits => (300, 100_000_000),
            Limit::CallDepth => (1, 1_000_000),
            Limit::RealSize | Limit::RealDepth | Limit::WorkDigits => (100, 10_000_000),
            Limit::WrittenDigits => (1000, 100_000_000),
        }
    }

    /// The value a session starts with.
    #[must_use]
    pub fn default_value(self) -> u32 {
        match self {
            // 2^16 bits.
            Limit::ExactDigits => 19_728,
            Limit::CallDepth => 256,
            Limit::RealSize => 100_000,
            Limit::RealDepth => 10_000,
            // 2^18 bits.
            Limit::WorkDigits => 78_913,
            // 2^24 bits.
            Limit::WrittenDigits => 5_050_446,
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// The values of the work limits (spec §3.1, §3.9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits([u32; 6]);

impl Default for Limits {
    fn default() -> Self {
        Limits(Limit::ALL.map(Limit::default_value))
    }
}

impl Limits {
    /// The value of `limit`.
    #[must_use]
    pub fn get(&self, limit: Limit) -> u32 {
        self.0[limit.index()]
    }

    /// Sets `limit` to `value`, which should be in its range (spec §3.9); `:set` refuses
    /// values outside it.
    pub fn set(&mut self, limit: Limit, value: u32) {
        self.0[limit.index()] = value;
    }

    /// `limits.exact_digits` in bits.
    pub(crate) fn exact_bits(&self) -> u64 {
        digits_to_bits(self.get(Limit::ExactDigits))
    }

    /// The limits that computed reals check, in their units.
    pub(crate) fn real(&self) -> crate::number::real::RealLimits {
        crate::number::real::RealLimits {
            nodes: self.get(Limit::RealSize),
            depth: self.get(Limit::RealDepth),
            step_bits: i64::try_from(digits_to_bits(self.get(Limit::WorkDigits)))
                .unwrap_or(i64::MAX),
            number_bits: digits_to_bits(self.get(Limit::WrittenDigits)),
        }
    }
}

/// The bits that hold `digits` decimal digits: ⌈digits·log2 10⌉.
pub(crate) fn digits_to_bits(digits: u32) -> u64 {
    (u64::from(digits) * 3_321_928_094_887).div_ceil(1_000_000_000_000)
}

/// The decimal digits of a number of `bits` bits: ⌈bits·log10 2⌉.
pub(crate) fn bits_to_digits(bits: u64) -> u64 {
    u64::try_from((u128::from(bits) * 301_029_995_664).div_ceil(1_000_000_000_000))
        .unwrap_or(u64::MAX)
}

/// The whole decimal digits that `bits` bits always hold: ⌊bits·log10 2⌋. For a limit set in
/// digits, this gives back the digits.
pub(crate) fn bits_to_digits_floor(bits: u64) -> u64 {
    u64::try_from(u128::from(bits) * 301_029_995_663 / 1_000_000_000_000).unwrap_or(u64::MAX)
}

/// A value to suggest for a limit that a statement went past: `needed` rounded up to two
/// significant digits, or twice the current value when the need is not known; `None` past
/// the top of the limit's range.
pub(crate) fn suggestion(limit: Limit, current: u32, needed: Option<u64>) -> Option<u64> {
    // Rounded up to two significant digits.
    let round = |n: u64| {
        let mut scale = 1;
        while n / scale >= 100 {
            scale *= 10;
        }
        n.div_ceil(scale) * scale
    };
    let want = round(needed.unwrap_or(u64::from(current) * 2));
    let want = want.max(u64::from(current) + 1);
    let top = limit.range().1;
    if u64::from(current) >= top || (needed.is_some() && want > top) {
        None
    } else {
        Some(want.min(top))
    }
}

/// The value of `polar` as `:config` writes it.
pub(crate) fn polar_word(p: Polar) -> &'static str {
    match p {
        Polar::Off => "off",
        Polar::Angle => "angle",
        Polar::Exp => "exp",
    }
}

fn on_off(on: bool) -> String {
    if on { "on" } else { "off" }.to_owned()
}

/// A base as `:config` writes it: `dec`, `hex`, `oct`, `bin`, or the number.
pub(crate) fn base_word(b: u8) -> String {
    match b {
        10 => "dec".to_owned(),
        16 => "hex".to_owned(),
        8 => "oct".to_owned(),
        2 => "bin".to_owned(),
        n => n.to_string(),
    }
}

impl Setting {
    /// The full name and the value as `:config` lists them (spec §3.9):
    /// `display.precision 5`, `display.base hex`.
    pub(crate) fn parts(self) -> (&'static str, String) {
        match self {
            Setting::Precision(p) => ("display.precision", p.to_string()),
            Setting::Format(Display::Decimal) => ("display.format", "decimal".to_owned()),
            Setting::Format(Display::Fraction) => ("display.format", "fraction".to_owned()),
            Setting::Exponent(Exponent::E) => ("display.exponent", "e".to_owned()),
            Setting::Exponent(Exponent::Power) => ("display.exponent", "power".to_owned()),
            Setting::Polar(p) => ("display.polar", polar_word(p).to_owned()),
            Setting::Base(b) => ("display.base", base_word(b)),
            Setting::Units(UnitDisplay::Written) => ("display.units", "written".to_owned()),
            Setting::Units(UnitDisplay::Best) => ("display.units", "best".to_owned()),
            Setting::Units(UnitDisplay::Base) => ("display.units", "base".to_owned()),
            Setting::Complex(on) => ("compute.complex", on_off(on)),
            Setting::Compare(Compare::Tolerant) => ("compute.compare", "tolerant".to_owned()),
            Setting::Compare(Compare::Strict) => ("compute.compare", "strict".to_owned()),
            Setting::CompareDigits(n) => ("compute.compare_digits", n.to_string()),
            Setting::Limit(l, n) => (l.name(), n.to_string()),
            Setting::Seed(s) => (
                "session.seed",
                s.map_or_else(|| "random".to_owned(), |s| s.to_string()),
            ),
            Setting::ShowInputs(on) => ("session.show_inputs", on_off(on)),
            Setting::Timing(on) => ("session.timing", on_off(on)),
        }
    }
}

/// The value of the setting with full name `name` in `c`, as `:config` lists it (spec §3.9):
/// a number, or a word in quotes (`"on"`, `"hex"`, `"random"`).
pub(crate) fn value(c: &crate::Config, name: &str) -> String {
    let word = |w: &str| format!("\"{w}\"");
    match name {
        "display.precision" => c.precision.to_string(),
        "display.format" => word(match c.display {
            Display::Decimal => "decimal",
            Display::Fraction => "fraction",
        }),
        "display.exponent" => word(match c.exponent {
            Exponent::E => "e",
            Exponent::Power => "power",
        }),
        "display.polar" => word(polar_word(c.polar)),
        "display.base" => match base_word(c.base) {
            n if n.starts_with(|ch: char| ch.is_ascii_digit()) => n,
            w => word(&w),
        },
        "display.units" => word(match c.units {
            UnitDisplay::Written => "written",
            UnitDisplay::Best => "best",
            UnitDisplay::Base => "base",
        }),
        "compute.complex" => word(&on_off(c.complex)),
        "compute.compare" => word(match c.compare {
            Compare::Tolerant => "tolerant",
            Compare::Strict => "strict",
        }),
        "compute.compare_digits" => c.compare_digits.to_string(),
        "session.show_inputs" => word(&on_off(c.show_inputs)),
        "session.timing" => word(&on_off(c.timing)),
        name if name.starts_with("limits.") => {
            Limit::named(name).map_or_else(String::new, |l| c.limits.get(l).to_string())
        }
        _ => c.seed.map_or_else(|| word("random"), |s| s.to_string()),
    }
}

/// Copies the setting with full name `name` from one configuration to another.
pub(crate) fn copy(to: &mut crate::Config, from: &crate::Config, name: &str) {
    match name {
        "display.precision" => to.precision = from.precision,
        "display.format" => to.display = from.display,
        "display.exponent" => to.exponent = from.exponent,
        "display.polar" => to.polar = from.polar,
        "display.base" => to.base = from.base,
        "display.units" => to.units = from.units,
        "compute.complex" => to.complex = from.complex,
        "compute.compare" => to.compare = from.compare,
        "compute.compare_digits" => to.compare_digits = from.compare_digits,
        "session.seed" => to.seed = from.seed,
        "session.show_inputs" => to.show_inputs = from.show_inputs,
        "session.timing" => to.timing = from.timing,
        name => {
            if let Some(l) = Limit::named(name) {
                to.limits.set(l, from.limits.get(l));
            }
        }
    }
}

/// Where the value of a setting came from (spec §3.9).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Source {
    /// Not set: the session's starting value.
    #[default]
    Default,
    /// A command-line option.
    Option,
    /// The front end's config file, for a front-end setting.
    ConfigFile,
    /// A statement of a file: the RC file, a script or a loaded file, with its name in
    /// diagnostics (`rc`, a path) and the line, from 1.
    File { name: String, line: usize },
    /// A statement typed in the REPL or given in one-shot mode.
    Session,
}

impl std::fmt::Display for Source {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Source::Default => f.write_str("default"),
            Source::Option => f.write_str("option"),
            Source::ConfigFile => f.write_str("config file"),
            Source::File { name, line } => write!(f, "{name}:{line}"),
            Source::Session => f.write_str("session"),
        }
    }
}

/// One setting as `:config` shows it (spec §3.9).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingEntry {
    pub info: SettingInfo,
    pub value: String,
    pub default: String,
    pub source: Source,
}
