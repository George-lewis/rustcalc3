//! Canonical rendering: the echo (spec §2.7, §7.5.4).

use super::ast::{
    Binding, Body, BodyStyle, Call, Callee, Chain, ChainOp, CmpOp, Expr, ExprKind, MulStyle,
    PowerStyle, Sign, Stmt, Target, UnitFactor, UnitUse,
};
use super::token::NumberLit;
use crate::builtins::{Const, Func};
use crate::number::big::BigInt;
use std::fmt;

/// What a piece of rendered text is (spec §2.7). Front ends use it to choose a colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Role {
    Number,
    Operator,
    Function,
    Constant,
    Variable,
    Unit,
    Keyword,
    Paren,
    /// Commas, semicolons and spaces.
    Punctuation,
}

/// A piece of rendered text with its role.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Segment {
    pub role: Role,
    pub text: String,
}

/// Rendered text, in pieces. Its [`Display`](fmt::Display) form is the plain text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rendered(pub Vec<Segment>);

impl fmt::Display for Rendered {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for segment in &self.0 {
            f.write_str(&segment.text)?;
        }
        Ok(())
    }
}

/// The echo of a statement, or `None` for statements that have none (empty lines, commands,
/// list commands).
pub(crate) fn statement(stmt: &Stmt) -> Option<Rendered> {
    let mut out = Out::default();
    match stmt {
        Stmt::Empty | Stmt::Command(_) | Stmt::ListVars | Stmt::ListFuncs => return None,
        Stmt::Assign { name, body, .. } => {
            out.push(Role::Variable, format!("${name}"));
            out.op(" = ");
            out.body(body);
        }
        Stmt::Define {
            name, params, body, ..
        } => {
            out.signature(name, params.iter().map(|(p, _)| p.as_str()));
            out.op(" = ");
            out.body(body);
        }
        Stmt::Expr(body) => out.body(body),
        // The settings are shown below the result, not in the echo (spec §2.5.3).
        Stmt::With { stmt, .. } => return statement(stmt),
    }
    Some(Rendered(out.segments))
}

/// The settings of a `with` clause as `:set` lists them: `precision 3, display fraction`.
pub(crate) fn settings(settings: &[crate::settings::Setting]) -> Rendered {
    let mut out = Out::default();
    for (i, setting) in settings.iter().enumerate() {
        if i > 0 {
            out.push(Role::Punctuation, ", ");
        }
        let (name, value) = setting.parts();
        out.push(Role::Keyword, name);
        out.push(Role::Punctuation, " ");
        let role = if value.starts_with(|c: char| c.is_ascii_digit()) {
            Role::Number
        } else {
            Role::Keyword
        };
        out.push(role, value);
    }
    Rendered(out.segments)
}

/// The plain-text rendering of an expression.
pub(crate) fn expr_text(expr: &Expr) -> String {
    let mut out = Out::default();
    out.expr(expr);
    Rendered(out.segments).to_string()
}

#[derive(Default)]
struct Out {
    segments: Vec<Segment>,
}

impl Out {
    fn push(&mut self, role: Role, text: impl Into<String>) {
        self.segments.push(Segment {
            role,
            text: text.into(),
        });
    }

    /// An operator with its spaces: `" + "`.
    fn op(&mut self, text: &str) {
        let trimmed = text.trim();
        if text.starts_with(' ') {
            self.push(Role::Punctuation, " ");
        }
        self.push(Role::Operator, trimmed);
        if text.ends_with(' ') {
            self.push(Role::Punctuation, " ");
        }
    }

    fn space(&mut self) {
        self.push(Role::Punctuation, " ");
    }

    fn signature<'a>(&mut self, name: &str, params: impl Iterator<Item = &'a str>) {
        self.push(Role::Function, format!("#{name}"));
        self.push(Role::Paren, "(");
        for (i, p) in params.enumerate() {
            if i > 0 {
                self.push(Role::Punctuation, ", ");
            }
            self.push(Role::Variable, format!("${p}"));
        }
        self.push(Role::Paren, ")");
    }

    fn binding(&mut self, binding: &Binding) {
        self.push(Role::Variable, format!("${}", binding.name));
        self.op(" = ");
        self.expr(&binding.value);
    }

    fn body(&mut self, body: &Body) {
        match body.style {
            BodyStyle::Plain => self.expr(&body.result),
            BodyStyle::Where => {
                self.expr(&body.result);
                self.space();
                self.push(Role::Keyword, "where");
                self.space();
                for (i, b) in body.bindings.iter().enumerate() {
                    if i > 0 {
                        self.push(Role::Punctuation, ", ");
                    }
                    self.binding(b);
                }
            }
            BodyStyle::Block => {
                self.push(Role::Paren, "{");
                self.space();
                for b in &body.bindings {
                    self.binding(b);
                    self.push(Role::Punctuation, "; ");
                }
                self.expr(&body.result);
                self.space();
                self.push(Role::Paren, "}");
            }
        }
    }

    fn expr(&mut self, expr: &Expr) {
        match &expr.kind {
            ExprKind::Number(lit) => self.push(Role::Number, literal(lit)),
            ExprKind::Quantity(q) => {
                self.push(Role::Number, literal(&q.number));
                self.units(&q.units, !is_one(&q.number));
            }
            ExprKind::Unit(u) => self.push(Role::Unit, unit_text(u, false)),
            ExprKind::Constant(c) => self.push(Role::Constant, constant(*c)),
            ExprKind::Variable(name) => self.push(Role::Variable, format!("${name}")),
            ExprKind::StatementResult(n) => self.push(Role::Variable, format!("@{n}")),
            ExprKind::Previous { back, bare } => {
                self.push(Role::Variable, previous_name(*back, *bare));
            }
            ExprKind::Group(inner) => {
                self.push(Role::Paren, "(");
                self.expr(inner);
                self.push(Role::Paren, ")");
            }
            ExprKind::Call(call) => self.call(call),
            ExprKind::Prefix { op, operand } => {
                self.push(
                    Role::Operator,
                    match op {
                        Sign::Plus => "+",
                        Sign::Minus => "-",
                    },
                );
                self.expr(operand);
            }
            ExprKind::Factorial { operand, count } => {
                self.expr(operand);
                self.push(Role::Operator, "!".repeat(*count as usize));
            }
            ExprKind::Power {
                base,
                exponent,
                style,
            } => {
                self.expr(base);
                match superscript_of(exponent) {
                    Some(text) if shown_as_superscript(base, exponent, *style) => {
                        let role = if matches!(base.kind, ExprKind::Unit(_)) {
                            Role::Unit
                        } else {
                            Role::Operator
                        };
                        self.push(role, text);
                    }
                    _ => {
                        self.push(Role::Operator, "^");
                        self.expr(exponent);
                    }
                }
            }
            ExprKind::Chain(chain) => self.chain(chain),
            ExprKind::Compare(c) => {
                self.expr(&c.lhs);
                self.op(match c.op {
                    CmpOp::Less => " < ",
                    CmpOp::LessEq => " ≤ ",
                    CmpOp::Greater => " > ",
                    CmpOp::GreaterEq => " ≥ ",
                    CmpOp::Equal => " == ",
                    CmpOp::NotEqual => " ≠ ",
                });
                self.expr(&c.rhs);
            }
            ExprKind::Convert(c) => {
                self.expr(&c.value);
                self.space();
                self.push(Role::Keyword, "to");
                self.space();
                self.target(&c.target);
            }
        }
    }

    fn chain(&mut self, chain: &Chain) {
        self.expr(&chain.first);
        let mut previous = &chain.first;
        // Whether `previous` is a factor of a product, and not a divisor (`1 ÷ 2π`
        // would read as 1 ÷ (2π)).
        let mut factor = true;
        for link in &chain.rest {
            match (link.op, link.style) {
                (ChainOp::Mul, MulStyle::Implicit)
                    if starts_with_unit(&link.operand) && !ends_with_literal(previous) =>
                {
                    self.space();
                }
                // A coefficient next to a constant or a root, as in maths: `2π`, `3√(2)`,
                // `2 e` (spec §2.7 rule 2).
                (ChainOp::Mul, _) if factor && is_coefficient(previous) => {
                    if let Some(spaced) = coefficient_target(&link.operand) {
                        if spaced {
                            self.space();
                        }
                    } else {
                        self.op(" × ");
                    }
                }
                (ChainOp::Add, _) => self.op(" + "),
                (ChainOp::Sub, _) => self.op(" - "),
                (ChainOp::Mul, _) => self.op(" × "),
                (ChainOp::Div, _) => self.op(" ÷ "),
                (ChainOp::Mod, _) => self.op(" % "),
            }
            self.expr(&link.operand);
            factor = link.op == ChainOp::Mul;
            previous = &link.operand;
        }
    }

    fn call(&mut self, call: &Call) {
        match &call.callee {
            Callee::Builtin(f) => {
                let name = f.names()[0];
                self.push(Role::Function, if name == "sqrt" { "√" } else { name });
            }
            Callee::User(name) => self.push(Role::Function, format!("#{name}")),
        }
        // Paren-less and bare calls are shown with parentheses (spec §2.7 rule 3).
        self.push(Role::Paren, "(");
        for (i, arg) in call.args.iter().enumerate() {
            if i > 0 {
                self.push(Role::Punctuation, ", ");
            }
            self.expr(arg);
        }
        self.push(Role::Paren, ")");
    }

    /// A unit sequence after a number (or alone, in a target).
    fn units(&mut self, units: &[UnitFactor], plural: bool) {
        let degree_only = matches!(units.first(), Some(u) if u.unit.written == "°");
        if !degree_only {
            self.space();
        }
        self.unit_seq(units, plural);
    }

    fn unit_seq(&mut self, units: &[UnitFactor], plural: bool) {
        let mut text = String::new();
        for (i, f) in units.iter().enumerate() {
            if i > 0 {
                text.push(if f.divide { '/' } else { '·' });
            }
            text.push_str(&unit_text(&f.unit, plural && i == 0));
            if let Some(power) = &f.power {
                text.push_str(&superscript(power.negative, &power.digits));
            }
        }
        self.push(Role::Unit, text);
    }

    fn target(&mut self, target: &Target) {
        let word = match target {
            Target::Written => "written",
            Target::Best => "best",
            Target::Base => "base",
            Target::Hex => "hex",
            Target::Oct => "oct",
            Target::Bin => "bin",
            Target::Dec => "dec",
            Target::Radix(n) => {
                self.push(Role::Keyword, "radix");
                self.space();
                self.push(Role::Number, n.to_string());
                return;
            }
            Target::Units { number, units } => {
                match number {
                    Some(n) => {
                        self.push(Role::Number, literal(n));
                        self.units(units, !is_one(n));
                    }
                    None => self.unit_seq(units, false),
                }
                return;
            }
        };
        self.push(Role::Keyword, word);
    }
}

fn constant(c: Const) -> &'static str {
    match c {
        Const::Pi => "π",
        Const::Tau => "τ",
        Const::E => "e",
        Const::Phi => "φ",
        Const::I => "i",
    }
}

/// How a unit word is shown (spec §7.5.4): symbols as written, except that a temperature scale
/// is always `°C` or `°F`; long names as the symbol, or spelled out for uncommon prefixed units
/// (§7.5.3).
fn unit_text(u: &UnitUse, plural: bool) -> String {
    let unit = u.unit();
    if unit.unit.def().temperature {
        unit.symbol()
    } else if !u.word.long {
        u.written.clone()
    } else if unit.shown_as_symbol() {
        unit.symbol()
    } else {
        unit.long_name(plural).unwrap_or_else(|| unit.symbol())
    }
}

pub(crate) fn superscript(negative: bool, digits: &str) -> String {
    const SUPERSCRIPT: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
    let trimmed = digits.trim_start_matches('0');
    let digits = if trimmed.is_empty() { "0" } else { trimmed };
    let mut out = String::new();
    if negative {
        out.push('⁻');
    }
    for d in digits.bytes() {
        out.push(SUPERSCRIPT[usize::from(d - b'0')]);
    }
    out
}

/// The superscript form of an integer exponent (`2`, `-2`), if it is one.
fn superscript_of(exponent: &Expr) -> Option<String> {
    let (negative, number) = match &exponent.kind {
        ExprKind::Prefix {
            op: Sign::Minus,
            operand,
        } => (true, operand.as_ref()),
        _ => (false, exponent),
    };
    // Any decimal literal whose value is a whole number in fixed notation: `2`, `2.0`, `1e3`.
    match &number.kind {
        ExprKind::Number(lit @ NumberLit::Decimal { .. }) => {
            let text = literal(lit);
            text.bytes()
                .all(|b| b.is_ascii_digit())
                .then(|| superscript(negative, &text))
        }
        _ => None,
    }
}

/// True if `expr` is a decimal number, possibly signed, that can be shown as a coefficient.
fn is_coefficient(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Number(NumberLit::Decimal { .. }) => true,
        ExprKind::Prefix { operand, .. } => {
            matches!(&operand.kind, ExprKind::Number(NumberLit::Decimal { .. }))
        }
        _ => false,
    }
}

/// If the rendering of `expr` starts with a constant or `√`, so that a coefficient can be shown
/// next to it: `Some(true)` when a space is needed (before `e`, which would otherwise read as an
/// exponent), `Some(false)` when not.
fn coefficient_target(expr: &Expr) -> Option<bool> {
    match &expr.kind {
        ExprKind::Constant(Const::E) => Some(true),
        ExprKind::Constant(_) => Some(false),
        ExprKind::Call(call) if matches!(call.callee, Callee::Builtin(Func::Sqrt)) => Some(false),
        ExprKind::Power { base, .. } => coefficient_target(base),
        ExprKind::Factorial { operand, .. } => coefficient_target(operand),
        _ => None,
    }
}

/// True if the rendering of `expr` starts with a unit word.
fn starts_with_unit(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Unit(_) => true,
        ExprKind::Power { base, .. } => starts_with_unit(base),
        ExprKind::Factorial { operand, .. } => starts_with_unit(operand),
        _ => false,
    }
}

/// True if the rendering of `expr` ends with a number literal or a quantity literal, so that a
/// unit word after it would read back as part of a quantity literal (spec §7.5.4).
fn ends_with_literal(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Number(_) | ExprKind::Quantity(_) => true,
        ExprKind::Prefix { operand, .. } => ends_with_literal(operand),
        ExprKind::Power {
            base,
            exponent,
            style,
        } => !shown_as_superscript(base, exponent, *style) && ends_with_literal(exponent),
        ExprKind::Chain(chain) => chain.rest.last().map_or_else(
            || ends_with_literal(&chain.first),
            |l| ends_with_literal(&l.operand),
        ),
        ExprKind::Compare(c) => ends_with_literal(&c.rhs),
        _ => false,
    }
}

/// A power whose exponent is an integer literal is shown with superscripts, however it was
/// written: `$r^2` as `$r²`, `10^-3` as `10⁻³` (spec §2.7, §7.5.4).
///
/// Not after a base that ends with a superscript: `²²` would read back as one power of 22.
fn shown_as_superscript(base: &Expr, exponent: &Expr, _style: PowerStyle) -> bool {
    superscript_of(exponent).is_some() && !ends_with_superscript(base)
}

fn ends_with_superscript(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Quantity(q) => q.units.last().is_some_and(|u| u.power.is_some()),
        ExprKind::Power {
            base,
            exponent,
            style,
        } => shown_as_superscript(base, exponent, *style),
        _ => false,
    }
}

/// True if the literal's value is exactly 1 (for singular unit names, spec §7.5.3).
fn is_one(lit: &NumberLit) -> bool {
    match lit {
        NumberLit::Decimal { .. } => literal(lit) == "1",
        NumberLit::Based { int, frac, .. } => {
            int.trim_start_matches('0') == "1" && frac.trim_end_matches('0').is_empty()
        }
    }
}

/// The literal format of spec §3.2.2: the exact value, normalised, with the fixed/scientific
/// thresholds of §3.2.1. Based literals are shown as written (§2.2.2).
pub(crate) fn literal(lit: &NumberLit) -> String {
    let (int, frac, exponent) = match lit {
        NumberLit::Based { written, .. } => return written.clone(),
        NumberLit::Decimal {
            int,
            frac,
            exponent,
        } => (int, frac, exponent),
    };
    let all = format!("{int}{frac}");
    let digits = all.trim_start_matches('0');
    let significant = digits.trim_end_matches('0');
    if significant.is_empty() {
        return "0".to_owned();
    }
    let trailing_zeros = digits.len() - significant.len();
    // value = significant × 10^exp10
    let mut exp10: BigInt = if exponent.is_empty() {
        BigInt::from(0)
    } else {
        exponent.parse().unwrap_or_default()
    };
    exp10 -= frac.len();
    exp10 += trailing_zeros;
    let n = significant.len();
    // The scientific exponent: value = d.ddd × 10^sci.
    let sci: BigInt = &exp10 + n - 1;
    let fixed = (BigInt::from(-6)..=BigInt::from(14)).contains(&sci);
    if !fixed {
        let (first, rest) = significant.split_at(1);
        return if rest.is_empty() {
            format!("{first}e{sci}")
        } else {
            format!("{first}.{rest}e{sci}")
        };
    }
    // Here -6 ≤ sci ≤ 14, so exp10 is small.
    let exp10: i64 = i64::try_from(exp10).unwrap_or_default();
    let n = i64::try_from(n).unwrap_or(i64::MAX);
    if exp10 >= 0 {
        format!(
            "{significant}{}",
            "0".repeat(usize::try_from(exp10).unwrap_or(0))
        )
    } else {
        let point = n + exp10;
        if point > 0 {
            let (a, b) = significant.split_at(usize::try_from(point).unwrap_or(0));
            format!("{a}.{b}")
        } else {
            format!(
                "0.{}{significant}",
                "0".repeat(usize::try_from(-point).unwrap_or(0))
            )
        }
    }
}

/// How `_` or `_N` is written (spec §3.5).
pub(crate) fn previous_name(back: usize, bare: bool) -> String {
    if bare {
        "_".to_owned()
    } else {
        format!("_{back}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dec(int: &str, frac: &str, exponent: &str) -> String {
        literal(&NumberLit::Decimal {
            int: int.into(),
            frac: frac.into(),
            exponent: exponent.into(),
        })
    }

    #[test]
    fn literal_format_spec_3_2_2() {
        assert_eq!(dec("10", "", ""), "10");
        assert_eq!(dec("1000", "", ""), "1000");
        assert_eq!(dec("1", "", "3"), "1000");
        assert_eq!(dec("0", "50", ""), "0.5");
        assert_eq!(dec("1", "", "20"), "1e20");
        assert_eq!(dec("1", "5", "-7"), "1.5e-7");
        assert_eq!(dec("", "5", ""), "0.5");
        assert_eq!(dec("0", "", ""), "0");
        assert_eq!(dec("000", "000", "99"), "0");
        assert_eq!(dec("1", "", "-6"), "0.000001");
        assert_eq!(dec("1", "", "-7"), "1e-7");
        assert_eq!(dec("999999999999999", "", ""), "999999999999999");
        assert_eq!(dec("1", "", "15"), "1e15");
        assert_eq!(dec("123", "45", "-1"), "12.345");
        assert_eq!(dec("0", "001", ""), "0.001");
        assert_eq!(dec("12", "", "-5"), "0.00012");
        assert_eq!(
            dec("1", "", "123456789012345678901234567890"),
            "1e123456789012345678901234567890"
        );
        assert_eq!(
            dec("25", "", "-123456789012345678901234567890"),
            "2.5e-123456789012345678901234567889"
        );
    }

    #[test]
    fn superscripts() {
        assert_eq!(superscript(false, "2"), "²");
        assert_eq!(superscript(true, "10"), "⁻¹⁰");
        assert_eq!(superscript(false, "007"), "⁷");
    }
}
