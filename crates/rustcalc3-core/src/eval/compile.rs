//! Compiles a statement or function body into a flat list of instructions.
//!
//! The evaluator (`vm.rs`) runs the list with its own value stack and call stack, so neither
//! nested expressions nor recursive user functions use the native stack (spec §3.6.4). `if`,
//! `and` and `or` become jumps, so the branch that is not taken is never evaluated (§3.3).
//!
//! Parameters and locals are resolved here, by position. Session variables and functions are
//! resolved when evaluation reaches them (late binding, §3.6.2).

use crate::UnitDisplay;
use crate::builtins::{Const, Func};
use crate::diag::Kind;
use crate::diag::Span;
use crate::number;
use crate::syntax::ast::{
    Body, Call, CallStyle, Callee, ChainOp, CmpOp, Expr, ExprKind, Sign, Target, UnitFactor,
};
use crate::syntax::render;
use crate::syntax::token::NumberLit;
use crate::units::quantity::UnitList;
use crate::units::table::UnitRef;
use std::cell::RefCell;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
}

/// A number literal, and its value once it has run. The value depends only on the literal and
/// the size limit (`limits.exact_digits`), so it is kept with the limit it was worked out for: a function
/// body's literals are then worked out once, not on every call.
#[derive(Clone, Debug)]
pub(crate) struct Literal {
    pub lit: NumberLit,
    pub value: RefCell<Option<(u64, number::Outcome)>>,
}

impl Literal {
    fn new(lit: NumberLit) -> Self {
        Self {
            lit,
            value: RefCell::new(None),
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) enum Instr {
    Literal(Literal, Span),
    Constant(Const),
    Param(usize),
    /// The last read of a parameter on every path from here: moves it instead of copying it
    /// (see `take_last_reads`).
    TakeParam(usize),
    Local(usize),
    /// A session variable, without `$`.
    Global(String, Span),
    /// An earlier result, `back` results ago (spec §3.5).
    /// The result of statement N (spec §3.5).
    StatementResult(u64, Span),
    Previous {
        back: usize,
        bare: bool,
        span: Span,
    },
    SetLocal(usize),
    Neg(Span),
    Binary(BinOp, Span),
    Factorial(Span),
    Compare(CmpOp, Span),
    /// A builtin other than `if`, `and` and `or`, with its argument count.
    Builtin(Func, usize, Span),
    /// A user function call.
    Call {
        name: String,
        argc: usize,
        span: Span,
        name_span: Span,
        /// The call was written paren-less or bare, so an arity error suggests parentheses.
        suggest_parens: bool,
    },
    Jump(usize),
    /// Pops a condition; jumps if it is false. Remembers whether the decision was approximate.
    JumpIfFalse(usize, Span),
    /// Marks the value on top if the remembered decision was approximate.
    MarkBranch,
    /// `and`: pops the first argument. If false, pushes 0 and jumps; otherwise remembers the mark.
    AndFirst(usize, Span),
    /// `or`: pops the first argument. If true, pushes 1 and jumps; otherwise remembers the mark.
    OrFirst(usize, Span),
    /// Pops the second argument of `and` or `or` and pushes 0 or 1.
    LogicSecond(Span),
    /// A unit word as a value.
    Unit(UnitRef),
    /// A quantity literal: number × units (spec §7.3.2).
    Quantity(Literal, UnitList, Span),
    /// `[-]number °C` or `°F` on the left of `to`: a temperature in kelvin (spec §7.9).
    Temperature {
        number: Literal,
        negative: bool,
        scale: UnitRef,
        span: Span,
    },
    /// `to written`, `to best`, `to base`.
    ConvertMode(UnitDisplay),
    /// `to [number] units` (spec §7.7).
    ConvertUnits {
        number: Option<(Literal, String)>,
        units: UnitList,
        span: Span,
    },
    /// `to °C`, `to °F`.
    ConvertTemperature(UnitRef, Span),
    /// `to hex`, `to oct`, `to bin`, `to dec`, `to radix N` (spec §3.2.3).
    ConvertBase(u32, Span),
    /// An error found while compiling, or a feature of a later stage.
    Fail(Kind, String, Span),
}

/// A compiled body: a function's, or the input statement's.
#[derive(Debug)]
pub(crate) struct Code {
    pub instrs: Vec<Instr>,
    pub locals: usize,
}

/// Compiles `body`. Spans in the result are relative to `offset`, the start of the source
/// that traces will show.
pub(crate) fn body(body: &Body, params: &[String], offset: usize) -> Code {
    let mut c = Compiler {
        instrs: Vec::new(),
        params: params.to_vec(),
        locals: Vec::new(),
        offset,
    };
    for binding in &body.bindings {
        c.whole(&binding.value);
        let slot = c.locals.len();
        c.locals.push(binding.name.clone());
        c.instrs.push(Instr::SetLocal(slot));
    }
    c.whole(&body.result);
    take_last_reads(&mut c.instrs);
    Code {
        instrs: c.instrs,
        locals: c.locals.len(),
    }
}

/// Turns each read of a parameter that no later instruction can read again into
/// `TakeParam`, so the value is moved off the frame rather than cloned.
///
/// Every jump goes forward, so one pass from the end finds, for each instruction, the
/// parameters still to be read after it on some path. Parameters past the 64th are left alone.
fn take_last_reads(instrs: &mut [Instr]) {
    // later[pc]: the parameters that some path from `pc` reads.
    let mut later = vec![0u64; instrs.len() + 1];
    for pc in (0..instrs.len()).rev() {
        let next = |at: usize| later.get(at).copied().unwrap_or(0);
        let after = match &instrs[pc] {
            Instr::Jump(t) => next(*t),
            Instr::JumpIfFalse(t, _) | Instr::AndFirst(t, _) | Instr::OrFirst(t, _) => {
                next(pc + 1) | next(*t)
            }
            _ => next(pc + 1),
        };
        later[pc] = after;
        if let Instr::Param(i) = instrs[pc]
            && let Some(bit) = 1u64.checked_shl(u32::try_from(i).unwrap_or(u32::MAX))
        {
            if after & bit == 0 {
                instrs[pc] = Instr::TakeParam(i);
            }
            later[pc] |= bit;
        }
    }
}

impl Compiler {
    /// An expression that is a whole value: a binding, a body's result, or the left side of
    /// `to`. Only here may it be a temperature literal such as `20 °C` (spec §7.9).
    fn whole(&mut self, e: &Expr) {
        if let Some((number, negative, scale)) = temperature_literal(e) {
            let span = self.span(e.span);
            self.emit(Instr::Temperature {
                number: Literal::new(number),
                negative,
                scale,
                span,
            });
        } else {
            self.expr(e);
        }
    }
}

struct Compiler {
    instrs: Vec<Instr>,
    params: Vec<String>,
    /// Locals bound so far, in order.
    locals: Vec<String>,
    offset: usize,
}

impl Compiler {
    fn span(&self, span: Span) -> Span {
        Span::new(
            span.start.saturating_sub(self.offset),
            span.end.saturating_sub(self.offset),
        )
    }

    fn between(&self, start: &Expr, end: &Expr) -> Span {
        self.span(Span::new(start.span.start, end.span.end))
    }

    fn emit(&mut self, instr: Instr) -> usize {
        self.instrs.push(instr);
        self.instrs.len() - 1
    }

    /// Points the jump at `at` to the next instruction.
    fn patch(&mut self, at: usize) {
        let target = self.instrs.len();
        match &mut self.instrs[at] {
            Instr::Jump(t)
            | Instr::JumpIfFalse(t, _)
            | Instr::AndFirst(t, _)
            | Instr::OrFirst(t, _) => *t = target,
            _ => {}
        }
    }

    #[allow(clippy::too_many_lines, reason = "one arm per kind of expression")]
    fn expr(&mut self, e: &Expr) {
        let span = self.span(e.span);
        match &e.kind {
            ExprKind::Number(lit) => {
                self.emit(Instr::Literal(Literal::new(lit.clone()), span));
            }
            ExprKind::Constant(c) => {
                self.emit(Instr::Constant(*c));
            }
            ExprKind::Variable(name) => {
                // A parameter, then a local bound so far, then a session variable (§3.3).
                let instr = if let Some(i) = self.params.iter().position(|p| p == name) {
                    Instr::Param(i)
                } else if let Some(i) = self.locals.iter().rposition(|l| l == name) {
                    Instr::Local(i)
                } else {
                    Instr::Global(name.clone(), span)
                };
                self.emit(instr);
            }
            ExprKind::StatementResult(n) => {
                self.emit(Instr::StatementResult(*n, span));
            }
            ExprKind::Previous { back, bare } => {
                self.emit(Instr::Previous {
                    back: *back,
                    bare: *bare,
                    span,
                });
            }
            ExprKind::Group(inner) => self.expr(inner),
            ExprKind::Prefix { op, operand } => {
                self.expr(operand);
                if *op == Sign::Minus {
                    self.emit(Instr::Neg(span));
                }
            }
            ExprKind::Factorial { operand, count } => {
                self.expr(operand);
                for _ in 0..*count {
                    self.emit(Instr::Factorial(span));
                }
            }
            ExprKind::Power { base, exponent, .. } => {
                self.expr(base);
                self.expr(exponent);
                self.emit(Instr::Binary(BinOp::Pow, span));
            }
            ExprKind::Chain(chain) => {
                self.expr(&chain.first);
                for link in &chain.rest {
                    self.expr(&link.operand);
                    let op = match link.op {
                        ChainOp::Add => BinOp::Add,
                        ChainOp::Sub => BinOp::Sub,
                        ChainOp::Mul => BinOp::Mul,
                        ChainOp::Div => BinOp::Div,
                        ChainOp::Mod => BinOp::Mod,
                    };
                    // An error is shown under the chain so far: `1/0`, `2 + 1/0`.
                    let at = self.between(&chain.first, &link.operand);
                    self.emit(Instr::Binary(op, at));
                }
            }
            ExprKind::Compare(cmp) => {
                self.expr(&cmp.lhs);
                self.expr(&cmp.rhs);
                self.emit(Instr::Compare(cmp.op, span));
            }
            ExprKind::Call(call) => self.call(call, span),
            ExprKind::Unit(u) => {
                self.emit(Instr::Unit(u.unit()));
            }
            ExprKind::Quantity(lit) => match unit_list(&lit.units) {
                Some(units) => {
                    self.emit(Instr::Quantity(
                        Literal::new(lit.number.clone()),
                        units,
                        span,
                    ));
                }
                None => {
                    self.emit(power_too_large(span));
                }
            },
            ExprKind::Convert(c) => {
                self.whole(&c.value);
                let instr = match &c.target {
                    Target::Written => Instr::ConvertMode(UnitDisplay::Written),
                    Target::Best => Instr::ConvertMode(UnitDisplay::Best),
                    Target::Base => Instr::ConvertMode(UnitDisplay::Base),
                    Target::Hex => Instr::ConvertBase(16, span),
                    Target::Oct => Instr::ConvertBase(8, span),
                    Target::Bin => Instr::ConvertBase(2, span),
                    Target::Dec => Instr::ConvertBase(10, span),
                    Target::Radix(r) => Instr::ConvertBase(*r, span),
                    Target::Units { number, units } => {
                        if let [only] = units.as_slice()
                            && only.unit.unit().unit.def().temperature
                        {
                            Instr::ConvertTemperature(only.unit.unit(), span)
                        } else {
                            match unit_list(units) {
                                Some(list) => Instr::ConvertUnits {
                                    number: number
                                        .as_ref()
                                        .map(|n| (Literal::new(n.clone()), render::literal(n))),
                                    units: list,
                                    span,
                                },
                                None => power_too_large(span),
                            }
                        }
                    }
                };
                self.emit(instr);
            }
        }
    }

    fn call(&mut self, call: &Call, span: Span) {
        match &call.callee {
            Callee::Builtin(Func::If) => {
                // c; JumpIfFalse else; a; Jump end; else: b; end: MarkBranch
                self.expr(&call.args[0]);
                let to_else = self.emit(Instr::JumpIfFalse(0, span));
                self.expr(&call.args[1]);
                let to_end = self.emit(Instr::Jump(0));
                self.patch(to_else);
                self.expr(&call.args[2]);
                self.patch(to_end);
                self.emit(Instr::MarkBranch);
            }
            Callee::Builtin(f @ (Func::And | Func::Or)) => {
                self.expr(&call.args[0]);
                let first = if *f == Func::And {
                    Instr::AndFirst(0, span)
                } else {
                    Instr::OrFirst(0, span)
                };
                let to_end = self.emit(first);
                self.expr(&call.args[1]);
                self.emit(Instr::LogicSecond(span));
                self.patch(to_end);
            }
            Callee::Builtin(f) => {
                for arg in &call.args {
                    self.expr(arg);
                }
                self.emit(Instr::Builtin(*f, call.args.len(), span));
            }
            Callee::User(name) => {
                for arg in &call.args {
                    self.expr(arg);
                }
                let name_span = self.span(call.callee_span);
                self.emit(Instr::Call {
                    name: name.clone(),
                    argc: call.args.len(),
                    span,
                    name_span,
                    suggest_parens: call.style != CallStyle::Parens,
                });
            }
        }
    }
}

fn power_too_large(span: Span) -> Instr {
    Instr::Fail(
        Kind::InvalidPower,
        "a unit power would be too large".to_owned(),
        span,
    )
}

/// The units of a quantity literal or a `to` target, with their powers; `None` if a power is
/// too large.
fn unit_list(factors: &[UnitFactor]) -> Option<UnitList> {
    factors
        .iter()
        .map(|f| {
            let mut p: i32 = match &f.power {
                Some(power) => power.digits.parse().ok()?,
                None => 1,
            };
            if f.power.as_ref().is_some_and(|power| power.negative) {
                p = -p;
            }
            if f.divide {
                p = -p;
            }
            Some((f.unit.unit(), p))
        })
        .collect()
}

/// `20 °C` or `-40 °F`: a number, its sign and the temperature scale.
fn temperature_literal(e: &Expr) -> Option<(NumberLit, bool, UnitRef)> {
    let (inner, negative) = match &e.kind {
        ExprKind::Prefix { op, operand } => (&**operand, *op == Sign::Minus),
        _ => (e, false),
    };
    if let ExprKind::Quantity(lit) = &inner.kind
        && let [only] = lit.units.as_slice()
        && only.unit.unit().unit.def().temperature
    {
        return Some((lit.number.clone(), negative, only.unit.unit()));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{BinOp, Instr, take_last_reads};
    use crate::diag::Span;

    /// `if($x, $x + $y, $y)`: `$x` is read again after the condition, so only its read in
    /// the branch moves it; each branch's read of `$y` is its last.
    #[test]
    fn only_last_reads_move() {
        let s = Span::new(0, 0);
        let mut code = vec![
            Instr::Param(0),
            Instr::JumpIfFalse(6, s),
            Instr::Param(0),
            Instr::Param(1),
            Instr::Binary(BinOp::Add, s),
            Instr::Jump(7),
            Instr::Param(1),
            Instr::MarkBranch,
        ];
        take_last_reads(&mut code);
        let reads: Vec<String> = code
            .iter()
            .filter_map(|i| match i {
                Instr::Param(n) => Some(format!("read {n}")),
                Instr::TakeParam(n) => Some(format!("take {n}")),
                _ => None,
            })
            .collect();
        assert_eq!(reads, ["read 0", "take 0", "take 1", "take 1"]);
    }
}
