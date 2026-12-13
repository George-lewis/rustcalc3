//! Runs compiled code (spec §3.3, §3.6): a loop with an explicit value stack and call stack.

use super::compile::{BinOp, Code, Instr};
use super::{Env, Function};
use crate::builtins::{Const, Func};
use crate::diag::{Diagnostic, Frame, Kind, Span};
use crate::number::{self, Ctx, Number};
use crate::syntax::ast::CmpOp;
use crate::syntax::suggest::closest;
use crate::syntax::token::NumberLit;
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};
use rand::Rng as _;
use rand_chacha::ChaCha8Rng;
use std::cmp::Ordering;
use std::rc::Rc;

/// Everything evaluation reads, and the random number generator it advances.
pub(crate) struct Machine<'a> {
    pub env: &'a Env,
    pub ctx: Ctx,
    pub max_depth: u32,
    pub rng: &'a mut ChaCha8Rng,
    /// The input statement's code and source (the outermost frame).
    pub input: &'a Code,
    pub input_source: &'a str,
}

/// An active body: the input statement, or a user function call.
struct Activation {
    function: Option<Rc<Function>>,
    pc: usize,
    params: Vec<Number>,
    locals: Vec<Option<Number>>,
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

/// The diagnostic for a number error (spec §6.1).
pub(crate) fn number_diagnostic(error: number::Error, span: Span) -> Diagnostic {
    let message = error.message();
    match error {
        number::Error::SizeLimit(_) => Diagnostic::new(Kind::SizeLimit, message, span)
            .with_hint(":set exact_bits to raise the limit"),
        number::Error::Domain { note, .. } => {
            let d = Diagnostic::new(Kind::Domain, message, span);
            match note {
                Some(note) => d.with_hint(note),
                None => d,
            }
        }
        number::Error::Undecidable(_) => Diagnostic::new(Kind::Undecidable, message, span)
            .with_hint(":set compare tolerant to accept an approximate decision"),
        number::Error::TooComplex(_) => Diagnostic::new(Kind::TooComplex, message, span)
            .with_hint("simplify the expression, or use fewer nested steps"),
    }
}

fn plural(n: usize, word: &str) -> String {
    if n == 1 {
        format!("{n} {word}")
    } else {
        format!("{n} {word}s")
    }
}

impl Machine<'_> {
    /// Evaluates the input statement's code.
    pub(crate) fn run(&mut self) -> Result<Number, Diagnostic> {
        let mut frames = vec![Activation {
            function: None,
            pc: 0,
            params: Vec::new(),
            locals: vec![None; self.input.locals],
            call_span: Span::new(0, 0),
        }];
        let mut stack: Vec<Number> = Vec::new();
        let mut marks: Vec<bool> = Vec::new();
        loop {
            let depth = frames.len();
            let frame = frames.last_mut().unwrap_or_else(|| unreachable!());
            let code: &Code = match &frame.function {
                Some(f) => &f.code,
                None => self.input,
            };
            let Some(instr) = code.instrs.get(frame.pc).cloned() else {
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
            let result = self.step(instr, depth, &mut frames, &mut stack, &mut marks);
            if let Err(failure) = result {
                let d = match failure {
                    Failure::Number(e, span) => number_diagnostic(e, span),
                    Failure::Plain(d) => d,
                };
                return Err(self.with_trace(d, &frames));
            }
        }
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
        instr: Instr,
        depth: usize,
        frames: &mut Vec<Activation>,
        stack: &mut Vec<Number>,
        marks: &mut Vec<bool>,
    ) -> Step<()> {
        let ctx = self.ctx;
        let pop = |stack: &mut Vec<Number>| stack.pop().unwrap_or_else(Number::zero);
        match instr {
            Instr::Literal(lit, span) => {
                let limit = ctx.exact_bits;
                let value = match &lit {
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
                };
                stack.push(num(value, span)?);
            }
            Instr::Constant(c) => stack.push(match c {
                Const::Pi => Number::pi(),
                Const::Tau => Number::tau(),
                Const::E => Number::e(),
                Const::Phi => num(Number::phi(), Span::new(0, 0))?,
            }),
            Instr::Param(i) => {
                let frame = frames.last().unwrap_or_else(|| unreachable!());
                stack.push(frame.params[i].clone());
            }
            Instr::Local(i) => {
                let frame = frames.last().unwrap_or_else(|| unreachable!());
                stack.push(frame.locals[i].clone().unwrap_or_else(Number::zero));
            }
            Instr::SetLocal(i) => {
                let v = pop(stack);
                frames.last_mut().unwrap_or_else(|| unreachable!()).locals[i] = Some(v);
            }
            Instr::Global(name, span) => {
                if let Some(v) = self.env.vars.get(&name) {
                    stack.push(v.clone());
                } else {
                    let mut d = Diagnostic::new(
                        Kind::UnknownVariable,
                        format!("unknown variable `${name}`"),
                        span,
                    );
                    if name == "ans" {
                        d = d.with_hint("no result yet");
                    } else if let Some(s) = closest(&name, self.env.vars.keys().map(String::as_str))
                    {
                        d = d.with_hint(format!("did you mean `${s}`?"));
                    }
                    return Err(d.into());
                }
            }
            Instr::Neg(span) => {
                let v = pop(stack);
                stack.push(num(Number::zero().sub(&v, &ctx), span)?);
            }
            Instr::Binary(op, span) => {
                let b = pop(stack);
                let a = pop(stack);
                let r = match op {
                    BinOp::Add => a.add(&b, &ctx),
                    BinOp::Sub => a.sub(&b, &ctx),
                    BinOp::Mul => a.mul(&b, &ctx),
                    BinOp::Div => a.div(&b, &ctx),
                    BinOp::Mod => a.rem(&b, &ctx),
                    BinOp::Pow => a.pow(&b, &ctx),
                };
                stack.push(num(r, span)?);
            }
            Instr::Factorial(span) => {
                let v = pop(stack);
                stack.push(num(v.factorial(&ctx), span)?);
            }
            Instr::Compare(op, span) => {
                let b = pop(stack);
                let a = pop(stack);
                let accept: &[Ordering] = match op {
                    CmpOp::Less => &[Ordering::Less],
                    CmpOp::LessEq => &[Ordering::Less, Ordering::Equal],
                    CmpOp::Greater => &[Ordering::Greater],
                    CmpOp::GreaterEq => &[Ordering::Greater, Ordering::Equal],
                    CmpOp::Equal => &[Ordering::Equal],
                    CmpOp::NotEqual => &[Ordering::Less, Ordering::Greater],
                };
                stack.push(num(Number::compare(&a, &b, accept, &ctx), span)?);
            }
            Instr::Builtin(f, argc, span) => {
                let arguments = stack.split_off(stack.len().saturating_sub(argc));
                let v = self.builtin(f, &arguments, span)?;
                stack.push(v);
            }
            Instr::Call {
                name,
                argc,
                span,
                name_span,
                suggest_parens,
            } => {
                let Some(function) = self.env.funcs.get(&name).cloned() else {
                    let mut d = Diagnostic::new(
                        Kind::UnknownFunction,
                        format!("unknown function `#{name}`"),
                        name_span,
                    );
                    if let Some(s) = closest(&name, self.env.funcs.keys().map(String::as_str)) {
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
                    return Err(Diagnostic::new(
                        Kind::RecursionLimit,
                        format!("recursion limit reached ({} calls deep)", self.max_depth),
                        span,
                    )
                    .into());
                }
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
            Instr::Jump(target) => {
                frames.last_mut().unwrap_or_else(|| unreachable!()).pc = target;
            }
            Instr::JumpIfFalse(target, span) => {
                let c = pop(stack);
                let (truth, mark) = num(c.truth(&ctx), span)?;
                marks.push(mark);
                if !truth {
                    frames.last_mut().unwrap_or_else(|| unreachable!()).pc = target;
                }
            }
            Instr::MarkBranch => {
                let mark = marks.pop().unwrap_or(false);
                let v = pop(stack);
                stack.push(v.marked_if(mark));
            }
            Instr::AndFirst(target, span) | Instr::OrFirst(target, span) => {
                let is_and = matches!(instr, Instr::AndFirst(..));
                let a = pop(stack);
                let (truth, mark) = num(a.truth(&ctx), span)?;
                if truth == is_and {
                    marks.push(mark);
                } else {
                    stack.push(Number::integer(i32::from(truth)).marked_if(mark));
                    frames.last_mut().unwrap_or_else(|| unreachable!()).pc = target;
                }
            }
            Instr::LogicSecond(span) => {
                let b = pop(stack);
                let (truth, mark) = num(b.truth(&ctx), span)?;
                let first = marks.pop().unwrap_or(false);
                stack.push(Number::integer(i32::from(truth)).marked_if(mark || first));
            }
            Instr::Unsupported(what, span) => {
                return Err(Diagnostic::new(Kind::NotImplemented, what, span).into());
            }
        }
        Ok(())
    }

    #[allow(clippy::too_many_lines, reason = "one arm per builtin")]
    fn builtin(&mut self, f: Func, args: &[Number], span: Span) -> Step<Number> {
        let ctx = self.ctx;
        let one = |op: fn(&Number, &Ctx) -> number::Outcome| num(op(&args[0], &ctx), span);
        let v = match f {
            Func::Not => {
                let (truth, mark) = num(args[0].truth(&ctx), span)?;
                Number::integer(i32::from(!truth)).marked_if(mark)
            }
            Func::Sqrt => one(Number::sqrt)?,
            Func::Cbrt => one(Number::cbrt)?,
            Func::Exp => one(Number::exp)?,
            Func::Ln => one(Number::ln)?,
            Func::Log => one(Number::log10)?,
            Func::Log2 => one(Number::log2)?,
            Func::Hypot => num(args[0].hypot(&args[1], &ctx), span)?,
            Func::Sin => one(Number::sin)?,
            Func::Cos => one(Number::cos)?,
            Func::Tan => one(Number::tan)?,
            Func::Asin => one(Number::asin)?,
            Func::Acos => one(Number::acos)?,
            Func::Atan => one(Number::atan)?,
            Func::Atan2 => num(Number::atan2(&args[0], &args[1], &ctx), span)?,
            Func::Sinh => one(Number::sinh)?,
            Func::Cosh => one(Number::cosh)?,
            Func::Tanh => one(Number::tanh)?,
            Func::Abs => one(Number::abs)?,
            Func::Floor => one(Number::floor)?,
            Func::Ceil => one(Number::ceil)?,
            Func::Trunc => one(Number::trunc)?,
            Func::Round => one(Number::round)?,
            Func::Sign => one(Number::sign)?,
            Func::Fact => one(Number::factorial)?,
            Func::Max => num(Number::extreme(args, Ordering::Greater, &ctx), span)?,
            Func::Min => num(Number::extreme(args, Ordering::Less, &ctx), span)?,
            Func::Randf => self.randf(&args[0], &args[1], span)?,
            Func::Randi => self.randi(&args[0], &args[1], span)?,
            Func::Band | Func::Bor | Func::Bxor | Func::Bnot | Func::Shl | Func::Shr => {
                self.bitwise(f, args, span)?
            }
            // Compiled to jumps.
            Func::If | Func::And | Func::Or => unreachable!(),
        };
        Ok(v)
    }

    fn range_error(name: &str, a: &Number, b: &Number, ctx: &Ctx, span: Span) -> Failure {
        Failure::Plain(Diagnostic::new(
            Kind::Domain,
            format!(
                "{name} needs a non-empty range, got [{}, {}]",
                a.brief(ctx),
                b.brief(ctx)
            ),
            span,
        ))
    }

    /// A uniform integer in [0, n), n > 0.
    fn below(&mut self, n: &BigInt) -> BigInt {
        let bits = n.bits();
        loop {
            let mut r = BigInt::zero();
            let mut have = 0;
            while have < bits {
                r = (r << 64u32) + self.rng.next_u64();
                have += 64;
            }
            let r = r >> (have - bits);
            if r < *n {
                return r;
            }
        }
    }

    /// a + (b − a)·k/2^64, k uniform in [0, 2^64] (spec §4.2.5).
    #[allow(clippy::many_single_char_names, reason = "the spec's names")]
    fn randf(&mut self, a: &Number, b: &Number, span: Span) -> Step<Number> {
        let ctx = self.ctx;
        let c = num(
            number::Number::compare(a, b, &[Ordering::Greater], &ctx),
            span,
        )?;
        if c.as_rational().is_some_and(One::is_one) {
            return Err(Self::range_error("randf", a, b, &ctx, span));
        }
        let k = self.below(&((BigInt::one() << 64u32) + 1));
        let fraction = Number::rational(BigRational::new(k, BigInt::one() << 64u32));
        let width = num(b.sub(a, &ctx), span)?;
        let v = num(a.add(&num(width.mul(&fraction, &ctx), span)?, &ctx), span)?;
        Ok(v.marked_if(c.is_marked()))
    }

    /// A uniform integer in [⌈a⌉, ⌊b⌋] (spec §4.2.5).
    #[allow(clippy::many_single_char_names, reason = "the spec's names")]
    fn randi(&mut self, a: &Number, b: &Number, span: Span) -> Step<Number> {
        let ctx = self.ctx;
        let lo = num(a.ceil(&ctx), span)?;
        let hi = num(b.floor(&ctx), span)?;
        let mark = lo.is_marked() || hi.is_marked();
        let (Some(l), Some(h)) = (lo.as_rational(), hi.as_rational()) else {
            unreachable!("floor and ceil give integers")
        };
        let (l, h) = (l.to_integer(), h.to_integer());
        if l > h {
            return Err(Self::range_error("randi", a, b, &ctx, span));
        }
        let n = &h - &l + 1;
        let r = self.below(&n) + l;
        Ok(Number::integer(r).marked_if(mark))
    }

    /// The bitwise functions on integers of any size (spec §4.2.6).
    fn bitwise(&mut self, f: Func, args: &[Number], span: Span) -> Step<Number> {
        let ctx = self.ctx;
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
                            number::Error::SizeLimit(ctx.exact_bits),
                            span,
                        ));
                    }
                    &values[0] << n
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
                    &values[0] >> n
                }
            }
            _ => unreachable!(),
        };
        Ok(Number::integer(r).marked_if(mark))
    }
}
