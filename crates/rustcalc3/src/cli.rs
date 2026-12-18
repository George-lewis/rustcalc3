//! Command-line options (spec §5.1, §5.2).

use clap::{Parser, ValueEnum};
use std::path::PathBuf;

const AFTER_HELP: &str = "\
Modes:
  rustcalc3 EXPRESSION...   one-shot: run one statement
  rustcalc3 -f FILE         script: run each statement of FILE (- for stdin)
  rustcalc3                 interactive, or script mode if stdin is not a terminal
  One-shot and script mode show each statement with its result when stdout is a terminal,
  and only the value otherwise, without ≈: rustcalc3 '2/3' | cat prints 0.6666666667.

Quoting:
  Shells give special meaning to * ! $ # ( ) { } ; and '. Put the expression in single
  quotes: rustcalc3 '2 * (3 + 4)'. A radix literal such as 16'ff contains ', so inside
  single quotes write 16'\\''ff, or use the prefixes 0x, 0o and 0b instead.
  An expression may start with a negative number (rustcalc3 -5 + 1); for anything else
  that starts with -, put -- first: rustcalc3 -- '-pi'.

Files:
  RC file   $XDG_CONFIG_HOME/rustcalc3/rc (or RUSTCALC3_RC, or --rc)
  Config    $XDG_CONFIG_HOME/rustcalc3/config.toml (theme = \"NAME\")
  Themes    $XDG_CONFIG_HOME/rustcalc3/themes/NAME.toml
  History   $XDG_STATE_HOME/rustcalc3/history

Themes:
  Built in: default, mono, catppuccin-latte, catppuccin-frappe, catppuccin-macchiato,
  catppuccin-mocha. rustcalc3 --dump-theme > themes/mine.toml starts your own.";

/// What `--init` does with files that exist (spec §5.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub(crate) enum InitArg {
    /// Write only the files that are missing.
    Missing,
    /// Replace the files, keeping each old one as NAME.bak.
    Overwrite,
}

/// When to use colour (spec §5.7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub(crate) enum ColorWhen {
    Auto,
    Always,
    Never,
}

/// How to show exact fractions (spec §3.2.1, setting `display`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub(crate) enum DisplayArg {
    Decimal,
    Fraction,
}

/// How the exponent of decimal scientific notation is written (spec §3.2.1, setting
/// `exponent`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub(crate) enum ExponentArg {
    E,
    Power,
}

/// How complex numbers are shown (spec §3.10.4, setting `polar`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub(crate) enum PolarArg {
    Off,
    Angle,
    Exp,
}

/// The default display unit (spec §7.5.2, setting `units`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub(crate) enum UnitsArg {
    Written,
    Best,
    Base,
}

/// What happens when a decision cannot be made (spec §3.1.3, setting `compare`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub(crate) enum CompareArg {
    Tolerant,
    Strict,
}

/// A value for `--base`: `dec`, `hex`, `oct`, `bin`, or a radix 2-36 (spec §3.2.3).
fn parse_base(text: &str) -> Result<String, String> {
    let word = text.to_ascii_lowercase();
    if matches!(word.as_str(), "dec" | "hex" | "oct" | "bin")
        || word.parse::<u8>().is_ok_and(|n| (2..=36).contains(&n))
    {
        Ok(word)
    } else {
        Err("expected dec, hex, oct, bin or a number from 2 to 36".to_owned())
    }
}

/// When to echo each statement in one-shot and script mode (spec §5.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub(crate) enum EchoWhen {
    Auto,
    Always,
    Never,
}

impl Args {
    /// The settings given as options, as `:set` commands. They run before and after the RC
    /// file, so that options win over it (spec §5.2).
    pub(crate) fn settings(&self) -> Vec<String> {
        let mut settings = Vec::new();
        if let Some(p) = self.precision {
            settings.push(format!(":set precision {p}"));
        }
        if let Some(d) = self.display {
            let mode = match d {
                DisplayArg::Decimal => "decimal",
                DisplayArg::Fraction => "fraction",
            };
            settings.push(format!(":set display {mode}"));
        }
        if let Some(e) = self.exponent {
            let mode = match e {
                ExponentArg::E => "e",
                ExponentArg::Power => "power",
            };
            settings.push(format!(":set exponent {mode}"));
        }
        if let Some(p) = self.polar {
            let mode = match p {
                PolarArg::Off => "off",
                PolarArg::Angle => "angle",
                PolarArg::Exp => "exp",
            };
            settings.push(format!(":set polar {mode}"));
        }
        if let Some(base) = &self.base {
            settings.push(format!(":set base {base}"));
        }
        if let Some(u) = self.units {
            let mode = match u {
                UnitsArg::Written => "written",
                UnitsArg::Best => "best",
                UnitsArg::Base => "base",
            };
            settings.push(format!(":set units {mode}"));
        }
        if self.complex {
            settings.push(":set complex on".to_owned());
        }
        match (self.compare, self.strict) {
            (Some(CompareArg::Strict), _) | (None, true) => {
                settings.push(":set compare strict".to_owned());
            }
            (Some(CompareArg::Tolerant), _) => settings.push(":set compare tolerant".to_owned()),
            (None, false) => {}
        }
        if let Some(n) = self.compare_digits {
            settings.push(format!(":set compare_digits {n}"));
        }
        if let Some(n) = self.exact_bits {
            settings.push(format!(":set exact_bits {n}"));
        }
        if let Some(n) = self.max_depth {
            settings.push(format!(":set max_depth {n}"));
        }
        if let Some(seed) = self.seed {
            settings.push(format!(":set seed {seed}"));
        }
        settings
    }

    /// Whether to echo, after `--no-echo` and, for `auto`, whether stdout is a terminal.
    pub(crate) fn echo(&self, stdout_is_terminal: bool) -> bool {
        if self.no_echo {
            return false;
        }
        match self.echo {
            EchoWhen::Auto => stdout_is_terminal,
            EchoWhen::Always => true,
            EchoWhen::Never => false,
        }
    }
}

/// A calculator with exact numbers, units and user functions.
#[derive(Debug, Parser)]
#[command(
    name = "rustcalc3",
    version,
    after_help = AFTER_HELP,
    allow_negative_numbers = true
)]
#[allow(clippy::struct_excessive_bools, reason = "one field per flag")]
pub(crate) struct Args {
    /// Script mode, reading FILE (- means stdin)
    #[arg(
        short = 'f',
        long = "file",
        value_name = "FILE",
        conflicts_with = "expression"
    )]
    pub file: Option<PathBuf>,

    /// Use FILE as the RC file
    #[arg(long, value_name = "FILE")]
    pub rc: Option<PathBuf>,

    /// Do not run any RC file
    #[arg(long)]
    pub no_rc: bool,

    /// Significant digits in results, 1-1000
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u16).range(1..=1000))]
    pub precision: Option<u16>,

    /// Show exact fractions as decimals or as p/q
    #[arg(long, value_enum, value_name = "MODE")]
    pub display: Option<DisplayArg>,

    /// Write scientific notation as 1.2e5 or 1.2×10⁵
    #[arg(long, value_enum, value_name = "MODE")]
    pub exponent: Option<ExponentArg>,

    /// Show complex numbers as 3 + 4i (off), 5∠53.13° (angle) or 5 e^(0.93i) (exp)
    #[arg(long, value_enum, value_name = "MODE")]
    pub polar: Option<PolarArg>,

    /// Default output base: dec, hex, oct, bin or 2-36
    #[arg(long, value_name = "BASE", value_parser = parse_base)]
    pub base: Option<String>,

    /// Default display unit of quantities
    #[arg(long, value_enum, value_name = "MODE")]
    pub units: Option<UnitsArg>,

    /// Give complex results where a real function has no real one: sqrt(-4) = 2i
    #[arg(long)]
    pub complex: bool,

    /// What to do when a comparison cannot be decided
    #[arg(long, value_enum, value_name = "MODE", overrides_with = "strict")]
    pub compare: Option<CompareArg>,

    /// The same as --compare strict
    #[arg(long, overrides_with = "compare")]
    pub strict: bool,

    /// Digits computed before a comparison counts as undecided, 10-10000
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u32).range(10..=10_000))]
    pub compare_digits: Option<u32>,

    /// Size limit for exact numbers, in bits, 1024-16777216
    #[arg(
        long,
        value_name = "N",
        value_parser = clap::value_parser!(u32).range(1024..=16_777_216)
    )]
    pub exact_bits: Option<u32>,

    /// Limit for nested function calls, 1-10000
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u32).range(1..=10_000))]
    pub max_depth: Option<u32>,

    /// Seed the random number generator
    #[arg(long, value_name = "N")]
    pub seed: Option<u64>,

    /// Use colour: auto, always or never
    #[arg(long, value_enum, value_name = "WHEN", default_value_t = ColorWhen::Auto)]
    pub color: ColorWhen,

    /// Colour theme: a built-in name, a name from the themes folder, or a file path
    #[arg(long, value_name = "NAME")]
    pub theme: Option<String>,

    /// Print a theme file (default: the default theme) to start your own, and exit
    #[arg(
        long,
        value_name = "NAME",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "default"
    )]
    pub dump_theme: Option<String>,

    /// Write the RC file and the config file from their templates, and exit; existing files
    /// are kept, or with --init=overwrite replaced (the old one kept as NAME.bak)
    #[arg(
        long,
        value_enum,
        value_name = "MODE",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "missing"
    )]
    pub init: Option<InitArg>,

    /// Show each statement with its result: auto (if stdout is a terminal), always or never;
    /// --echo alone means always
    #[arg(
        long,
        value_enum,
        value_name = "WHEN",
        default_value_t = EchoWhen::Auto,
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "always",
        overrides_with = "no_echo"
    )]
    pub echo: EchoWhen,

    /// The same as --echo=never: print only plain values
    #[arg(long, overrides_with = "echo")]
    pub no_echo: bool,

    /// A statement to run (one-shot mode); several arguments are joined with spaces
    #[arg(value_name = "EXPRESSION", trailing_var_arg = true)]
    pub expression: Vec<String>,
}
