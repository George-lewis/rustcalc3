//! rustcalc3 core: the calculator engine, with no terminal I/O (goal G7).
//!
//! The behaviour is defined by the spec in `docs/spec/`. The structure follows
//! `docs/design/architecture.md`, and the build order follows
//! `docs/design/implementation-plan.md`.

mod builtins;
mod diag;
mod eval;
mod interrupt;
mod number;
mod settings;
mod syntax;
pub mod text;
mod units;
mod usage;

pub use diag::{Diagnostic, Frame, Kind, Span};
pub use interrupt::Interrupter;
pub use syntax::highlight::{Highlight, highlight, matching_bracket};
pub use syntax::render::{Rendered, Role, Segment};

/// The version of this library.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Parses a statement and returns its canonical rendering, the echo (spec §2.7), without
/// evaluating it. Syntax errors are reported as they would be by [`Session::execute`].
///
/// Returns `Ok(None)` for statements that have no echo: empty lines, commands and the list
/// commands `$` and `#`. The result does not depend on any session (spec G2), so front ends can
/// use it, for example, to highlight input.
///
/// # Errors
///
/// The first syntax error of the statement (spec §6.1).
pub fn echo(statement: &str) -> Result<Option<Rendered>, Diagnostic> {
    syntax::parser::parse(statement).map(|stmt| syntax::render::statement(&stmt))
}

/// How rationals are shown (spec §3.2.1, setting `display`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Display {
    #[default]
    Decimal,
    Fraction,
}

/// The default display unit of quantities (spec §7.5.2, setting `units`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UnitDisplay {
    #[default]
    Written,
    Best,
    Base,
}

/// How the exponent of decimal scientific notation is written (spec §3.2.1, setting
/// `exponent`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Exponent {
    /// `1.2e5`.
    #[default]
    E,
    /// `1.2×10⁵`.
    Power,
}

/// How complex numbers are shown (spec §3.10.4, setting `polar`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Polar {
    /// Rectangular: `3 + 4i`.
    #[default]
    Off,
    /// `5∠53.13010235°`.
    Angle,
    /// `5 e^(0.927295218i)`.
    Exp,
}

/// What happens when a decision cannot be made (spec §3.1.3, setting `compare`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Compare {
    #[default]
    Tolerant,
    Strict,
}

/// Session settings (spec §3.9). [`Config::default`] gives the spec's defaults.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// Display precision *P*, 1–1000.
    pub precision: u16,
    pub display: Display,
    pub exponent: Exponent,
    pub polar: Polar,
    /// Default output base, 2–36.
    pub base: u8,
    pub units: UnitDisplay,
    /// A real function outside its real domain gives a complex result (spec §3.10.3).
    pub complex: bool,
    pub compare: Compare,
    /// 10–10000.
    pub compare_digits: u32,
    /// The work limits (spec §3.1): `limits.exact_digits`, `limits.call_depth` and the rest.
    pub limits: Limits,
    /// `None` seeds from OS entropy (spec §3.8).
    pub seed: Option<u64>,
    /// Show the values that a result read from the session, such as `$r = 2` (spec §5.6).
    pub show_inputs: bool,
    /// Show how long each statement took (spec §5.12). The session only keeps the setting:
    /// the program around it measures and shows the time.
    pub timing: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            precision: 10,
            display: Display::Decimal,
            exponent: Exponent::E,
            polar: Polar::Off,
            base: 10,
            units: UnitDisplay::Written,
            complex: false,
            compare: Compare::Tolerant,
            compare_digits: 100,
            limits: Limits::default(),
            seed: None,
            show_inputs: false,
            timing: false,
        }
    }
}

/// The result of a successful statement (spec §5.6).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Outcome {
    /// An empty statement (spec §2.1): nothing is printed.
    Empty,
    /// An expression or a variable assignment: the echo, the value in the result format
    /// (spec §3.2.1), and a note if the value was decided approximately (spec §6.4).
    Value {
        echo: Rendered,
        value: String,
        /// The value alone, for programs (spec §5.6): one number without `≈` or an exact form,
        /// with its units: `0.6666666667`, `2.828427125`, `5 km`.
        plain: String,
        note: Option<String>,
        /// The settings of a `with` clause (spec §2.5.3), as `:set` lists them; empty without
        /// one. Shown below the result.
        settings: Rendered,
        /// With `show_inputs` (spec §5.6): the values that the statement read from the session,
        /// in the order first read, as written (`$r`, `_2`, `@5`) and shown in brief (`2`).
        /// Empty if the statement is only one name.
        inputs: Vec<(String, String)>,
    },
    /// A function definition: its echo.
    Defined { echo: Rendered },
    /// The variable list (`$`, `:vars`): names without `$`, and values, sorted by name.
    Variables(Vec<(String, String)>),
    /// The function list (`#`, `:funcs`): the echo of each definition, sorted by name.
    Functions(Vec<Rendered>),
    /// Command output, such as `display.precision = 4` (spec §3.9).
    Message(String),
    /// Settings with their values, defaults and sources: `:config`, `:get` (spec §3.9). With
    /// `brief` (the whole list or a namespace), only what differs from the default is marked.
    /// `all` for the whole list, to which a front end adds its own settings.
    Settings {
        entries: Vec<SettingEntry>,
        brief: bool,
        all: bool,
    },
    /// `:config get`, `set` or `reset` of settings that the front end registered with
    /// [`Session::register_front_end`]: the front end carries it out (spec §3.9).
    FrontEnd(FrontEndRequest),
    /// A command that the session does not carry out, such as `:quit` or `:load FILE`: it is
    /// for the program around the session (spec §3.9). The name is as written; the argument is
    /// the rest of the line, without a comment or surrounding spaces. A program that does not
    /// know the name reports [`unknown_command`].
    Command {
        name: String,
        name_span: Span,
        argument: String,
        argument_span: Span,
    },
}

/// One of [`Outcome::Value`]'s inputs, split for colouring (spec §5.6): the name, the relation
/// (`≈` for an approximate value, otherwise `=`) and the value.
#[must_use]
pub fn input_parts<'a>(name: &'a str, value: &'a str) -> (&'a str, &'static str, &'a str) {
    match value.strip_prefix("≈ ") {
        Some(rest) => (name, "≈", rest),
        None => (name, "=", value),
    }
}

/// `$r = 2`, or `_ ≈ 0.3333333333`.
pub(crate) fn input_text(name: &str, value: &str) -> String {
    let (name, relation, value) = input_parts(name, value);
    format!("{name} {relation} {value}")
}

/// The *unknown command* error for `:name` (spec §6.1), for a program that does not know a
/// [`Outcome::Command`]. The hint suggests a close name among the session's commands and
/// `others`, the program's own.
#[must_use]
pub fn unknown_command(name: &str, span: Span, others: &[&str]) -> Diagnostic {
    syntax::command::unknown(name, span, others)
}

pub use settings::{
    FrontEndAction, FrontEndRequest, Limit, Limits, SETTINGS, SettingEntry, SettingInfo, Source,
};

/// Facts about a session, for a prompt (spec §5.10).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
    /// `$ans` as a plain value in at most the width asked for; `None` if there is no `$ans`.
    pub ans: Option<String>,
    /// The number of variables, not counting `$ans`.
    pub variables: usize,
    /// The number of user functions.
    pub functions: usize,
}

/// A calculator session: variables, functions, settings and the random number generator
/// (spec §3.7).
///
/// With [`Session::new`], statements run on a thread that the session owns, with a stack big
/// enough for the deepest input the spec allows (§2.6, §3.6.4), so the caller's stack size does
/// not matter. [`Session::on_this_thread`] runs them on the caller's thread instead.
#[derive(Debug)]
pub struct Session {
    config: Config,
    runner: eval::Runner,
    interrupter: Interrupter,
    next_statement: u64,
    source: Source,
}

impl Session {
    /// The stack, in bytes, that a thread needs to run the statements of a
    /// [`Session::on_this_thread`] session.
    pub const STACK_NEEDED: usize = eval::STACK_NEEDED;

    #[must_use]
    pub fn new(config: Config) -> Self {
        let interrupter = Interrupter::default();
        Self {
            runner: eval::Runner::new(config.clone(), &interrupter),
            config,
            interrupter,
            next_statement: 1,
            source: Source::Session,
        }
    }

    /// A session that runs statements on the thread that calls it, which saves starting a
    /// thread (about 0.15 ms). Only use it on a thread with at least [`Session::STACK_NEEDED`]
    /// bytes of stack free: a deeply nested statement could overflow a smaller one. The session
    /// then has to stay on that thread.
    #[must_use]
    pub fn on_this_thread(config: Config) -> Self {
        let interrupter = Interrupter::default();
        Self {
            runner: eval::Runner::here(config.clone(), &interrupter),
            config,
            interrupter,
            next_statement: 1,
            source: Source::Session,
        }
    }

    /// Where the next statements come from, for `:config` to say where a setting got its value
    /// (spec §3.9). [`Source::Session`] until changed.
    pub fn set_source(&mut self, source: Source) {
        self.source = source;
    }

    /// Registers the settings of the front end, such as `repl.prompt` (spec §3.9). The session
    /// then finds them by full or short name, gives hints for them, refuses them after `with`,
    /// and passes `:config get`, `set` and `reset` of them on as [`Outcome::FrontEnd`]. It never
    /// checks or keeps their values.
    ///
    /// # Errors
    ///
    /// A name that is not `namespace.name` in lowercase, a namespace of the session's, or a
    /// full or short name that is already used. Nothing is registered then.
    pub fn register_front_end(&mut self, settings: &'static [SettingInfo]) -> Result<(), String> {
        settings::check_front_end(settings)?;
        self.runner.register(settings);
        Ok(())
    }

    /// A handle that cancels the running statement from another thread (spec §5.3). The
    /// statement then fails with an [`Kind::Interrupted`] diagnostic.
    #[must_use]
    pub fn interrupter(&self) -> Interrupter {
        self.interrupter.clone()
    }

    /// The current settings, including changes made with `:set`.
    #[must_use]
    pub fn config(&self) -> &Config {
        &self.config
    }

    /// Runs one statement. The statement may hold newlines if it contains a block (spec §2.1).
    ///
    /// # Errors
    ///
    /// Returns a [`Diagnostic`] if the statement fails. The session is then unchanged, except
    /// that the random number generator may have advanced (spec §3.3).
    pub fn execute(&mut self, statement: &str) -> Result<Outcome, Diagnostic> {
        self.interrupter.clear();
        let (result, config, next_statement) = self.runner.execute(statement, &self.source);
        self.config = config;
        self.next_statement = next_statement;
        result
    }

    /// The number of the next statement. Every statement that is not empty takes a number, from
    /// 1, and `@N` is the result of statement N (spec §3.5).
    #[must_use]
    pub fn next_statement(&self) -> u64 {
        self.next_statement
    }

    /// `$ans` in at most `ans_width` display columns (0 for no limit), and the numbers of
    /// variables and functions, for a prompt (spec §5.10). A value that does not fit is shown
    /// with fewer significant digits.
    pub fn summary(&mut self, ans_width: usize) -> Summary {
        self.runner.summary(ans_width)
    }

    /// The number of `{` in `input` that are not closed, for `{depth}` in a prompt
    /// (spec §5.10). Comments are skipped.
    #[must_use]
    pub fn open_blocks(input: &str) -> usize {
        syntax::lexer::open_blocks(input)
    }

    /// True while `input` has a `{` that is not closed, so the caller should read another line
    /// (spec §2.1). Comments are skipped, so `// {` is complete.
    #[must_use]
    pub fn is_incomplete(input: &str) -> bool {
        syntax::lexer::is_incomplete(input)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_defaults_match_spec() {
        // spec §3.2.1, §3.1, §3.1.3, §3.6.4, §3.2.3, §7.5.2
        let c = Config::default();
        assert_eq!(c.precision, 10);
        assert_eq!(c.display, Display::Decimal);
        assert_eq!(c.base, 10);
        assert_eq!(c.units, UnitDisplay::Written);
        assert_eq!(c.compare, Compare::Tolerant);
        assert_eq!(c.compare_digits, 100);
        assert_eq!(c.limits.get(Limit::ExactDigits), 19_728);
        assert_eq!(c.limits.exact_bits(), 65_535);
        assert_eq!(c.limits.get(Limit::CallDepth), 256);
        assert_eq!(c.seed, None);
    }
}
