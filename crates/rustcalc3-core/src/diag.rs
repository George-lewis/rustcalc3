//! Diagnostics (spec chapter 6).

use std::fmt;

/// A half-open range `[start, end)` of character positions in a source (spec §2.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    #[must_use]
    pub const fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }
}

/// The kind of a diagnostic: a stable identifier (spec §6.1).
///
/// [`Kind::id`] gives the identifier used in the spec. A test checks that this enum and the
/// table in spec §6.1 list the same kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    UnexpectedCharacter,
    MalformedNumber,
    SizeLimit,
    UnknownName,
    UnexpectedToken,
    ExpectedExpression,
    UnclosedParen,
    UnmatchedParen,
    InvalidParameter,
    DuplicateParameter,
    ReservedName,
    TooDeep,
    InputTooLong,
    UnknownCommand,
    InvalidArgument,
    Arity,
    UnknownVariable,
    UnknownFunction,
    Domain,
    Undecidable,
    DimensionMismatch,
    NeedsDimensionless,
    InvalidPower,
    InvalidConversion,
    TemperatureContext,
    UnclosedBlock,
    BlockNeedsResult,
    DuplicateBinding,
    UsedBeforeBound,
    TooComplex,
    Interrupted,
    RecursionLimit,
    LoadFailed,
    /// Not part of the spec: returned for features that are not built yet. Removed when the
    /// last stage of the implementation plan is done.
    NotImplemented,
}

impl Kind {
    /// Every kind defined by the spec, in the order of the table in §6.1.
    pub const SPEC: &'static [Kind] = &[
        Kind::UnexpectedCharacter,
        Kind::MalformedNumber,
        Kind::SizeLimit,
        Kind::UnknownName,
        Kind::UnexpectedToken,
        Kind::ExpectedExpression,
        Kind::UnclosedParen,
        Kind::UnmatchedParen,
        Kind::InvalidParameter,
        Kind::DuplicateParameter,
        Kind::ReservedName,
        Kind::TooDeep,
        Kind::InputTooLong,
        Kind::UnknownCommand,
        Kind::InvalidArgument,
        Kind::Arity,
        Kind::UnknownVariable,
        Kind::UnknownFunction,
        Kind::Domain,
        Kind::Undecidable,
        Kind::DimensionMismatch,
        Kind::NeedsDimensionless,
        Kind::InvalidPower,
        Kind::InvalidConversion,
        Kind::TemperatureContext,
        Kind::UnclosedBlock,
        Kind::BlockNeedsResult,
        Kind::DuplicateBinding,
        Kind::UsedBeforeBound,
        Kind::TooComplex,
        Kind::Interrupted,
        Kind::RecursionLimit,
        Kind::LoadFailed,
    ];

    /// The stable identifier, as written in spec §6.1.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Kind::UnexpectedCharacter => "unexpected-character",
            Kind::MalformedNumber => "malformed-number",
            Kind::SizeLimit => "size-limit",
            Kind::UnknownName => "unknown-name",
            Kind::UnexpectedToken => "unexpected-token",
            Kind::ExpectedExpression => "expected-expression",
            Kind::UnclosedParen => "unclosed-paren",
            Kind::UnmatchedParen => "unmatched-paren",
            Kind::InvalidParameter => "invalid-parameter",
            Kind::DuplicateParameter => "duplicate-parameter",
            Kind::ReservedName => "reserved-name",
            Kind::TooDeep => "too-deep",
            Kind::InputTooLong => "input-too-long",
            Kind::UnknownCommand => "unknown-command",
            Kind::InvalidArgument => "invalid-argument",
            Kind::Arity => "arity",
            Kind::UnknownVariable => "unknown-variable",
            Kind::UnknownFunction => "unknown-function",
            Kind::Domain => "domain",
            Kind::Undecidable => "undecidable",
            Kind::DimensionMismatch => "dimension-mismatch",
            Kind::NeedsDimensionless => "needs-dimensionless",
            Kind::InvalidPower => "invalid-power",
            Kind::InvalidConversion => "invalid-conversion",
            Kind::TemperatureContext => "temperature-context",
            Kind::UnclosedBlock => "unclosed-block",
            Kind::BlockNeedsResult => "block-needs-result",
            Kind::DuplicateBinding => "duplicate-binding",
            Kind::UsedBeforeBound => "used-before-bound",
            Kind::TooComplex => "too-complex",
            Kind::Interrupted => "interrupted",
            Kind::RecursionLimit => "recursion-limit",
            Kind::LoadFailed => "load-failed",
            Kind::NotImplemented => "not-implemented",
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}

/// One place in the call trace of a diagnostic (spec §6.2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    /// The user function, without `#`; `None` for the input statement.
    pub function: Option<String>,
    /// The function's body source, or the input statement.
    pub source: String,
    /// In `source`: where the error is (first frame), or the call to the next inner frame.
    pub span: Span,
}

/// A structured error (spec chapter 6).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub kind: Kind,
    /// One line of text for people. Its wording is not stable.
    pub message: String,
    /// Where the problem is: in the input statement, or, when `trace` is not empty, in the
    /// source of `trace[0]`.
    pub span: Span,
    pub hints: Vec<String>,
    /// For an error inside a user function: the error's place, then each call that led to it,
    /// innermost first, ending with the input statement (spec §6.2). Empty otherwise.
    pub trace: Vec<Frame>,
    /// For an error from a work limit: the limit and a value that lets the statement go
    /// further. The session turns it into a hint before it returns the error.
    pub(crate) raise: Option<(crate::settings::Limit, u64)>,
}

impl Diagnostic {
    #[must_use]
    pub fn new(kind: Kind, message: impl Into<String>, span: Span) -> Self {
        Self {
            kind,
            message: message.into(),
            span,
            hints: Vec::new(),
            trace: Vec::new(),
            raise: None,
        }
    }

    #[must_use]
    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hints.push(hint.into());
        self
    }
}

#[cfg(test)]
mod tests {
    use super::Kind;
    use std::collections::HashSet;

    #[test]
    fn spec_ids_are_unique() {
        let ids: HashSet<_> = Kind::SPEC.iter().map(|k| k.id()).collect();
        assert_eq!(ids.len(), Kind::SPEC.len());
        assert!(!Kind::SPEC.contains(&Kind::NotImplemented));
    }
}
