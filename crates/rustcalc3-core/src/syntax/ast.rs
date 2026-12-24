//! The syntax tree (spec §2.3–§2.5, §7.3, §7.7).
//!
//! The tree records how some things were written, where the echo or the round-trip test needs
//! it (call style, implicit multiplication, superscripts, unit spelling, parentheses). The
//! evaluator ignores those.
//!
//! Left-associative chains (`1 + 2 + 3`, `2 × 3 / 4`, `3!!`) are stored flat, so a long chain
//! does not make the tree deep. The tree depth is bounded by the nesting limit (spec §2.6).

#![allow(
    dead_code,
    reason = "spans and some fields are read by the evaluator from stage 4"
)]

use super::token::NumberLit;
use crate::builtins::{Const, Func};
use crate::diag::Span;
use crate::settings::Setting;
use crate::units::table::{UnitRef, UnitWord};

#[derive(Clone, Debug)]
pub(crate) struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub(crate) enum ExprKind {
    Number(NumberLit),
    /// A quantity literal such as `5 km/h` (spec §7.3.2).
    Quantity(Box<QuantityLit>),
    /// A unit word used as an operand (spec §7.3.1).
    Unit(UnitUse),
    Constant(Const),
    /// A variable, without the `$`.
    Variable(String),
    /// `_` or `_N`: an earlier result, `back` results ago (spec §3.5).
    Previous {
        back: usize,
        bare: bool,
    },
    /// `@N`: the result of statement N (spec §3.5).
    StatementResult(u64),
    /// Parentheses the user wrote.
    Group(Box<Expr>),
    Call(Box<Call>),
    Prefix {
        op: Sign,
        operand: Box<Expr>,
    },
    /// `operand` followed by `count` factorial signs.
    Factorial {
        operand: Box<Expr>,
        count: u32,
    },
    Power {
        base: Box<Expr>,
        /// For a superscript, a number or a negated number.
        exponent: Box<Expr>,
        style: PowerStyle,
    },
    /// A sum (level 7) or product (level 6) chain, left-associative.
    Chain(Box<Chain>),
    Compare(Box<Compare>),
    Convert(Box<Convert>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sign {
    Plus,
    Minus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PowerStyle {
    Caret,
    Superscript,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChainOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MulStyle {
    Explicit,
    /// Juxtaposition (spec §2.4.1).
    Implicit,
}

#[derive(Clone, Debug)]
pub(crate) struct Chain {
    pub first: Expr,
    pub rest: Vec<Link>,
}

#[derive(Clone, Debug)]
pub(crate) struct Link {
    pub op: ChainOp,
    pub style: MulStyle,
    /// The operator; for juxtaposition, the operand.
    pub op_span: Span,
    pub operand: Expr,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CmpOp {
    Less,
    LessEq,
    Greater,
    GreaterEq,
    Equal,
    NotEqual,
}

#[derive(Clone, Debug)]
pub(crate) struct Compare {
    pub op: CmpOp,
    pub op_span: Span,
    pub lhs: Expr,
    pub rhs: Expr,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Callee {
    Builtin(Func),
    /// A user function, without the `#`.
    User(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CallStyle {
    Parens,
    /// `sin x` (spec §2.4.2).
    ParenLess,
    /// `#two` (spec §2.4.3).
    Bare,
}

#[derive(Clone, Debug)]
pub(crate) struct Call {
    pub callee: Callee,
    pub callee_span: Span,
    pub args: Vec<Expr>,
    pub style: CallStyle,
}

/// A unit word as written.
#[derive(Clone, Debug)]
pub(crate) struct UnitUse {
    pub word: UnitWord,
    /// The source text: `km`, `kilometers`, `°`.
    pub written: String,
}

impl UnitUse {
    pub(crate) fn unit(&self) -> UnitRef {
        self.word.unit
    }
}

/// One unit in a quantity literal or a `to` target.
#[derive(Clone, Debug)]
pub(crate) struct UnitFactor {
    pub unit: UnitUse,
    /// True after `/`.
    pub divide: bool,
    pub power: Option<UnitPower>,
    /// The unit and its power.
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct UnitPower {
    pub negative: bool,
    /// ASCII digits.
    pub digits: String,
    pub style: PowerStyle,
}

#[derive(Clone, Debug)]
pub(crate) struct QuantityLit {
    pub number: NumberLit,
    pub number_span: Span,
    pub units: Vec<UnitFactor>,
}

#[derive(Clone, Debug)]
pub(crate) enum Target {
    Written,
    Best,
    Base,
    Hex,
    Oct,
    Bin,
    Dec,
    Radix(u32),
    /// `[number] unit_seq` (spec §7.7), including the temperature scales.
    Units {
        number: Option<NumberLit>,
        units: Vec<UnitFactor>,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct Convert {
    pub value: Expr,
    pub target: Target,
    pub target_span: Span,
}

/// A local binding (spec §2.5.2).
#[derive(Clone, Debug)]
pub(crate) struct Binding {
    pub name: String,
    pub name_span: Span,
    pub value: Expr,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BodyStyle {
    /// No bindings.
    Plain,
    Where,
    Block,
}

/// The body of a statement: bindings, then one result (spec §2.5.2).
#[derive(Clone, Debug)]
pub(crate) struct Body {
    pub bindings: Vec<Binding>,
    pub result: Expr,
    pub style: BodyStyle,
    /// The source of the body, for function storage and traces (spec §6.2).
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum NameArg {
    Variable(String),
    Function(String),
}

/// A command (spec §2.5.1, §3.9).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Command {
    Vars,
    Funcs,
    Unset(Vec<(NameArg, Span)>),
    Reset,
    /// `:config`, `:set` or `:get` alone, `:config get NAME` and `:get NAME` (spec §3.9): the
    /// settings named, by full name. `brief` (the whole list) marks only what differs.
    /// `all` for the whole list, to which the front end adds its own settings.
    ShowSettings {
        names: Vec<&'static str>,
        brief: bool,
        all: bool,
    },
    Set(Setting),
    /// `:config reset`, with or without a name: the session's settings to put back, and the
    /// front end's (all of them, for `:config reset` alone), by full name.
    ResetSettings {
        names: Vec<&'static str>,
        front: Vec<&'static str>,
        span: Span,
    },
    /// `:config get`, `set` or `reset` of settings that the front end registered.
    FrontEnd(crate::settings::FrontEndRequest),
    /// A command for the program around the session, such as `:quit` (spec §3.9): its name as
    /// written, and the rest of the line without a comment or surrounding spaces.
    Other {
        name: String,
        name_span: Span,
        argument: String,
        argument_span: Span,
    },
}

#[derive(Clone, Debug)]
pub(crate) enum Stmt {
    Empty,
    Command(Command),
    ListVars,
    ListFuncs,
    Assign {
        name: String,
        name_span: Span,
        body: Body,
    },
    Define {
        name: String,
        name_span: Span,
        params: Vec<(String, Span)>,
        body: Body,
    },
    Expr(Body),
    /// A statement with settings for it alone (spec §2.5.3): `pi with precision 5`. The
    /// statement is an expression or an assignment.
    With {
        stmt: Box<Stmt>,
        settings: Vec<crate::settings::Setting>,
    },
}
