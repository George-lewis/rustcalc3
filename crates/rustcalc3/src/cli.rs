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

/// When to echo each statement in one-shot and script mode (spec §5.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub(crate) enum EchoWhen {
    Auto,
    Always,
    Never,
}

impl Args {
    /// The settings given as options, as `:set` commands. They run after the RC file, so that
    /// options win over it (spec §5.2).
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
        if self.strict {
            settings.push(":set compare strict".to_owned());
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

    /// Start with `compare strict`
    #[arg(long)]
    pub strict: bool,

    /// Seed the random number generator
    #[arg(long, value_name = "N")]
    pub seed: Option<u64>,

    /// Use colour: auto, always or never
    #[arg(long, value_enum, value_name = "WHEN", default_value_t = ColorWhen::Auto)]
    pub color: ColorWhen,

    /// Write a commented template to the RC file path, print the path, and exit
    #[arg(long)]
    pub init_rc: bool,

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

    /// Write a commented config file, print its path, and exit
    #[arg(long)]
    pub init_config: bool,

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
