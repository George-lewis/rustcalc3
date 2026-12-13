//! Compiles a statement or function body into a flat list of instructions.
//!
//! The evaluator (`vm.rs`) runs the list with its own value stack and call stack, so neither
//! nested expressions nor recursive user functions use the native stack (spec §3.6.4). `if`,
//! `and` and `or` become jumps, so the branch that is not taken is never evaluated (§3.3).
//!
//! Parameters and locals are resolved here, by position. Session variables and functions are
//! resolved when evaluation reaches them (late binding, §3.6.2).

use crate::builtins::{Const, Func};
use crate::diag::Span;
use crate::syntax::ast::{Body, Call, CallStyle, Callee, ChainOp, CmpOp, Expr, ExprKind, Sign};
use crate::syntax::token::NumberLit;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
}

#[derive(Clone, Debug)]
pub(crate) enum Instr {
    Literal(NumberLit, Span),
    Constant(Const),
    Param(usize),
    Local(usize),
    /// A session variable, without `$`.
    Global(String, Span),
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
    /// A feature of a later stage of the implementation plan.
    Unsupported(&'static str, Span),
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
        c.expr(&binding.value);
        let slot = c.locals.len();
        c.locals.push(binding.name.clone());
        c.instrs.push(Instr::SetLocal(slot));
    }
    c.expr(&body.result);
    Code {
        instrs: c.instrs,
        locals: c.locals.len(),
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

    fn expr(&mut self, e: &Expr) {
        let span = self.span(e.span);
        match &e.kind {
            ExprKind::Number(lit) => {
                self.emit(Instr::Literal(lit.clone(), span));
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
            ExprKind::Quantity(_) | ExprKind::Unit(_) => {
                self.emit(Instr::Unsupported("units are not supported yet", span));
            }
            ExprKind::Convert(_) => {
                self.emit(Instr::Unsupported(
                    "conversions with `to` are not supported yet",
                    span,
                ));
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
