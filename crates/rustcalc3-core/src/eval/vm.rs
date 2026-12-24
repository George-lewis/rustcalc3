//! Runs compiled code (spec §3.3, §3.6): a loop with an explicit value stack and call stack.

use super::compile::{BinOp, Code, Instr, Literal};
use super::{Env, Function};
use crate::builtins::{Const, Func};
use crate::diag::{Diagnostic, Frame, Kind, Span};
use crate::number::big::{BigInt, Bits, by};
use crate::number::big::{BigRational, Fraction};
use crate::number::real::TooComplex;
use crate::number::{self, Ctx, Number};
use crate::settings::Limit;
use crate::syntax::ast::CmpOp;
use crate::syntax::suggest::closest;
use crate::syntax::token::NumberLit;
use crate::units::display;
use crate::units::quantity::{self, Quantity, UnitCtx, temperature_to_kelvin};
use num_traits::{One, Signed, ToPrimitive, Zero};
use std::cmp::Ordering;
use std::rc::Rc;

/// Everything evaluation reads, and the random number generator it advances.
pub(crate) struct Machine<'a> {
    pub env: &'a Env,
    pub uc: UnitCtx,
    pub max_depth: u32,
    pub rng: &'a mut super::Rng,
    /// The input statement's code and source (the outermost frame).
    pub input: &'a Code,
    pub input_source: &'a str,
    /// The number of the statement that is running (spec §3.5).
    pub statement: u64,
    /// The number of the last `:reset`, or 0.
    pub cleared: u64,
    /// With `show_inputs`, the values the input statement read from the session, each name
    /// once, in the order first read (spec §5.6). Reads inside called functions are not kept.
    pub inputs: Option<Vec<(String, Quantity)>>,
}

/// Keeps a value that the input statement read from the session (spec §5.6).
fn record(
    inputs: &mut Option<Vec<(String, Quantity)>>,
    frames: &[Activation],
    name: impl FnOnce() -> String,
    value: &Quantity,
) {
    let Some(list) = inputs else { return };
    if frames.last().is_some_and(|f| f.function.is_some()) {
        return;
    }
    let name = name();
    if !list.iter().any(|(n, _)| *n == name) {
        list.push((name, value.clone()));
    }
}

/// An active body: the input statement, or a user function call.
struct Activation {
    function: Option<Rc<Function>>,
    pc: usize,
    /// The arguments. `TakeParam` leaves 0 behind in the one it moves out.
    params: Vec<Quantity>,
    locals: Vec<Option<Quantity>>,
    /// Where this call is, in the caller's source.
    call_span: Span,
}

/// Why an instruction failed: a number error, or a ready diagnostic without its trace.
enum Failure {
    Number(number::Error, Span),
    Plain(Diagnostic),
}

impl From<Diagnostic> for Failure {
    fn from(d: Diagnostic) -> Self {
        Failure::Plain(d)
    }
}

type Step<T> = Result<T, Failure>;

fn num<T>(result: Result<T, number::Error>, span: Span) -> Step<T> {
    result.map_err(|e| Failure::Number(e, span))
}

fn qty<T>(result: Result<T, quantity::Error>, span: Span) -> Step<T> {
    result.map_err(|e| match e {
        quantity::Error::Number(e) => Failure::Number(e, span),
        quantity::Error::Unit(kind, message, hints) => {
            let mut d = Diagnostic::new(kind, message, span);
            d.hints = hints;
            Failure::Plain(d)
        }
    })
}

/// The diagnostic for a number error (spec §6.1).
pub(crate) fn number_diagnostic(error: number::Error, span: Span) -> Diagnostic {
    let message = error.message();
    match error {
        number::Error::SizeLimit { limit, needed } => {
            let d = Diagnostic::new(Kind::SizeLimit, message, span);
            let current = crate::settings::bits_to_digits_floor(limit);
            let needed = needed.map(crate::settings::bits_to_digits);
            raise(d, Limit::ExactDigits, current, needed)
        }
        number::Error::Domain { note, .. } => {
            let d = Diagnostic::new(Kind::Domain, message, span);
            match note {
                Some(note) => d.with_hint(note),
                None => d,
            }
        }
        number::Error::NotReal { note, .. } => {
            let mut d = Diagnostic::new(Kind::Domain, message, span);
            if let Some(note) = note {
                d = d.with_hint(note);
            }
            d.with_hint(":set complex on, or with complex on, for a complex result")
        }
        number::Error::Undecidable(_) => Diagnostic::new(Kind::Undecidable, message, span)
            .with_hint(
                ":set compare tolerant, or with compare tolerant, to accept an approximate decision",
            ),
        number::Error::Interrupted => Diagnostic::new(Kind::Interrupted, message, span),
        number::Error::TooComplex(reason) => {
            let d = Diagnostic::new(Kind::TooComplex, message, span);
            let most = crate::number::real::limits();
            let (limit, current) = match reason {
                TooComplex::Depth => (Limit::RealDepth, u64::from(most.depth)),
                TooComplex::Nodes => (Limit::RealSize, u64::from(most.nodes)),
                TooComplex::Precision => (
                    Limit::WorkDigits,
                    crate::settings::bits_to_digits_floor(most.step_bits.unsigned_abs()),
                ),
                TooComplex::Size => (
                    Limit::WrittenDigits,
                    crate::settings::bits_to_digits_floor(most.number_bits),
                ),
            };
            raise(d, limit, current, None)
        }
    }
}

/// Adds to `d`, an error for going past `limit`, whose value is `current`, the value to raise
/// it to, as [`Diagnostic::raise`]; the evaluator writes the hint, which can name the
/// statement. `needed` is what the statement needs, if that is known. A limit at the top of
/// its range, or a need past it, gets a hint that says so instead.
pub(crate) fn raise(
    mut d: Diagnostic,
    limit: Limit,
    current: u64,
    needed: Option<u64>,
) -> Diagnostic {
    let current = u32::try_from(current).unwrap_or(u32::MAX);
    if let Some(value) = crate::settings::suggestion(limit, current, needed) {
        d.raise = Some((limit, value));
        return d;
    }
    let top = limit.range().1;
    d.with_hint(match needed {
        Some(n) if n > top => format!("that is more than {} can be set to ({top})", limit.name()),
        _ => format!("{} is at its highest ({top})", limit.name()),
    })
}

fn plural(n: usize, word: &str) -> String {
    if n == 1 {
        format!("{n} {word}")
    } else {
        format!("{n} {word}s")
    }
}

/// The innermost active body. There is always one while code runs.
fn top_frame(frames: &mut [Activation]) -> &mut Activation {
    frames.last_mut().unwrap_or_else(|| unreachable!())
}

/// The value of a number literal (spec §2.2.2), checked against the size limit.
/// The value of a literal, worked out on its first run with this size limit.
fn literal(literal: &Literal, ctx: &Ctx) -> number::Outcome {
    if let Some((limit, value)) = &*literal.value.borrow()
        && *limit == ctx.exact_bits
    {
        return value.clone();
    }
    let value = literal_value(&literal.lit, ctx);
    *literal.value.borrow_mut() = Some((ctx.exact_bits, value.clone()));
    value
}

fn literal_value(lit: &NumberLit, ctx: &Ctx) -> number::Outcome {
    let limit = ctx.exact_bits;
    match lit {
        NumberLit::Decimal {
            int,
            frac,
            exponent,
        } => {
            let e: BigInt = if exponent.is_empty() {
                BigInt::zero()
            } else {
                exponent.parse().unwrap_or_default()
            };
            let e = e - frac.len();
            Number::decimal(&format!("{int}{frac}"), &e, limit)
        }
        NumberLit::Based {
            radix, int, frac, ..
        } => Number::based(*radix, int, frac, limit),
    }
}

impl Machine<'_> {
    /// `_` or `_N`: the result `back` results ago, 1 for the last (spec §3.5).
    fn previous(&self, back: usize, bare: bool, span: Span) -> Result<Quantity, Diagnostic> {
        let results = &self.env.results;
        if let Some(i) = back.checked_sub(1)
            && i < results.len()
        {
            return Ok(results[results.len() - 1 - i].1.clone());
        }
        let name = crate::syntax::render::previous_name(back, bare);
        let hint = if back == 0 {
            "`_1`, or `_`, is the last result".to_owned()
        } else if results.is_empty() {
            "no result yet".to_owned()
        } else if results.len() == super::MAX_RESULTS {
            format!("only the last {} results are kept", super::MAX_RESULTS)
        } else {
            let n = results.len();
            format!(
                "there {} only {n} result{} so far",
                if n == 1 { "is" } else { "are" },
                if n == 1 { "" } else { "s" }
            )
        };
        Err(
            Diagnostic::new(Kind::UnknownVariable, format!("no result `{name}`"), span)
                .with_hint(hint),
        )
    }

    /// `@N`: the result of statement N (spec §3.5).
    fn statement_result(&self, n: u64, span: Span) -> Result<Quantity, Diagnostic> {
        let results = &self.env.results;
        if let Ok(i) = results.binary_search_by_key(&n, |(number, _)| *number) {
            return Ok(results[i].1.clone());
        }
        let hint = if n == 0 {
            "statements are numbered from 1".to_owned()
        } else if n >= self.statement {
            format!("this is statement {}", self.statement)
        } else if n < self.cleared {
            format!("`:reset` at statement {} forgot it", self.cleared)
        } else if results.len() == super::MAX_RESULTS
            && results.front().is_some_and(|(first, _)| n < *first)
        {
            format!("only the last {} results are kept", super::MAX_RESULTS)
        } else {
            format!("statement {n} has no result")
        };
        Err(
            Diagnostic::new(Kind::UnknownVariable, format!("no result `@{n}`"), span)
                .with_hint(hint),
        )
    }

    /// Evaluates the input statement's code.
    pub(crate) fn run(&mut self) -> Result<Quantity, Diagnostic> {
        let mut frames = vec![Activation {
            function: None,
            pc: 0,
            params: Vec::new(),
            locals: vec![None; self.input.locals],
            call_span: Span::new(0, 0),
        }];
        let mut stack: Vec<Quantity> = Vec::new();
        let mut marks: Vec<bool> = Vec::new();
        loop {
            let depth = frames.len();
            let frame = frames.last_mut().unwrap_or_else(|| unreachable!());
            // The running function is held by its own `Rc`, so that `step` can borrow the
            // instruction while it changes the frames (instructions were cloned before).
            let function = frame.function.clone();
            let input: &Code = self.input;
            let code: &Code = function.as_ref().map_or(input, |f| &f.code);
            let Some(instr) = code.instrs.get(frame.pc) else {
                // The body is done: its result is on top of the stack.
                let returned = frames.pop();
                if frames.is_empty() {
                    return stack.pop().ok_or_else(|| {
                        Diagnostic::new(Kind::NotImplemented, "empty result", Span::new(0, 0))
                    });
                }
                drop(returned);
                continue;
            };
            frame.pc += 1;
            if crate::interrupt::requested() {
                return Err(self.interrupted());
            }
            let result = self.step(instr, depth, &mut frames, &mut stack, &mut marks);
            if let Err(failure) = result {
                let d = match failure {
                    Failure::Number(e, span) => number_diagnostic(e, span),
                    Failure::Plain(d) => d,
                };
                // A cancelled statement is reported for the whole statement (spec §6.1).
                if d.kind == Kind::Interrupted {
                    return Err(self.interrupted());
                }
                return Err(self.with_trace(d, &frames));
            }
        }
    }

    fn interrupted(&self) -> Diagnostic {
        let whole = Span::new(0, self.input_source.chars().count());
        Diagnostic::new(Kind::Interrupted, "interrupted", whole)
    }

    /// Adds the call trace (spec §6.2) to a diagnostic raised in the innermost frame.
    fn with_trace(&self, mut d: Diagnostic, frames: &[Activation]) -> Diagnostic {
        if frames.len() <= 1 {
            return d;
        }
        let mut trace = Vec::new();
        let mut span = d.span;
        for frame in frames.iter().rev() {
            let (function, source) = match &frame.function {
                Some(f) => (Some(f.name.clone()), f.source.clone()),
                None => (None, self.input_source.to_owned()),
            };
            trace.push(Frame {
                function,
                source,
                span,
            });
            span = frame.call_span;
        }
        d.trace = trace;
        d
    }

    #[allow(clippy::too_many_lines, reason = "one arm per instruction")]
    fn step(
        &mut self,
        instr: &Instr,
        depth: usize,
        frames: &mut Vec<Activation>,
        stack: &mut Vec<Quantity>,
        marks: &mut Vec<bool>,
    ) -> Step<()> {
        let uc = self.uc;
        let ctx = uc.ctx;
        let pop = |stack: &mut Vec<Quantity>| {
            stack
                .pop()
                .unwrap_or_else(|| Quantity::plain(Number::zero()))
        };
        // The value on top, which an operation replaces with its result in place: a quantity
        // is large, so this saves moving it off the stack and back.
        let top = |stack: &mut Vec<Quantity>| {
            if stack.is_empty() {
                stack.push(Quantity::plain(Number::zero()));
            }
            stack.len() - 1
        };
        match instr {
            &Instr::Literal(ref lit, span) => {
                let mut q = Quantity::plain(num(literal(lit, &ctx), span)?);
                // A based literal sets the output base (spec §3.2.3).
                if let NumberLit::Based { radix, .. } = lit.lit {
                    q.base = Some(radix);
                }
                stack.push(q);
            }
            &Instr::Constant(c) => stack.push(Quantity::plain(match c {
                Const::Pi => Number::pi(),
                Const::Tau => Number::tau(),
                Const::E => Number::e(),
                Const::Phi => num(Number::phi(), Span::new(0, 0))?,
                Const::I => Number::i(),
            })),
            &Instr::Unit(u) => stack.push(Quantity::of_unit(u)),
            &Instr::Quantity(ref lit, ref units, span) => {
                let n = num(literal(lit, &ctx), span)?;
                stack.push(qty(Quantity::literal(&n, units.clone(), &ctx), span)?);
            }
            &Instr::Temperature {
                ref number,
                negative,
                scale,
                span,
            } => {
                let mut t = num(literal(number, &ctx), span)?;
                if negative {
                    t = num(Number::zero().sub(&t, &ctx), span)?;
                }
                let kelvin = num(temperature_to_kelvin(&t, scale, &ctx), span)?;
                let k = Quantity::literal(&kelvin, vec![(quantity::unit("K"), 1)], &ctx);
                let k = qty(k, span)?;
                stack.push(qty(k.convert_temperature(scale), span)?);
            }
            &Instr::ConvertMode(mode) => {
                let v = pop(stack);
                stack.push(v.convert_mode(mode));
            }
            &Instr::ConvertUnits {
                ref number,
                ref units,
                span,
            } => {
                let v = pop(stack);
                let mut target = qty(Quantity::literal(&Number::one(), units.clone(), &ctx), span)?;
                let multiple = match number {
                    Some((lit, text)) => Some((num(literal(lit, &ctx), span)?, text.clone())),
                    None => None,
                };
                if let Some((n, _)) = &multiple {
                    target.value = num(target.value.mul(n, &ctx), span)?;
                }
                stack.push(qty(v.convert(target, multiple), span)?);
            }
            &Instr::ConvertBase(radix, span) => {
                let mut v = pop(stack);
                if !v.is_dimensionless() || !v.units().is_empty() {
                    return Err(Diagnostic::new(
                        Kind::InvalidConversion,
                        "cannot show a value with units in another base",
                        span,
                    )
                    .into());
                }
                v.base = Some(radix);
                stack.push(v);
            }
            &Instr::ConvertTemperature(scale, span) => {
                let v = pop(stack);
                stack.push(qty(v.convert_temperature(scale), span)?);
            }
            &Instr::Param(i) => {
                let frame = top_frame(frames);
                stack.push(frame.params[i].clone());
            }
            &Instr::TakeParam(i) => {
                let frame = top_frame(frames);
                let v = std::mem::replace(&mut frame.params[i], Quantity::plain(Number::zero()));
                stack.push(v);
            }
            &Instr::Local(i) => {
                let frame = top_frame(frames);
                stack.push(
                    frame.locals[i]
                        .clone()
                        .unwrap_or_else(|| Quantity::plain(Number::zero())),
                );
            }
            &Instr::SetLocal(i) => {
                let v = pop(stack);
                top_frame(frames).locals[i] = Some(v);
            }
            &Instr::Global(ref name, span) => {
                if let Some(v) = self.env.vars.get(name.as_str()) {
                    record(&mut self.inputs, frames, || format!("${name}"), v);
                    stack.push(v.clone());
                } else {
                    let mut d = Diagnostic::new(
                        Kind::UnknownVariable,
                        format!("unknown variable `${name}`"),
                        span,
                    );
                    if name == "ans" {
                        d = d.with_hint("no result yet");
                    } else if let Some(s) = closest(name, self.env.vars.keys().map(String::as_str))
                    {
                        d = d.with_hint(format!("did you mean `${s}`?"));
                    }
                    return Err(d.into());
                }
            }
            &Instr::StatementResult(n, span) => {
                let v = self.statement_result(n, span)?;
                record(&mut self.inputs, frames, || format!("@{n}"), &v);
                stack.push(v);
            }
            &Instr::Previous { back, bare, span } => {
                let v = self.previous(back, bare, span)?;
                let name = || crate::syntax::render::previous_name(back, bare);
                record(&mut self.inputs, frames, name, &v);
                stack.push(v);
            }
            &Instr::Neg(span) => {
                let i = top(stack);
                stack[i] = qty(stack[i].neg(&ctx), span)?;
            }
            &Instr::Binary(op, span) => {
                let b = pop(stack);
                let i = top(stack);
                let a = &stack[i];
                let r = match op {
                    BinOp::Add => a.add(&b, &uc),
                    BinOp::Sub => a.sub(&b, &uc),
                    BinOp::Mul => a.mul(&b, &uc),
                    BinOp::Div => a.div(&b, &uc),
                    BinOp::Mod => a.rem(&b, &uc),
                    BinOp::Pow => a.pow(&b, &uc),
                };
                // The base of the first operand that has one (spec §3.2.3).
                let mut r = qty(r, span)?;
                r.base = a.base.or(b.base);
                stack[i] = r;
            }
            &Instr::Factorial(span) => {
                let v = pop(stack);
                let n = qty(v.needs_dimensionless("fact"), span)?;
                let mut r = Quantity::plain(num(n.factorial(&ctx), span)?);
                r.base = v.base;
                stack.push(r);
            }
            &Instr::Compare(op, span) => {
                let b = pop(stack);
                let i = top(stack);
                let a = &stack[i];
                let accept: &[Ordering] = match op {
                    CmpOp::Less => &[Ordering::Less],
                    CmpOp::LessEq => &[Ordering::Less, Ordering::Equal],
                    CmpOp::Greater => &[Ordering::Greater],
                    CmpOp::GreaterEq => &[Ordering::Greater, Ordering::Equal],
                    CmpOp::Equal => &[Ordering::Equal],
                    CmpOp::NotEqual => &[Ordering::Less, Ordering::Greater],
                };
                stack[i] = qty(Quantity::compare(a, &b, accept, &uc), span)?;
            }
            &Instr::Builtin(f, argc, span) => {
                let arguments = stack.split_off(stack.len().saturating_sub(argc));
                let mut v = self.builtin(f, &arguments, span)?;
                // These keep the base of the first argument that has one; the others give a
                // plain number (spec §3.2.3).
                if matches!(
                    f,
                    Func::Abs
                        | Func::Max
                        | Func::Min
                        | Func::Hypot
                        | Func::Floor
                        | Func::Ceil
                        | Func::Trunc
                        | Func::Round
                        | Func::Randi
                        | Func::Randf
                        | Func::Band
                        | Func::Bor
                        | Func::Bxor
                        | Func::Bnot
                        | Func::Shl
                        | Func::Shr
                        | Func::Re
                        | Func::Im
                        | Func::Conj
                ) {
                    v.base = arguments.iter().find_map(|a| a.base);
                } else {
                    v.base = None;
                }
                stack.push(v);
            }
            &Instr::Call {
                ref name,
                argc,
                span,
                name_span,
                suggest_parens,
            } => {
                let Some(function) = self.env.funcs.get(name.as_str()).cloned() else {
                    let mut d = Diagnostic::new(
                        Kind::UnknownFunction,
                        format!("unknown function `#{name}`"),
                        name_span,
                    );
                    let folded = crate::builtins::fold_case(name);
                    if crate::builtins::function(&folded).is_some() {
                        // `#name` is only for user functions (spec §6.1).
                        d = d.with_hint(format!(
                            "`{name}` is a builtin function: write it without `#`, as `{name}(…)`"
                        ));
                    } else if crate::builtins::constant(&folded).is_some() {
                        d = d.with_hint(format!(
                            "`{name}` is a builtin constant: write it without `#`, as `{name}`"
                        ));
                    } else if let Some(s) = closest(name, self.env.funcs.keys().map(String::as_str))
                    {
                        d = d.with_hint(format!("did you mean `#{s}`?"));
                    }
                    return Err(d.into());
                };
                let wanted = function.params.len();
                if argc != wanted {
                    let mut d = Diagnostic::new(
                        Kind::Arity,
                        format!("#{name} takes {}, got {argc}", plural(wanted, "argument")),
                        span,
                    );
                    if suggest_parens {
                        // Placeholders, as for builtins: ``write `#hyp(a, b)` `` (spec §6.1).
                        let params: Vec<String> =
                            ('a'..='z').take(wanted).map(String::from).collect();
                        d = d.with_hint(format!("write `#{name}({})`", params.join(", ")));
                    }
                    return Err(d.into());
                }
                // The input statement is not a call: `depth - 1` calls are active.
                if depth > self.max_depth as usize {
                    // Most often the recursion never stops; raising the limit is the other fix.
                    let d = Diagnostic::new(
                        Kind::RecursionLimit,
                        format!(
                            "recursion limit reached ({} calls deep, limits.call_depth)",
                            self.max_depth
                        ),
                        span,
                    )
                    .with_hint("check that the recursion stops");
                    return Err(raise(d, Limit::CallDepth, u64::from(self.max_depth), None).into());
                }
                crate::usage::call_depth(depth);
                let params = stack.split_off(stack.len().saturating_sub(argc));
                let locals = vec![None; function.code.locals];
                frames.push(Activation {
                    function: Some(function),
                    pc: 0,
                    params,
                    locals,
                    call_span: span,
                });
            }
            &Instr::Jump(target) => {
                top_frame(frames).pc = target;
            }
            &Instr::JumpIfFalse(target, span) => {
                let c = pop(stack);
                let (truth, mark) = num(c.value.truth(&ctx), span)?;
                marks.push(mark);
                if !truth {
                    top_frame(frames).pc = target;
                }
            }
            &Instr::MarkBranch => {
                let mark = marks.pop().unwrap_or(false);
                let mut v = pop(stack);
                v.value = v.value.marked_if(mark);
                stack.push(v);
            }
            &Instr::AndFirst(target, span) | &Instr::OrFirst(target, span) => {
                let is_and = matches!(instr, Instr::AndFirst(..));
                let a = pop(stack);
                let (truth, mark) = num(a.value.truth(&ctx), span)?;
                if truth == is_and {
                    marks.push(mark);
                } else {
                    let v = Number::integer(i32::from(truth)).marked_if(mark);
                    stack.push(Quantity::plain(v));
                    top_frame(frames).pc = target;
                }
            }
            &Instr::LogicSecond(span) => {
                let b = pop(stack);
                let (truth, mark) = num(b.value.truth(&ctx), span)?;
                let first = marks.pop().unwrap_or(false);
                let v = Number::integer(i32::from(truth)).marked_if(mark || first);
                stack.push(Quantity::plain(v));
            }
            &Instr::Fail(kind, ref message, span) => {
                return Err(Diagnostic::new(kind, message, span).into());
            }
        }
        Ok(())
    }

    #[allow(clippy::too_many_lines, reason = "one arm per builtin")]
    fn builtin(&mut self, f: Func, args: &[Quantity], span: Span) -> Step<Quantity> {
        let uc = self.uc;
        let ctx = uc.ctx;
        let name = f.names()[0];
        let plain = |i: usize| qty(args[i].needs_dimensionless(name), span);
        let one = |op: fn(&Number, &Ctx) -> number::Outcome| -> Step<Quantity> {
            let x = plain(0)?;
            Ok(Quantity::plain(num(op(x, &ctx), span)?))
        };
        let v = match f {
            Func::Not => {
                let (truth, mark) = num(args[0].value.truth(&ctx), span)?;
                Quantity::plain(Number::integer(i32::from(!truth)).marked_if(mark))
            }
            Func::Sqrt => qty(args[0].root(2, &uc), span)?,
            Func::Cbrt => qty(args[0].root(3, &uc), span)?,
            Func::Exp => one(Number::exp)?,
            Func::Ln => one(Number::ln)?,
            Func::Log => one(Number::log10)?,
            Func::Log2 => one(Number::log2)?,
            Func::Hypot => qty(args[0].hypot(&args[1], &uc), span)?,
            Func::Sin => one(Number::sin)?,
            Func::Cos => one(Number::cos)?,
            Func::Tan => one(Number::tan)?,
            Func::Asin => one(Number::asin)?,
            Func::Acos => one(Number::acos)?,
            Func::Atan => one(Number::atan)?,
            Func::Atan2 => {
                let (y, x) = (plain(0)?, plain(1)?);
                Quantity::plain(num(Number::atan2(y, x, &ctx), span)?)
            }
            Func::Sinh => one(Number::sinh)?,
            Func::Cosh => one(Number::cosh)?,
            Func::Tanh => one(Number::tanh)?,
            Func::Abs => qty(args[0].abs(&ctx), span)?,
            Func::Floor => qty(args[0].round_with(Number::floor, &uc), span)?,
            Func::Ceil => qty(args[0].round_with(Number::ceil, &uc), span)?,
            Func::Trunc => qty(args[0].round_with(Number::trunc, &uc), span)?,
            Func::Round => qty(args[0].round_with(Number::round, &uc), span)?,
            Func::Sign => Quantity::plain(num(args[0].value.sign(&ctx), span)?),
            Func::Fact => one(Number::factorial)?,
            Func::Max => qty(Quantity::extreme(args, Ordering::Greater, name, &uc), span)?,
            Func::Min => qty(Quantity::extreme(args, Ordering::Less, name, &uc), span)?,
            Func::Randf => self.randf(&args[0], &args[1], span)?,
            Func::Randi => self.randi(&args[0], &args[1], span)?,
            Func::Band | Func::Bor | Func::Bxor | Func::Bnot | Func::Shl | Func::Shr => {
                let mut values = Vec::with_capacity(args.len());
                for i in 0..args.len() {
                    values.push(plain(i)?.clone());
                }
                Quantity::plain(self.bitwise(f, &values, span)?)
            }
            // Complex numbers (spec §4.2.6): the parts keep the units; the angle does not.
            Func::Re => args[0].with_number(args[0].value.re()),
            Func::Im => args[0].with_number(args[0].value.im()),
            Func::Conj => args[0].with_number(args[0].value.conj()),
            Func::Arg => Quantity::plain(num(args[0].value.arg(&ctx), span)?),
            Func::Cis => one(Number::cis)?,
            // Compiled to jumps.
            Func::If | Func::And | Func::Or => unreachable!(),
        };
        Ok(v)
    }

    fn range_error(name: &str, a: &Quantity, b: &Quantity, ctx: &Ctx, span: Span) -> Failure {
        Failure::Plain(Diagnostic::new(
            Kind::Domain,
            format!(
                "{name} needs a non-empty range, got [{}, {}]",
                display::brief(a, ctx),
                display::brief(b, ctx)
            ),
            span,
        ))
    }

    /// A uniform integer in [0, n), n > 0.
    fn below(rng: &mut super::Rng, n: &BigInt) -> BigInt {
        let bits = n.bits();
        loop {
            let mut r = BigInt::zero();
            let mut have = 0;
            while have < bits {
                r = (r << 64) + rng.next_u64();
                have += 64;
            }
            let r = r >> by(have - bits);
            if r < *n {
                return r;
            }
        }
    }

    /// a + (b − a)·k/2^64, k uniform in [0, 2^64] (spec §4.2.5); equal dimensions, the display
    /// of `a` (spec §7.6).
    #[allow(clippy::many_single_char_names, reason = "the spec's names")]
    fn randf(&mut self, a: &Quantity, b: &Quantity, span: Span) -> Step<Quantity> {
        let uc = self.uc;
        let ctx = uc.ctx;
        let c = qty(Quantity::compare(a, b, &[Ordering::Greater], &uc), span)?.value;
        if c.as_rational().is_some_and(One::is_one) {
            return Err(Self::range_error("randf", a, b, &ctx, span));
        }
        let k = Self::below(self.rng, &((BigInt::one() << 64) + 1));
        let fraction = Number::rational(BigRational::new(k, BigInt::one() << 64));
        let width = num(b.value.sub(&a.value, &ctx), span)?;
        let v = num(
            a.value.add(&num(width.mul(&fraction, &ctx), span)?, &ctx),
            span,
        )?;
        let mut q = a.clone();
        q.value = v.marked_if(c.is_marked());
        Ok(q)
    }

    /// A uniform integer in [⌈a⌉, ⌊b⌋] in the display unit of `a` (spec §4.2.5, §7.6).
    #[allow(clippy::many_single_char_names, reason = "the spec's names")]
    fn randi(&mut self, a: &Quantity, b: &Quantity, span: Span) -> Step<Quantity> {
        let uc = self.uc;
        let ctx = uc.ctx;
        let rng = &mut *self.rng;
        let mut empty = false;
        let mut pick = |lo: &Number, hi: &Number| -> Result<Number, quantity::Error> {
            let lo = lo.ceil(&ctx)?;
            let hi = hi.floor(&ctx)?;
            let mark = lo.is_marked() || hi.is_marked();
            let (Some(l), Some(h)) = (lo.as_rational(), hi.as_rational()) else {
                unreachable!("floor and ceil give integers")
            };
            let (l, h) = (l.to_integer(), h.to_integer());
            if l > h {
                empty = true;
                return Ok(Number::zero());
            }
            let n = &h - &l + 1;
            Ok(Number::integer(Self::below(rng, &n) + l).marked_if(mark))
        };
        let q = qty(Quantity::randi_with(a, b, &mut pick, &uc), span)?;
        if empty {
            return Err(Self::range_error("randi", a, b, &ctx, span));
        }
        Ok(q)
    }

    /// The bitwise functions on integers of any size (spec §4.2.6).
    fn bitwise(&mut self, f: Func, args: &[Number], span: Span) -> Step<Number> {
        let ctx = self.uc.ctx;
        let name = f.names()[0];
        let mut mark = false;
        let mut values = Vec::with_capacity(args.len());
        for arg in args {
            match num(arg.to_integer(&ctx), span)? {
                Some((n, m)) => {
                    mark |= m || arg.is_marked();
                    values.push(n);
                }
                None => {
                    return Err(Failure::Plain(Diagnostic::new(
                        Kind::Domain,
                        format!("{name} needs integers, got {}", arg.brief(&ctx)),
                        span,
                    )));
                }
            }
        }
        let shift = |values: &[BigInt]| -> Step<u64> {
            if values[1].is_negative() {
                return Err(Failure::Plain(Diagnostic::new(
                    Kind::Domain,
                    format!("{name} needs a non-negative shift, got {}", values[1]),
                    span,
                )));
            }
            Ok(values[1].to_u64().unwrap_or(u64::MAX))
        };
        let fold =
            |op: fn(BigInt, &BigInt) -> BigInt| values[1..].iter().fold(values[0].clone(), op);
        let r = match f {
            Func::Band => fold(|a, b| a & b),
            Func::Bor => fold(|a, b| a | b),
            Func::Bxor => fold(|a, b| a ^ b),
            Func::Bnot => -&values[0] - 1,
            Func::Shl => {
                let n = shift(&values)?;
                if values[0].is_zero() {
                    BigInt::zero()
                } else {
                    let bits = values[0].bits().saturating_add(n);
                    if bits > ctx.exact_bits {
                        return Err(Failure::Number(
                            number::Error::SizeLimit {
                                limit: ctx.exact_bits,
                                needed: Some(bits),
                            },
                            span,
                        ));
                    }
                    crate::usage::exact_size(bits);
                    &values[0] << by(n)
                }
            }
            Func::Shr => {
                let n = shift(&values)?;
                if n >= values[0].bits() {
                    if values[0].is_negative() {
                        -BigInt::one()
                    } else {
                        BigInt::zero()
                    }
                } else {
                    &values[0] >> by(n)
                }
            }
            _ => unreachable!(),
        };
        Ok(Number::integer(r).marked_if(mark))
    }
}
