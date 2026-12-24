//! Command-line options (spec §5.1, §5.2).

use lexopt::Arg;
use std::ffi::OsString;
use std::path::PathBuf;

const HELP: &str = "\
A calculator with exact numbers, units and user functions

Usage: rustcalc3 [OPTIONS] [EXPRESSION]...

Arguments:
  [EXPRESSION]...        A statement to run (one-shot mode); several arguments are
                         joined with spaces

Options:
  -f, --file <FILE>      Script mode, reading FILE (- means stdin)
      --rc <FILE>        Use FILE as the RC file
      --no-rc            Do not run any RC file
      --precision <N>    Significant digits in results, 1-1000
      --display <MODE>   Show exact fractions as decimals or as p/q
                         [possible values: decimal, fraction]
      --exponent <MODE>  Write scientific notation as 1.2e5 or 1.2×10⁵
                         [possible values: e, power]
      --polar <MODE>     Show complex numbers as 3 + 4i (off), 5∠53.13° (angle) or
                         5 e^(0.93i) (exp) [possible values: off, angle, exp]
      --base <BASE>      Default output base: dec, hex, oct, bin or 2-36
      --units <MODE>     Default display unit of quantities
                         [possible values: written, best, base]
      --complex          Give complex results where a real function has no real
                         one: sqrt(-4) = 2i
      --compare <MODE>   What to do when a comparison cannot be decided
                         [possible values: tolerant, strict]
      --strict           The same as --compare strict
      --compare-digits <N>
                         Digits computed before a comparison counts as undecided,
                         10-10000
      --exact-bits <N>   Size limit for exact numbers, in bits, 1024-16777216
      --max-depth <N>    Limit for nested function calls, 1-10000
      --seed <N>         Seed the random number generator
      --time             Show how long each statement took, on stderr
      --color <WHEN>     Use colour: auto (default), always or never
      --theme <NAME>     Colour theme: a built-in name, a name from the themes
                         folder, or a file path
      --dump-theme[=<NAME>]
                         Print a theme file (default: the default theme) to start
                         your own, and exit
      --init[=<MODE>]    Write the RC file and the config file from their
                         templates, and exit; existing files are kept (missing,
                         the default), or replaced with the old one kept as
                         NAME.bak (overwrite)
      --echo[=<WHEN>]    Show each statement with its result: auto (default: if
                         stdout is a terminal), always or never; --echo alone
                         means always
      --no-echo          The same as --echo=never: print only plain values
  -h, --help             Print help
  -V, --version          Print version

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
  catppuccin-mocha. rustcalc3 --dump-theme > themes/mine.toml starts your own.
";

/// What `--init` does with files that exist (spec §5.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InitArg {
    /// Write only the files that are missing.
    Missing,
    /// Replace the files, keeping each old one as NAME.bak.
    Overwrite,
}

/// When to use colour (spec §5.7).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ColorWhen {
    #[default]
    Auto,
    Always,
    Never,
}

/// How to show exact fractions (spec §3.2.1, setting `display`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DisplayArg {
    Decimal,
    Fraction,
}

/// How the exponent of decimal scientific notation is written (spec §3.2.1, setting
/// `exponent`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ExponentArg {
    E,
    Power,
}

/// How complex numbers are shown (spec §3.10.4, setting `polar`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PolarArg {
    Off,
    Angle,
    Exp,
}

/// The default display unit (spec §7.5.2, setting `units`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UnitsArg {
    Written,
    Best,
    Base,
}

/// What happens when a decision cannot be made (spec §3.1.3, setting `compare`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum EchoWhen {
    #[default]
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
        if self.time {
            settings.push(":set timing on".to_owned());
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

/// The options, in the order of `HELP`.
#[derive(Debug, Default)]
#[allow(clippy::struct_excessive_bools, reason = "one field per flag")]
pub(crate) struct Args {
    pub file: Option<PathBuf>,
    pub rc: Option<PathBuf>,
    pub no_rc: bool,
    pub precision: Option<u16>,
    pub display: Option<DisplayArg>,
    pub exponent: Option<ExponentArg>,
    pub polar: Option<PolarArg>,
    pub base: Option<String>,
    pub units: Option<UnitsArg>,
    pub complex: bool,
    pub compare: Option<CompareArg>,
    pub strict: bool,
    pub compare_digits: Option<u32>,
    pub exact_bits: Option<u32>,
    pub max_depth: Option<u32>,
    pub seed: Option<u64>,
    pub time: bool,
    pub color: ColorWhen,
    pub theme: Option<String>,
    pub dump_theme: Option<String>,
    pub init: Option<InitArg>,
    pub echo: EchoWhen,
    pub no_echo: bool,
    /// The statement of one-shot mode, one word per argument.
    pub expression: Vec<String>,
}

/// What the command line asks for.
#[derive(Debug)]
pub(crate) enum Command {
    Run(Box<Args>),
    Help,
    Version,
}

/// Every long option, for "a similar argument exists".
const LONG: &[&str] = &[
    "file",
    "rc",
    "no-rc",
    "precision",
    "display",
    "exponent",
    "polar",
    "base",
    "units",
    "complex",
    "compare",
    "strict",
    "compare-digits",
    "exact-bits",
    "max-depth",
    "seed",
    "time",
    "color",
    "theme",
    "dump-theme",
    "init",
    "echo",
    "no-echo",
    "help",
    "version",
];

impl Args {
    /// The options of this process. Prints help or the version and exits 0, or prints a usage
    /// error and exits 2 (spec §5.1).
    pub(crate) fn parse() -> Self {
        match parse(std::env::args_os().skip(1)) {
            Ok(Command::Run(args)) => *args,
            Ok(Command::Help) => {
                print!("{HELP}");
                std::process::exit(0);
            }
            Ok(Command::Version) => {
                println!("rustcalc3 {}", env!("CARGO_PKG_VERSION"));
                std::process::exit(0);
            }
            Err(message) => {
                eprintln!("error: {message}\n\nFor more information, try '--help'.");
                std::process::exit(2);
            }
        }
    }
}

/// Parses the arguments after the program name. The first argument that is not an option,
/// and everything after it, is the expression; so is everything after `--`. An argument
/// that is a negative number, such as `-5` or `-2.5e3`, starts the expression.
pub(crate) fn parse(arguments: impl IntoIterator<Item = OsString>) -> Result<Command, String> {
    let mut p = lexopt::Parser::from_args(arguments);
    let mut a = Args::default();
    // Options given so far, by name: each may be given once, but `--compare` and `--strict`,
    // and `--echo` and `--no-echo`, override each other, the last one winning.
    let mut seen: Vec<&'static str> = Vec::new();
    loop {
        if let Some(raw) = p.try_raw_args()
            && raw
                .peek()
                .and_then(|arg| arg.to_str())
                .is_some_and(negative_number)
        {
            a.expression = rest(raw.as_slice())?;
            break;
        }
        let Some(arg) = p.next().map_err(|e| lexopt_message(&e))? else {
            break;
        };
        let name: &'static str = match arg {
            Arg::Value(first) => {
                let mut words = vec![text(first)?];
                words.extend(rest(
                    p.raw_args().map_err(|e| lexopt_message(&e))?.as_slice(),
                )?);
                a.expression = words;
                break;
            }
            Arg::Short('h') => return Ok(Command::Help),
            Arg::Short('V') => return Ok(Command::Version),
            Arg::Long("help") => return no_value(&mut p, "help", Command::Help),
            Arg::Long("version") => return no_value(&mut p, "version", Command::Version),
            Arg::Short('f') | Arg::Long("file") => "file",
            Arg::Long(long) => match LONG.iter().find(|&&n| n == long) {
                Some(&n) => n,
                None => return Err(unexpected(&format!("--{long}"), similar(long))),
            },
            Arg::Short(c) => return Err(unexpected(&format!("-{c}"), None)),
        };
        if seen.contains(&name) {
            return Err(format!(
                "the argument '{}' cannot be used multiple times{USAGE}",
                label(name)
            ));
        }
        seen.push(name);
        let overridden = match name {
            "compare" => Some("strict"),
            "strict" => Some("compare"),
            "echo" => Some("no-echo"),
            "no-echo" => Some("echo"),
            _ => None,
        };
        if let Some(other) = overridden {
            seen.retain(|&n| n != other);
        }
        set(&mut a, &mut p, name)?;
    }
    if a.file.is_some() && !a.expression.is_empty() {
        return Err(format!(
            "the argument '{}' cannot be used with '[EXPRESSION]...'{USAGE}",
            label("file")
        ));
    }
    Ok(Command::Run(Box::new(a)))
}

/// Reads the value of option `name`, if it has one, into `a`.
/// The values of each option that takes one of a few words.
const DISPLAY: &[(&str, DisplayArg)] = &[
    ("decimal", DisplayArg::Decimal),
    ("fraction", DisplayArg::Fraction),
];
const EXPONENT: &[(&str, ExponentArg)] = &[("e", ExponentArg::E), ("power", ExponentArg::Power)];
const POLAR: &[(&str, PolarArg)] = &[
    ("off", PolarArg::Off),
    ("angle", PolarArg::Angle),
    ("exp", PolarArg::Exp),
];
const UNITS: &[(&str, UnitsArg)] = &[
    ("written", UnitsArg::Written),
    ("best", UnitsArg::Best),
    ("base", UnitsArg::Base),
];
const COMPARE: &[(&str, CompareArg)] = &[
    ("tolerant", CompareArg::Tolerant),
    ("strict", CompareArg::Strict),
];
const COLOR: &[(&str, ColorWhen)] = &[
    ("auto", ColorWhen::Auto),
    ("always", ColorWhen::Always),
    ("never", ColorWhen::Never),
];
const INIT: &[(&str, InitArg)] = &[
    ("missing", InitArg::Missing),
    ("overwrite", InitArg::Overwrite),
];
const ECHO: &[(&str, EchoWhen)] = &[
    ("auto", EchoWhen::Auto),
    ("always", EchoWhen::Always),
    ("never", EchoWhen::Never),
];

/// Reads the value of option `name`, if it has one, into `a`.
fn set(a: &mut Args, p: &mut lexopt::Parser, name: &'static str) -> Result<(), String> {
    let word = |p: &mut lexopt::Parser| value(p, name).and_then(text);
    match name {
        "file" => a.file = Some(PathBuf::from(value(p, name)?)),
        "rc" => a.rc = Some(PathBuf::from(value(p, name)?)),
        "no-rc" => a.no_rc = true,
        "precision" => a.precision = Some(number(name, &word(p)?, 1, 1000)?),
        "display" => a.display = Some(choice(name, &word(p)?, DISPLAY)?),
        "exponent" => a.exponent = Some(choice(name, &word(p)?, EXPONENT)?),
        "polar" => a.polar = Some(choice(name, &word(p)?, POLAR)?),
        "base" => {
            let v = word(p)?;
            a.base = Some(parse_base(&v).map_err(|e| invalid(name, &v, &e))?);
        }
        "units" => a.units = Some(choice(name, &word(p)?, UNITS)?),
        "complex" => a.complex = true,
        "time" => a.time = true,
        "compare" => {
            a.compare = Some(choice(name, &word(p)?, COMPARE)?);
            a.strict = false;
        }
        "strict" => {
            a.strict = true;
            a.compare = None;
        }
        "compare-digits" => a.compare_digits = Some(number(name, &word(p)?, 10, 10_000)?),
        "exact-bits" => a.exact_bits = Some(number(name, &word(p)?, 1024, 16_777_216)?),
        "max-depth" => a.max_depth = Some(number(name, &word(p)?, 1, 10_000)?),
        "seed" => a.seed = Some(number(name, &word(p)?, 0, u64::MAX)?),
        "color" => a.color = choice(name, &word(p)?, COLOR)?,
        "theme" => a.theme = Some(word(p)?),
        "dump-theme" => {
            a.dump_theme = Some(match p.optional_value() {
                Some(v) => text(v)?,
                None => "default".to_owned(),
            });
        }
        "init" => {
            a.init = Some(choice(
                name,
                &optional_text(p, name, "missing", INIT)?,
                INIT,
            )?);
        }
        "echo" => {
            a.echo = choice(name, &optional_text(p, name, "always", ECHO)?, ECHO)?;
            a.no_echo = false;
        }
        "no-echo" => {
            a.no_echo = true;
            a.echo = EchoWhen::Auto;
        }
        _ => {}
    }
    Ok(())
}

/// How an option is shown in messages, as in `HELP`.
fn label(name: &str) -> String {
    match name {
        "file" => "--file <FILE>".to_owned(),
        "rc" => "--rc <FILE>".to_owned(),
        "base" => "--base <BASE>".to_owned(),
        "theme" => "--theme <NAME>".to_owned(),
        "dump-theme" => "--dump-theme[=<NAME>]".to_owned(),
        "init" => "--init[=<MODE>]".to_owned(),
        "echo" => "--echo[=<WHEN>]".to_owned(),
        "color" => "--color <WHEN>".to_owned(),
        "precision" | "compare-digits" | "exact-bits" | "max-depth" | "seed" => {
            format!("--{name} <N>")
        }
        "display" | "exponent" | "polar" | "units" | "compare" => format!("--{name} <MODE>"),
        _ => format!("--{name}"),
    }
}

/// The value after an option that needs one: `--opt value`, `--opt=value` or `-fvalue`. A
/// next argument that looks like an option, other than `-` or a negative number, is not taken.
fn value(p: &mut lexopt::Parser, name: &str) -> Result<OsString, String> {
    let missing = || {
        format!(
            "a value is required for '{}' but none was supplied",
            label(name)
        )
    };
    if let Some(v) = p.optional_value() {
        return Ok(v);
    }
    let raw = p.try_raw_args().ok_or_else(missing)?;
    let takes = |arg: &std::ffi::OsStr| {
        let s = arg.to_string_lossy();
        !s.starts_with('-') || s == "-" || negative_number(&s)
    };
    let mut raw = raw;
    raw.next_if(takes).ok_or_else(missing)
}

/// An optional value, which must follow `=`; `default` without one.
fn optional_text<T>(
    p: &mut lexopt::Parser,
    name: &str,
    default: &str,
    choices: &[(&str, T)],
) -> Result<String, String> {
    match p.optional_value() {
        None => Ok(default.to_owned()),
        Some(v) if v.is_empty() => Err(format!(
            "a value is required for '{}' but none was supplied\n  [possible values: {}]",
            label(name),
            words(choices)
        )),
        Some(v) => text(v),
    }
}

/// `--help` and `--version` take no value: `--help=x` is an error.
fn no_value(p: &mut lexopt::Parser, name: &str, command: Command) -> Result<Command, String> {
    match p.optional_value() {
        None => Ok(command),
        Some(v) => Err(format!(
            "unexpected value '{}' for '--{name}' found; no more were expected{USAGE}",
            v.to_string_lossy()
        )),
    }
}

fn choice<T: Copy>(name: &str, value: &str, choices: &[(&str, T)]) -> Result<T, String> {
    let found = choices.iter().find(|(word, _)| *word == value);
    found.map(|&(_, v)| v).ok_or_else(|| {
        let lower = value.to_ascii_lowercase();
        let near = choices
            .iter()
            .map(|(word, _)| (distance(&lower, word), *word))
            .filter(|&(d, word)| d <= 2.min(word.len() - 1))
            .min_by_key(|&(d, _)| d);
        let tip = near.map_or_else(String::new, |(_, word)| {
            format!("\n\n  tip: a similar value exists: '{word}'")
        });
        format!(
            "invalid value '{value}' for '{}'\n  [possible values: {}]{tip}",
            label(name),
            words(choices)
        )
    })
}

fn words<T>(choices: &[(&str, T)]) -> String {
    choices
        .iter()
        .map(|(word, _)| *word)
        .collect::<Vec<_>>()
        .join(", ")
}

fn number<T>(name: &str, value: &str, low: T, high: T) -> Result<T, String>
where
    T: std::str::FromStr + PartialOrd + std::fmt::Display + Copy,
    T::Err: std::fmt::Display,
{
    // `_` separates digits, as in a number (spec §2.2): `--exact-bits 1_000_000`.
    let digits = rustcalc3_core::text::without_separators(value);
    let n: T = digits
        .as_deref()
        .unwrap_or(value)
        .parse()
        .map_err(|e: T::Err| invalid(name, value, &e.to_string()))?;
    if n < low || n > high {
        return Err(invalid(
            name,
            value,
            &format!("{n} is not in {low}..={high}"),
        ));
    }
    Ok(n)
}

fn invalid(name: &str, value: &str, why: &str) -> String {
    format!("invalid value '{value}' for '{}': {why}", label(name))
}

fn unexpected(arg: &str, similar: Option<&str>) -> String {
    let tip = similar.map_or_else(String::new, |s| {
        format!("  tip: a similar argument exists: '--{s}'\n")
    });
    format!(
        "unexpected argument '{arg}' found\n\n{tip}  tip: to pass '{arg}' as a value, use '-- {arg}'{USAGE}"
    )
}

/// Ends the messages about which arguments were given.
const USAGE: &str = "\n\nUsage: rustcalc3 [OPTIONS] [EXPRESSION]...";

/// The long option closest to a misspelt one, if any is close.
fn similar(long: &str) -> Option<&'static str> {
    LONG.iter()
        .map(|&n| (distance(long, n), n))
        .filter(|&(d, n)| d <= 2.max(n.len() / 4) && d < n.len())
        .min_by_key(|&(d, _)| d)
        .map(|(_, n)| n)
}

/// Levenshtein distance, in characters.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, &cb) in b.iter().enumerate() {
            let next = (diagonal + usize::from(ca != cb))
                .min(row[j] + 1)
                .min(row[j + 1] + 1);
            diagonal = row[j + 1];
            row[j + 1] = next;
        }
    }
    row[b.len()]
}

/// `-5`, `-2.5`, `-1e3`: digits, at most one `.` and at most one `e` (as clap allows).
fn negative_number(arg: &str) -> bool {
    let Some(number) = arg.strip_prefix('-') else {
        return false;
    };
    let (mut dot, mut e) = (false, None);
    for (i, c) in number.bytes().enumerate() {
        match c {
            b'0'..=b'9' => {}
            b'.' if !dot && e.is_none() && i != 0 => dot = true,
            b'e' if e.is_none() && i != 0 => e = Some(i),
            _ => return false,
        }
    }
    !number.is_empty() && e != Some(number.len() - 1)
}

fn rest(raw: &[OsString]) -> Result<Vec<String>, String> {
    raw.iter().cloned().map(text).collect()
}

fn text(arg: OsString) -> Result<String, String> {
    arg.into_string()
        .map_err(|arg| format!("invalid UTF-8 was detected in '{}'", arg.to_string_lossy()))
}

fn lexopt_message(e: &lexopt::Error) -> String {
    match e {
        lexopt::Error::UnexpectedValue { option, value } => format!(
            "unexpected value '{}' for '{option}' found; no more were expected{USAGE}",
            value.to_string_lossy()
        ),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::{Args, Command, EchoWhen, HELP, LONG, parse};

    fn run(arguments: &[&str]) -> Result<Args, String> {
        match parse(arguments.iter().map(Into::into))? {
            Command::Run(args) => Ok(*args),
            other => Err(format!("{other:?}")),
        }
    }

    #[test]
    fn help_lists_every_option() {
        for long in LONG {
            assert!(HELP.contains(&format!("--{long}")), "--{long}");
        }
        assert!(HELP.lines().all(|line| line.chars().count() <= 90));
    }

    /// The expression starts at the first argument that is not an option, or at a negative
    /// number; after it, nothing is an option (spec §5.1).
    #[test]
    fn expression_takes_the_rest() {
        let a = run(&["--no-rc", "-5e3", "+", "1"]).unwrap();
        assert_eq!(a.expression, ["-5e3", "+", "1"]);
        let a = run(&["2", "--strict", "--", "x"]).unwrap();
        assert!(!a.strict);
        assert_eq!(a.expression, ["2", "--strict", "--", "x"]);
        assert_eq!(run(&["--", "-pi"]).unwrap().expression, ["-pi"]);
        assert!(run(&["-.5"]).is_err());
        assert!(run(&["-0x10"]).is_err());
        assert!(
            run(&["-f", "x", "1"])
                .unwrap_err()
                .contains("cannot be used with")
        );
    }

    /// `--echo`, `--init` and `--dump-theme` take a value only after `=`; the last of
    /// `--echo` and `--no-echo`, or `--compare` and `--strict`, wins; others are given once.
    #[test]
    fn values_and_overrides() {
        let a = run(&["--echo", "2+2"]).unwrap();
        assert_eq!(
            (a.echo, a.expression),
            (EchoWhen::Always, vec!["2+2".to_owned()])
        );
        assert_eq!(run(&["--echo=never"]).unwrap().echo, EchoWhen::Never);
        assert!(run(&["--echo="]).is_err());
        assert_eq!(
            run(&["--dump-theme", "mono"])
                .unwrap()
                .dump_theme
                .as_deref(),
            Some("default")
        );
        assert_eq!(
            run(&["--dump-theme=mono"]).unwrap().dump_theme.as_deref(),
            Some("mono")
        );
        let a = run(&["--compare", "strict", "--strict", "--compare", "tolerant"]).unwrap();
        assert!(!a.strict && a.settings().contains(&":set compare tolerant".to_owned()));
        assert!(run(&["--no-echo", "--echo"]).unwrap().echo(false));
        assert!(
            run(&["--strict", "--strict"])
                .unwrap_err()
                .contains("multiple times")
        );
        assert_eq!(run(&["-ffoo"]).unwrap().file.unwrap().to_str(), Some("foo"));
        assert!(
            run(&["--rc", "--no-rc"])
                .unwrap_err()
                .contains("a value is required")
        );
        assert_eq!(
            run(&["--seed", "18446744073709551615"]).unwrap().seed,
            Some(u64::MAX)
        );
        // `_` separates digits, as in a number.
        assert_eq!(
            run(&["--exact-bits", "1_000_000"]).unwrap().exact_bits,
            Some(1_000_000)
        );
        let e = run(&["--exact-bits", "1__000"]).unwrap_err();
        assert!(e.contains("invalid value '1__000'"), "{e}");
    }

    #[test]
    fn errors_explain() {
        let e = run(&["--precision", "0"]).unwrap_err();
        assert!(e.contains("0 is not in 1..=1000"), "{e}");
        let e = run(&["--display", "Decimal"]).unwrap_err();
        assert!(e.contains("a similar value exists: 'decimal'"), "{e}");
        let e = run(&["--precison"]).unwrap_err();
        assert!(
            e.contains("a similar argument exists: '--precision'"),
            "{e}"
        );
        assert!(!run(&["--bogus"]).unwrap_err().contains("similar"));
        assert!(run(&["--help=x"]).is_err());
        assert!(matches!(parse(["-hV".into()]), Ok(Command::Help)));
    }
}
