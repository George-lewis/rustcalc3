//! rustcalc3 core: the calculator engine, with no terminal I/O (goal G7).
//!
//! The behaviour is defined by the spec in `docs/spec/`. The structure follows
//! `docs/design/architecture.md`, and the build order follows
//! `docs/design/implementation-plan.md`.

mod builtins;
mod diag;
mod eval;
// The evaluator (stage 4) is the number engine's first user; until then only its tests use it.
#[allow(dead_code)]
mod number;
mod settings;
mod syntax;
pub mod text;
mod units;

pub use diag::{Diagnostic, Kind, Span};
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
    /// Default output base, 2–36.
    pub base: u8,
    pub units: UnitDisplay,
    pub compare: Compare,
    /// 10–10000.
    pub compare_digits: u32,
    /// 1024–16777216.
    pub exact_bits: u32,
    /// Recursion limit, 1–10000.
    pub max_depth: u32,
    /// `None` seeds from OS entropy (spec §3.8).
    pub seed: Option<u64>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            precision: 10,
            display: Display::Decimal,
            base: 10,
            units: UnitDisplay::Written,
            compare: Compare::Tolerant,
            compare_digits: 100,
            exact_bits: 65_536,
            max_depth: 256,
            seed: None,
        }
    }
}

/// The result of a successful statement.
///
/// More variants (values, assignments, definitions, lists) are added in stage 4.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Outcome {
    /// An empty statement (spec §2.1): nothing is printed.
    Empty,
    /// Command output, such as `precision = 4` (spec §3.9).
    Message(String),
    /// `:quit`. The caller decides what that means (spec §5.3).
    Quit,
}

/// A calculator session: variables, functions, settings and the random number generator
/// (spec §3.7).
#[derive(Debug)]
pub struct Session {
    config: Config,
}

impl Session {
    #[must_use]
    pub fn new(config: Config) -> Self {
        Self { config }
    }

    #[must_use]
    pub fn config(&self) -> &Config {
        &self.config
    }

    /// Runs one statement. The statement may hold newlines if it contains a block (spec §2.1).
    ///
    /// # Errors
    ///
    /// Returns a [`Diagnostic`] if the statement fails. The session is then unchanged
    /// (spec §3.3).
    #[allow(clippy::unused_self, reason = "stub until stage 4")]
    pub fn execute(&mut self, statement: &str) -> Result<Outcome, Diagnostic> {
        Err(Diagnostic::new(
            Kind::NotImplemented,
            "not implemented yet",
            Span::new(0, statement.chars().count()),
        ))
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
        assert_eq!(c.exact_bits, 65_536);
        assert_eq!(c.max_depth, 256);
        assert_eq!(c.seed, None);
    }
}
