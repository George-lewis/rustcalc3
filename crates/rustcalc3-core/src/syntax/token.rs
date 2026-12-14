//! Tokens (spec §2.2).

use crate::builtins::{Const, Func, Keyword, Op};
use crate::diag::{Diagnostic, Span};
use crate::units::table::UnitWord;

/// How a based literal was written (spec §2.2.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BaseStyle {
    /// `0x…`, `0o…` or `0b…`.
    Prefix,
    /// `R'…`.
    Radix,
}

/// A number literal, as written. Its exact value is computed in stage 3.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum NumberLit {
    /// `digits [. digits] [e exponent]`, with `_` removed.
    Decimal {
        int: String,
        frac: String,
        /// The exponent, with a leading `-` if negative; empty if none. It may be very long:
        /// the size limit is checked when the value is computed (spec §2.2.2).
        exponent: String,
    },
    /// `0x…`, `0o…`, `0b…` or `R'…`, with `_` removed. Digits are lowercase.
    Based {
        radix: u32,
        int: String,
        frac: String,
        style: BaseStyle,
        /// The literal as written, without `_`, for the echo (spec §2.2.2).
        written: String,
    },
}

/// A superscript power such as `²` or `⁻¹` (spec §7.3.3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Superscript {
    pub negative: bool,
    /// ASCII digits.
    pub digits: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TokenKind {
    Number(NumberLit),
    /// `$name`; the name without the sigil.
    Variable(String),
    /// `#name`; the name without the sigil.
    Function(String),
    /// A `$` not followed by an identifier.
    Dollar,
    /// A `#` not followed by an identifier.
    Hash,
    Keyword(Keyword),
    /// A word operator such as `plus` (always infix, spec §4.1).
    WordOp(Op),
    /// A symbol operator such as `+` or `**`.
    Op(Op),
    /// A builtin function name, including `√`.
    Builtin(Func),
    Constant(Const),
    /// A unit word or unit symbol (`km`, `°`, `°C`, `hours`).
    Unit(UnitWord),
    /// `_` or `_N`: the result `back` results ago, 1 for the last (spec §3.5). `bare` for `_`.
    Previous {
        back: usize,
        bare: bool,
    },
    /// `@N`: the result of statement N (spec §3.5).
    StatementResult(u64),
    /// Any other word. The parser reports it (spec §2.2.4).
    Word(String),
    LParen,
    RParen,
    Comma,
    Assign,
    Colon,
    LBrace,
    RBrace,
    Semicolon,
    /// `->`, the same as `to` (spec §7.4).
    Arrow,
    /// `·` or `⋅`: a unit product inside a quantity literal, otherwise `×` (spec §7.4).
    Dot,
    Superscript(Superscript),
    /// A line break. It only matters inside a block (spec §2.1).
    Newline,
    /// A lexical error. The parser reports it when it reaches it, so that the first error in
    /// source order is the one reported (spec §6.1).
    Error(Diagnostic),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Token {
    pub kind: TokenKind,
    pub span: Span,
}
