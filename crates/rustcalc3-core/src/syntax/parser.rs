//! The parser (spec §2.3–§2.6, §7.3, §7.7, §7.9).
//!
//! Recursive descent, one function per grammar level. Recursion only happens through the
//! constructs that count towards the nesting limit (spec §2.6), so the native stack use is
//! bounded. Chains at one level are loops.

use super::ast::{
    Binding, Body, BodyStyle, Call, CallStyle, Callee, Chain, ChainOp, CmpOp, Compare, Convert,
    Expr, ExprKind, Link, MulStyle, PowerStyle, QuantityLit, Sign, Stmt, Target, UnitFactor,
    UnitPower, UnitUse,
};
use super::command;
use super::lexer::lex;
use super::render;
use super::suggest::Matcher;
use super::token::{NumberLit, Token, TokenKind};
use crate::builtins::{self, Arity, Func, Keyword, Op};
use crate::diag::{Diagnostic, Kind, Span};
use crate::settings::SettingInfo;
use crate::units::table::{self, UnitWord};

/// The nesting limit of spec §2.6.
pub(crate) const MAX_NESTING: usize = 256;

type PResult<T> = Result<T, Diagnostic>;

/// Parses one statement, with no front-end settings registered.
pub(crate) fn parse(source: &str) -> PResult<Stmt> {
    parse_with(source, &[])
}

/// Parses one statement. `front` are the settings that the front end registered (spec §3.9).
pub(crate) fn parse_with(source: &str, front: &'static [SettingInfo]) -> PResult<Stmt> {
    parse_inner(source, true, front)
}

/// Parses one statement. With `suggest`, a `;` or line break after a complete statement gets a
/// hint that shows the input as a block, if that would parse.
fn parse_inner(source: &str, suggest: bool, front: &'static [SettingInfo]) -> PResult<Stmt> {
    if source.trim_start().starts_with(':') {
        return command::parse(source, front).map(Stmt::Command);
    }
    let mut tokens = lex(source);
    // Line breaks only matter inside a block (spec §2.1).
    while tokens.last().is_some_and(|t| t.kind == TokenKind::Newline) {
        tokens.pop();
    }
    let leading = tokens
        .iter()
        .take_while(|t| t.kind == TokenKind::Newline)
        .count();
    tokens.drain(..leading);
    let chars: Vec<char> = source.chars().collect();
    // `with` and its settings end the statement (spec §2.5.3).
    let with = top_level_with(&tokens);
    let mut end = chars.len();
    let mut settings = None;
    if let Some(i) = with {
        let span = tokens[i].span;
        tokens.truncate(i);
        end = span.start;
        if tokens.is_empty() {
            return Err(Diagnostic::new(
                Kind::UnexpectedToken,
                "`with` must follow an expression",
                span,
            )
            .with_hint("write the settings after the statement, as `pi with precision 5`"));
        }
        settings = Some((span, command::with_settings(&chars, span.end, front)?));
    }
    let mut parser = Parser {
        end,
        chars,
        tokens,
        pos: 0,
        prev_end: 0,
        depth: 0,
        open_parens: 0,
    };
    if parser.tokens.is_empty() {
        return Ok(Stmt::Empty);
    }
    let stmt = parser.statement()?;
    let stmt = match (settings, stmt) {
        (None, stmt) => stmt,
        (Some((_, settings)), stmt @ (Stmt::Expr(_) | Stmt::Assign { .. })) => {
            if parser.pos < parser.tokens.len() {
                // Let the check below report what is left over.
                stmt
            } else {
                Stmt::With {
                    stmt: Box::new(stmt),
                    settings,
                }
            }
        }
        (Some((span, _)), _) => {
            return Err(Diagnostic::new(
                Kind::UnexpectedToken,
                "`with` applies only to an expression or an assignment",
                span,
            ));
        }
    };
    if let Err(d) = parser.expect_end() {
        let several = matches!(
            parser.peek(),
            Some(TokenKind::Semicolon | TokenKind::Newline)
        );
        return Err(if several && suggest {
            d.with_hint(several_statements_hint(source))
        } else {
            d
        });
    }
    Ok(stmt)
}

/// The index of the first `with` outside brackets and braces, if any (spec §2.5.3).
fn top_level_with(tokens: &[Token]) -> Option<usize> {
    let mut depth = 0usize;
    for (i, t) in tokens.iter().enumerate() {
        match t.kind {
            TokenKind::LParen | TokenKind::LBrace => depth += 1,
            TokenKind::RParen | TokenKind::RBrace => depth = depth.saturating_sub(1),
            TokenKind::Keyword(Keyword::With) if depth == 0 => return Some(i),
            _ => {}
        }
    }
    None
}

/// The hint for several statements where one is expected (spec §2.1): the input as a block if
/// that parses, so that its last item is the result.
fn several_statements_hint(source: &str) -> String {
    let items: Vec<&str> = source
        .lines()
        .map(|line| line.split_once("//").map_or(line, |(code, _)| code))
        .flat_map(|line| line.split(';'))
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .collect();
    let block = format!("{{ {} }}", items.join("; "));
    if parse_inner(&block, false, &[]).is_ok() {
        format!("only one statement runs at a time; write {block} to run these as one block")
    } else {
        "only one statement runs at a time; `;` and line breaks separate items only inside a \
         block `{ … }`"
            .to_owned()
    }
}

fn starts_operand(kind: &TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Number(_)
            | TokenKind::Constant(_)
            | TokenKind::Variable(_)
            | TokenKind::Previous { .. }
            | TokenKind::StatementResult(_)
            | TokenKind::Function(_)
            | TokenKind::Builtin(_)
            | TokenKind::LParen
            | TokenKind::Unit(_)
            | TokenKind::Word(_)
    )
}

fn is_integer_literal(lit: &NumberLit) -> bool {
    matches!(lit, NumberLit::Decimal { frac, exponent, .. } if frac.is_empty() && exponent.is_empty())
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

struct Parser {
    chars: Vec<char>,
    tokens: Vec<Token>,
    pos: usize,
    /// The end of the last token taken.
    prev_end: usize,
    /// The number of characters: the position of the end of the statement.
    end: usize,
    depth: usize,
    open_parens: usize,
}

impl Parser {
    // ---- tokens ----

    fn kind(&self, n: usize) -> Option<&TokenKind> {
        self.tokens.get(self.pos + n).map(|t| &t.kind)
    }

    fn peek(&self) -> Option<&TokenKind> {
        self.kind(0)
    }

    fn at(&self, kind: &TokenKind) -> bool {
        self.peek() == Some(kind)
    }

    fn here(&self) -> Span {
        self.tokens
            .get(self.pos)
            .map_or(Span::new(self.end, self.end), |t| t.span)
    }

    fn bump(&mut self) -> Token {
        let token = self.tokens[self.pos].clone();
        self.pos += 1;
        self.prev_end = token.span.end;
        token
    }

    fn text(&self, span: Span) -> String {
        self.chars[span.start..span.end].iter().collect()
    }

    fn from(&self, start: usize) -> Span {
        Span::new(start, self.prev_end)
    }

    // ---- errors ----

    /// An error at the current token. A lexical error there comes first (spec §6.1: the first
    /// error in source order).
    fn error_here(&self, diag: Diagnostic) -> Diagnostic {
        match self.peek() {
            Some(TokenKind::Error(lex_error)) => lex_error.clone(),
            _ => diag,
        }
    }

    /// The error for a token that cannot come here.
    fn unexpected(&self) -> Diagnostic {
        let span = self.here();
        let diag = match self.peek() {
            None => Diagnostic::new(
                Kind::UnexpectedToken,
                "unexpected end of the statement",
                span,
            ),
            Some(TokenKind::RParen) if self.open_parens == 0 => {
                Diagnostic::new(Kind::UnmatchedParen, "unmatched `)`", span)
            }
            Some(TokenKind::Newline) => {
                Diagnostic::new(Kind::UnexpectedToken, "unexpected line break", span)
            }
            // `with` inside brackets or a block (spec §2.5.3).
            Some(TokenKind::Keyword(Keyword::With)) => {
                Diagnostic::new(Kind::UnexpectedToken, "unexpected `with`", span).with_hint(
                    "`with` and its settings go at the end of the statement, outside brackets \
                     and blocks",
                )
            }
            Some(_) => Diagnostic::new(
                Kind::UnexpectedToken,
                format!("unexpected `{}`", self.text(span)),
                span,
            ),
        };
        self.error_here(diag)
    }

    fn expected_expression(&self) -> Diagnostic {
        self.error_here(Diagnostic::new(
            Kind::ExpectedExpression,
            "expected an expression",
            self.here(),
        ))
    }

    fn expect_end(&self) -> PResult<()> {
        match self.peek() {
            None => Ok(()),
            Some(TokenKind::Keyword(Keyword::Where)) => Err(self
                .unexpected()
                .with_hint("`where` can only be used once, at the end of a statement")),
            Some(TokenKind::LBrace) => Err(self
                .unexpected()
                .with_hint("a block can only be the whole body of a statement")),
            Some(_) => Err(self.unexpected()),
        }
    }

    fn enter(&mut self) -> PResult<()> {
        self.depth += 1;
        if self.depth > MAX_NESTING {
            return Err(Diagnostic::new(
                Kind::TooDeep,
                format!("expression is nested too deeply (limit {MAX_NESTING})"),
                self.here(),
            ));
        }
        Ok(())
    }

    fn leave(&mut self) {
        self.depth -= 1;
    }

    // ---- statements (spec §2.5) ----

    fn statement(&mut self) -> PResult<Stmt> {
        match (self.kind(0), self.kind(1)) {
            (Some(TokenKind::Dollar), None) => {
                self.bump();
                Ok(Stmt::ListVars)
            }
            (Some(TokenKind::Hash), None) => {
                self.bump();
                Ok(Stmt::ListFuncs)
            }
            (Some(TokenKind::Variable(name)), Some(TokenKind::Assign)) => {
                let name = name.clone();
                let name_span = self.bump().span;
                if name == "ans" {
                    return Err(Diagnostic::new(
                        Kind::ReservedName,
                        "`$ans` cannot be assigned",
                        name_span,
                    ));
                }
                self.bump();
                let body = self.body(&[])?;
                Ok(Stmt::Assign {
                    name,
                    name_span,
                    body,
                })
            }
            (Some(TokenKind::Function(name)), _) if self.is_definition() => {
                let name = name.clone();
                let name_span = self.bump().span;
                let params = self.parameters()?;
                self.bump(); // `=`
                let body = self.body(&params)?;
                Ok(Stmt::Define {
                    name,
                    name_span,
                    params,
                    body,
                })
            }
            _ => Ok(Stmt::Expr(self.body(&[])?)),
        }
    }

    /// A function name, then any tokens, then `=`, with no `where` before the `=`.
    fn is_definition(&self) -> bool {
        self.tokens[self.pos + 1..]
            .iter()
            .find(|t| {
                matches!(
                    t.kind,
                    TokenKind::Assign | TokenKind::Keyword(Keyword::Where)
                )
            })
            .is_some_and(|t| t.kind == TokenKind::Assign)
    }

    /// `{ variable }`, or `( [ variable { "," variable } ] )` as the echo writes it (spec §2.7).
    fn parameters(&mut self) -> PResult<Vec<(String, Span)>> {
        let mut params: Vec<(String, Span)> = Vec::new();
        if self.at(&TokenKind::LParen) {
            self.bump();
            if !self.at(&TokenKind::RParen) {
                loop {
                    self.parameter(&mut params)?;
                    if !self.at(&TokenKind::Comma) {
                        break;
                    }
                    self.bump();
                }
            }
            if !self.at(&TokenKind::RParen) {
                return Err(self.unexpected().with_hint("expected `)`"));
            }
            self.bump();
            if !self.at(&TokenKind::Assign) {
                return Err(self.unexpected().with_hint("expected `=`"));
            }
            return Ok(params);
        }
        while !self.at(&TokenKind::Assign) {
            self.parameter(&mut params)?;
        }
        Ok(params)
    }

    fn parameter(&mut self, params: &mut Vec<(String, Span)>) -> PResult<()> {
        let span = self.here();
        let Some(TokenKind::Variable(name)) = self.peek() else {
            let text = self.text(span);
            let mut diag =
                Diagnostic::new(Kind::InvalidParameter, "parameters must be variables", span);
            if matches!(
                self.peek(),
                Some(
                    TokenKind::Word(_)
                        | TokenKind::Constant(_)
                        | TokenKind::Unit(_)
                        | TokenKind::Builtin(_)
                        | TokenKind::WordOp(_)
                )
            ) && text.chars().all(|c| c == '_' || c.is_alphanumeric())
            {
                diag = diag.with_hint(format!("write `${text}`"));
            }
            return Err(self.error_here(diag));
        };
        if params.iter().any(|(p, _)| p == name) {
            return Err(Diagnostic::new(
                Kind::DuplicateParameter,
                format!("parameter `${name}` is listed twice"),
                span,
            ));
        }
        params.push((name.clone(), span));
        self.bump();
        Ok(())
    }

    /// A statement body: a block, or an expression with an optional `where` clause.
    fn body(&mut self, params: &[(String, Span)]) -> PResult<Body> {
        let start = self.here().start;
        let body = if self.at(&TokenKind::LBrace) {
            self.block(start)?
        } else {
            let result = self.expr()?;
            let mut bindings = Vec::new();
            if self.at(&TokenKind::Keyword(Keyword::Where)) {
                self.bump();
                loop {
                    bindings.push(self.binding()?);
                    if !self.at(&TokenKind::Comma) {
                        break;
                    }
                    self.bump();
                }
            }
            let style = if bindings.is_empty() {
                BodyStyle::Plain
            } else {
                BodyStyle::Where
            };
            Body {
                bindings,
                result,
                style,
                span: self.from(start),
            }
        };
        check_body(&body, params)?;
        Ok(body)
    }

    fn binding(&mut self) -> PResult<Binding> {
        let Some(TokenKind::Variable(name)) = self.peek() else {
            return Err(self
                .unexpected()
                .with_hint("expected a binding such as `$a = 1`"));
        };
        let name = name.clone();
        let name_span = self.bump().span;
        if !self.at(&TokenKind::Assign) {
            return Err(self.unexpected().with_hint("expected `=`"));
        }
        self.bump();
        let value = self.expr()?;
        Ok(Binding {
            name,
            name_span,
            value,
        })
    }

    fn block(&mut self, start: usize) -> PResult<Body> {
        let open = self.bump().span;
        let mut bindings = Vec::new();
        let mut result = None;
        loop {
            while matches!(self.peek(), Some(TokenKind::Semicolon | TokenKind::Newline)) {
                self.bump();
            }
            match (self.kind(0), self.kind(1)) {
                (None, _) => return Err(unclosed_block(open)),
                (Some(TokenKind::RBrace), _) => {
                    self.bump();
                    break;
                }
                (Some(TokenKind::Variable(_)), Some(TokenKind::Assign)) => {
                    bindings.push(self.binding()?);
                    match self.peek() {
                        None
                        | Some(TokenKind::Semicolon | TokenKind::Newline | TokenKind::RBrace) => {}
                        Some(TokenKind::Keyword(Keyword::Where)) => {
                            return Err(self
                                .unexpected()
                                .with_hint("`where` cannot be used inside a block"));
                        }
                        Some(_) => return Err(self.unexpected()),
                    }
                }
                _ => {
                    let expr = self.expr()?;
                    while matches!(self.peek(), Some(TokenKind::Semicolon | TokenKind::Newline)) {
                        self.bump();
                    }
                    match self.peek() {
                        None => return Err(unclosed_block(open)),
                        Some(TokenKind::RBrace) => {
                            self.bump();
                            result = Some(expr);
                            break;
                        }
                        Some(TokenKind::Keyword(Keyword::Where)) => {
                            return Err(self
                                .unexpected()
                                .with_hint("`where` cannot be used inside a block"));
                        }
                        Some(TokenKind::Keyword(Keyword::With)) => return Err(self.unexpected()),
                        Some(_) => {
                            return Err(self
                                .unexpected()
                                .with_hint("the result must be the last item of a block"));
                        }
                    }
                }
            }
        }
        let span = self.from(start);
        let Some(result) = result else {
            return Err(Diagnostic::new(
                Kind::BlockNeedsResult,
                "a block must end with an expression",
                span,
            ));
        };
        if self.at(&TokenKind::Keyword(Keyword::Where)) {
            return Err(self
                .unexpected()
                .with_hint("a block cannot have a `where` clause"));
        }
        Ok(Body {
            bindings,
            result,
            style: BodyStyle::Block,
            span,
        })
    }

    // ---- expressions (spec §2.3) ----

    /// `conversion = comparison [ ( "to" | "->" ) target ]`
    fn expr(&mut self) -> PResult<Expr> {
        let value = self.comparison()?;
        if !matches!(
            self.peek(),
            Some(TokenKind::Keyword(Keyword::To) | TokenKind::Arrow)
        ) {
            return Ok(value);
        }
        self.bump();
        let start = value.span.start;
        let target_start = self.here().start;
        let target = self.target(start)?;
        let span = self.from(start);
        if matches!(
            self.peek(),
            Some(TokenKind::Keyword(Keyword::To) | TokenKind::Arrow)
        ) {
            return Err(self
                .unexpected()
                .with_hint("conversions cannot be chained; use parentheses"));
        }
        // `5 °C to K + 0`: `to` is the loosest operator, so nothing can follow its target.
        if matches!(self.peek(), Some(TokenKind::Op(_) | TokenKind::WordOp(_))) {
            return Err(self.unexpected().with_hint(format!(
                "`to` applies to everything before it; write ({}) to calculate with the result",
                self.text(span)
            )));
        }
        Ok(Expr {
            kind: ExprKind::Convert(Box::new(Convert {
                value,
                target,
                target_span: Span::new(target_start, self.prev_end),
            })),
            span,
        })
    }

    fn comparison(&mut self) -> PResult<Expr> {
        let lhs = self.sum()?;
        let Some(op) = self.peek().and_then(cmp_op) else {
            return Ok(lhs);
        };
        let op_span = self.bump().span;
        let rhs = self.sum()?;
        if self.peek().and_then(cmp_op).is_some() {
            return Err(self.unexpected().with_hint("comparisons cannot be chained"));
        }
        let span = Span::new(lhs.span.start, rhs.span.end);
        Ok(Expr {
            kind: ExprKind::Compare(Box::new(Compare {
                op,
                op_span,
                lhs,
                rhs,
            })),
            span,
        })
    }

    fn sum(&mut self) -> PResult<Expr> {
        let first = self.product()?;
        let mut rest = Vec::new();
        while let Some(op) = self.peek().and_then(add_op) {
            let op_span = self.bump().span;
            let operand = self.product()?;
            rest.push(Link {
                op,
                style: MulStyle::Explicit,
                op_span,
                operand,
            });
        }
        Ok(chain(first, rest))
    }

    fn product(&mut self) -> PResult<Expr> {
        let first = self.signed()?;
        let mut rest = Vec::new();
        loop {
            if let Some(op) = self.peek().and_then(mul_op) {
                let op_span = self.bump().span;
                let operand = self.signed()?;
                rest.push(Link {
                    op,
                    style: MulStyle::Explicit,
                    op_span,
                    operand,
                });
            } else if self.peek().is_some_and(starts_operand) {
                let operand = self.application()?;
                rest.push(Link {
                    op: ChainOp::Mul,
                    style: MulStyle::Implicit,
                    op_span: operand.span,
                    operand,
                });
            } else {
                break;
            }
        }
        Ok(chain(first, rest))
    }

    /// `signed = { "+" | "-" } application`
    fn signed(&mut self) -> PResult<Expr> {
        let op = match self.peek() {
            Some(TokenKind::Op(Op::Plus)) => Sign::Plus,
            Some(TokenKind::Op(Op::Minus)) => Sign::Minus,
            _ => return self.application(),
        };
        self.enter()?;
        let start = self.bump().span.start;
        let operand = self.signed()?;
        self.leave();
        Ok(Expr {
            span: Span::new(start, operand.span.end),
            kind: ExprKind::Prefix {
                op,
                operand: Box::new(operand),
            },
        })
    }

    /// `application = fn_name signed | power`, where the `fn_name` is followed by a token that
    /// can start an operand, other than `(` (spec §2.3). After a builtin name, a sign also
    /// starts the argument (`sin -x`, `√ -4`, spec §2.3.1, §2.4.2): every builtin takes an
    /// argument, so a bare builtin call could never be valid.
    fn application(&mut self) -> PResult<Expr> {
        let is_application = match (self.kind(0), self.kind(1)) {
            (Some(TokenKind::Builtin(_)), Some(TokenKind::Op(Op::Plus | Op::Minus))) => true,
            (Some(TokenKind::Builtin(_) | TokenKind::Function(_)), Some(next)) => {
                starts_operand(next) && *next != TokenKind::LParen
            }
            _ => false,
        };
        if !is_application {
            return self.power();
        }
        self.enter()?;
        let (callee, callee_span) = self.callee();
        let arg = self.signed()?;
        self.leave();
        let span = Span::new(callee_span.start, arg.span.end);
        make_call(callee, callee_span, vec![arg], CallStyle::ParenLess, span)
    }

    fn callee(&mut self) -> (Callee, Span) {
        let token = self.bump();
        let callee = match token.kind {
            TokenKind::Builtin(f) => Callee::Builtin(f),
            TokenKind::Function(name) => Callee::User(name),
            _ => Callee::User(String::new()),
        };
        (callee, token.span)
    }

    /// `power = postfix [ "^" signed | superscript_power ]`
    fn power(&mut self) -> PResult<Expr> {
        let base = self.postfix()?;
        let (exponent, style) = match self.peek() {
            Some(TokenKind::Op(Op::Power) | TokenKind::WordOp(Op::Power)) => {
                self.enter()?;
                self.bump();
                let exponent = self.signed()?;
                self.leave();
                (exponent, PowerStyle::Caret)
            }
            Some(TokenKind::Superscript(s)) => {
                let (negative, digits) = (s.negative, s.digits.clone());
                let span = self.bump().span;
                (
                    superscript_expr(negative, digits, span),
                    PowerStyle::Superscript,
                )
            }
            _ => return Ok(base),
        };
        Ok(Expr {
            span: Span::new(base.span.start, exponent.span.end),
            kind: ExprKind::Power {
                base: Box::new(base),
                exponent: Box::new(exponent),
                style,
            },
        })
    }

    fn postfix(&mut self) -> PResult<Expr> {
        let operand = self.primary()?;
        let mut count: u32 = 0;
        while self.at(&TokenKind::Op(Op::Factorial)) {
            self.bump();
            count = count.saturating_add(1);
        }
        if count == 0 {
            return Ok(operand);
        }
        Ok(Expr {
            span: self.from(operand.span.start),
            kind: ExprKind::Factorial {
                operand: Box::new(operand),
                count,
            },
        })
    }

    fn primary(&mut self) -> PResult<Expr> {
        let start = self.here().start;
        let Some(kind) = self.peek() else {
            return Err(self.expected_expression());
        };
        let kind = match kind {
            TokenKind::Number(lit) => {
                let lit = lit.clone();
                let number_span = self.bump().span;
                if matches!(self.peek(), Some(TokenKind::Unit(_))) {
                    let units = self.unit_seq();
                    ExprKind::Quantity(Box::new(QuantityLit {
                        number: lit,
                        number_span,
                        units,
                    }))
                } else {
                    ExprKind::Number(lit)
                }
            }
            &TokenKind::Unit(word) => ExprKind::Unit(self.unit_use(word)),
            TokenKind::Constant(c) => {
                let c = *c;
                self.bump();
                ExprKind::Constant(c)
            }
            TokenKind::Variable(name) => {
                let name = name.clone();
                self.bump();
                ExprKind::Variable(name)
            }
            TokenKind::StatementResult(n) => {
                let n = *n;
                self.bump();
                ExprKind::StatementResult(n)
            }
            TokenKind::Previous { back, bare } => {
                let (back, bare) = (*back, *bare);
                self.bump();
                ExprKind::Previous { back, bare }
            }
            TokenKind::LParen => {
                self.enter()?;
                let open = self.bump().span;
                self.open_parens += 1;
                let inner = self.expr()?;
                self.close_paren(open)?;
                self.open_parens -= 1;
                self.leave();
                ExprKind::Group(Box::new(inner))
            }
            TokenKind::Builtin(_) | TokenKind::Function(_) => {
                let (callee, callee_span) = self.callee();
                if self.at(&TokenKind::LParen) {
                    return self.call_with_parens(callee, callee_span);
                }
                return make_call(
                    callee,
                    callee_span,
                    Vec::new(),
                    CallStyle::Bare,
                    callee_span,
                );
            }
            TokenKind::Word(word) => return Err(self.unknown_name(word)),
            TokenKind::RParen if self.open_parens == 0 => return Err(self.unexpected()),
            TokenKind::Assign
            | TokenKind::RBrace
            | TokenKind::Semicolon
            | TokenKind::Comma
            | TokenKind::Dollar
            | TokenKind::Hash => return Err(self.unexpected()),
            TokenKind::LBrace => {
                return Err(self
                    .unexpected()
                    .with_hint("a block can only be the whole body of a statement"));
            }
            _ => return Err(self.expected_expression()),
        };
        Ok(Expr {
            kind,
            span: self.from(start),
        })
    }

    fn close_paren(&mut self, open: Span) -> PResult<()> {
        match self.peek() {
            Some(TokenKind::RParen) => {
                self.bump();
                Ok(())
            }
            None => Err(Diagnostic::new(
                Kind::UnclosedParen,
                "this `(` is never closed",
                open,
            )),
            Some(_) => Err(self.unexpected()),
        }
    }

    fn call_with_parens(&mut self, callee: Callee, callee_span: Span) -> PResult<Expr> {
        self.enter()?;
        let open = self.bump().span;
        self.open_parens += 1;
        let mut args = Vec::new();
        if !self.at(&TokenKind::RParen) {
            loop {
                args.push(self.expr()?);
                if !self.at(&TokenKind::Comma) {
                    break;
                }
                self.bump();
            }
        }
        self.close_paren(open)?;
        self.open_parens -= 1;
        self.leave();
        let span = self.from(callee_span.start);
        make_call(callee, callee_span, args, CallStyle::Parens, span)
    }

    fn unknown_name(&self, word: &str) -> Diagnostic {
        let span = self.here();
        let mut diag = Diagnostic::new(Kind::UnknownName, format!("unknown name `{word}`"), span);
        // `0XFF`: an uppercase prefix right after a `0` (spec §2.2.2).
        let after_zero = self.pos > 0
            && self.tokens[self.pos - 1].span.end == span.start
            && matches!(&self.tokens[self.pos - 1].kind,
                TokenKind::Number(NumberLit::Decimal { int, frac, exponent })
                    if int == "0" && frac.is_empty() && exponent.is_empty());
        let mut chars = word.chars();
        let radix = match chars.next() {
            Some('X') => Some(16),
            Some('O') => Some(8),
            Some('B') => Some(2),
            _ => None,
        };
        let rest = chars.as_str();
        if after_zero
            && let Some(radix) = radix
            && !rest.is_empty()
            && rest.chars().all(|c| c == '_' || c.is_digit(radix))
        {
            let prefix = word[..1].to_ascii_lowercase();
            return diag.with_hint(format!("write `0{prefix}{rest}`"));
        }
        if let Some(s) = suggestion(word) {
            diag = diag.with_hint(format!("did you mean `{s}`?"));
        }
        diag
    }

    // ---- units (spec §7.3.2, §7.7) ----

    /// Takes the current token, a unit word.
    fn unit_use(&mut self, word: UnitWord) -> UnitUse {
        let span = self.bump().span;
        UnitUse {
            word,
            written: self.text(span),
        }
    }

    /// `unit_seq = unit_factor { [ "·" | "⋅" ] unit_factor | "/" unit_factor }`. The current
    /// token is a unit.
    fn unit_seq(&mut self) -> Vec<UnitFactor> {
        let mut units = Vec::new();
        let mut divide = false;
        while let Some(&TokenKind::Unit(word)) = self.peek() {
            let start = self.here().start;
            let unit = self.unit_use(word);
            let power = self.unit_power();
            units.push(UnitFactor {
                unit,
                divide,
                power,
                span: self.from(start),
            });
            let next_is_unit = matches!(self.kind(1), Some(TokenKind::Unit(_)));
            divide = false;
            match self.peek() {
                Some(TokenKind::Unit(_)) => {}
                Some(TokenKind::Dot) if next_is_unit => {
                    self.bump();
                }
                Some(TokenKind::Op(Op::Divide))
                    if next_is_unit && self.text(self.here()) == "/" =>
                {
                    self.bump();
                    divide = true;
                }
                _ => break,
            }
        }
        units
    }

    /// `unit_power = "^" [ "-" ] digits | superscript_power`
    fn unit_power(&mut self) -> Option<UnitPower> {
        match self.peek() {
            Some(TokenKind::Superscript(s)) => {
                let power = UnitPower {
                    negative: s.negative,
                    digits: s.digits.clone(),
                    style: PowerStyle::Superscript,
                };
                self.bump();
                Some(power)
            }
            // Every spelling of power (`^`, `**`, `pow`), as everywhere else (spec §4.1). The echo
            // writes `^`, so this keeps the round trip exact (spec §2.7).
            Some(TokenKind::Op(Op::Power) | TokenKind::WordOp(Op::Power)) => {
                let negative = self.kind(1) == Some(&TokenKind::Op(Op::Minus));
                let digits_at = 1 + usize::from(negative);
                let Some(TokenKind::Number(lit)) = self.kind(digits_at) else {
                    return None;
                };
                // A decimal literal with a whole value (`2`, `2.0`, `1e3`), so that the echo's
                // superscript form reads back the same (spec §2.7).
                if !matches!(lit, NumberLit::Decimal { .. }) {
                    return None;
                }
                let digits = render::literal(lit);
                if !digits.bytes().all(|b| b.is_ascii_digit()) {
                    return None;
                }
                for _ in 0..=digits_at {
                    self.bump();
                }
                Some(UnitPower {
                    negative,
                    digits,
                    style: PowerStyle::Caret,
                })
            }
            _ => None,
        }
    }

    /// `target = "written" | "best" | "base" | temperature | base_target | unit_target`
    fn target(&mut self, conversion_start: usize) -> PResult<Target> {
        let invalid = |this: &Self| {
            this.error_here(Diagnostic::new(
                Kind::InvalidConversion,
                "`to` needs a unit, `best`, `base`, `written` or a base such as `hex`",
                Span::new(conversion_start, this.here().end.max(this.prev_end)),
            ))
        };
        match self.peek() {
            Some(TokenKind::Word(word)) => {
                let target = match builtins::fold_case(word).as_str() {
                    "written" => Target::Written,
                    "best" => Target::Best,
                    "base" => Target::Base,
                    "hex" => Target::Hex,
                    "oct" => Target::Oct,
                    "bin" => Target::Bin,
                    "dec" => Target::Dec,
                    "radix" => {
                        self.bump();
                        return self.radix();
                    }
                    _ => {
                        let word = word.clone();
                        return Err(self.unknown_name(&word));
                    }
                };
                self.bump();
                Ok(target)
            }
            Some(TokenKind::Unit(_)) => Ok(Target::Units {
                number: None,
                units: self.unit_seq(),
            }),
            Some(TokenKind::Number(lit)) => {
                let lit = lit.clone();
                if !matches!(self.kind(1), Some(TokenKind::Unit(_))) {
                    self.bump();
                    return Err(Diagnostic::new(
                        Kind::InvalidConversion,
                        "`to` needs a unit, `best`, `base`, `written` or a base such as `hex`",
                        self.from(conversion_start),
                    ));
                }
                self.bump();
                Ok(Target::Units {
                    number: Some(lit),
                    units: self.unit_seq(),
                })
            }
            _ => Err(invalid(self)),
        }
    }

    fn radix(&mut self) -> PResult<Target> {
        let span = self.here();
        let radix = match self.peek() {
            Some(TokenKind::Number(lit @ NumberLit::Decimal { int, .. }))
                if is_integer_literal(lit) =>
            {
                int.parse::<u32>().ok().filter(|r| (2..=36).contains(r))
            }
            _ => None,
        };
        let Some(radix) = radix else {
            let got = if self.peek().is_none() {
                "nothing".to_owned()
            } else {
                format!("`{}`", self.text(span))
            };
            return Err(self.error_here(Diagnostic::new(
                Kind::InvalidArgument,
                format!("radix must be an integer from 2 to 36, got {got}"),
                span,
            )));
        };
        self.bump();
        Ok(Target::Radix(radix))
    }
}

fn unclosed_block(open: Span) -> Diagnostic {
    Diagnostic::new(Kind::UnclosedBlock, "this `{` is never closed", open)
}

fn chain(first: Expr, rest: Vec<Link>) -> Expr {
    let Some(last) = rest.last() else {
        return first;
    };
    let span = Span::new(first.span.start, last.operand.span.end);
    Expr {
        kind: ExprKind::Chain(Box::new(Chain { first, rest })),
        span,
    }
}

fn cmp_op(kind: &TokenKind) -> Option<CmpOp> {
    Some(match kind {
        TokenKind::Op(Op::Less) => CmpOp::Less,
        TokenKind::Op(Op::LessEq) => CmpOp::LessEq,
        TokenKind::Op(Op::Greater) => CmpOp::Greater,
        TokenKind::Op(Op::GreaterEq) => CmpOp::GreaterEq,
        TokenKind::Op(Op::Equal) => CmpOp::Equal,
        TokenKind::Op(Op::NotEqual) => CmpOp::NotEqual,
        _ => return None,
    })
}

fn add_op(kind: &TokenKind) -> Option<ChainOp> {
    match kind {
        TokenKind::Op(Op::Plus) | TokenKind::WordOp(Op::Plus) => Some(ChainOp::Add),
        TokenKind::Op(Op::Minus) | TokenKind::WordOp(Op::Minus) => Some(ChainOp::Sub),
        _ => None,
    }
}

fn mul_op(kind: &TokenKind) -> Option<ChainOp> {
    match kind {
        TokenKind::Op(Op::Times) | TokenKind::WordOp(Op::Times) | TokenKind::Dot => {
            Some(ChainOp::Mul)
        }
        TokenKind::Op(Op::Divide) | TokenKind::WordOp(Op::Divide) => Some(ChainOp::Div),
        TokenKind::Op(Op::Modulo) | TokenKind::WordOp(Op::Modulo) => Some(ChainOp::Mod),
        _ => None,
    }
}

fn superscript_expr(negative: bool, digits: String, span: Span) -> Expr {
    let number = Expr {
        kind: ExprKind::Number(NumberLit::Decimal {
            int: digits,
            frac: String::new(),
            exponent: String::new(),
        }),
        span,
    };
    if !negative {
        return number;
    }
    Expr {
        kind: ExprKind::Prefix {
            op: Sign::Minus,
            operand: Box::new(number),
        },
        span,
    }
}

/// Builds a call and checks the arity of a builtin (spec §6.1: before evaluation).
fn make_call(
    callee: Callee,
    callee_span: Span,
    args: Vec<Expr>,
    style: CallStyle,
    span: Span,
) -> PResult<Expr> {
    if let Callee::Builtin(f) = callee {
        check_arity(f, args.len(), style, span)?;
    }
    Ok(Expr {
        kind: ExprKind::Call(Box::new(Call {
            callee,
            callee_span,
            args,
            style,
        })),
        span,
    })
}

fn check_arity(f: Func, got: usize, style: CallStyle, span: Span) -> PResult<()> {
    let name = f.names()[0];
    let (ok, wanted, message) = match f.arity() {
        Arity::Exactly(n) => (
            got == n,
            n,
            format!("{name} takes {n} argument{}, got {got}", plural(n)),
        ),
        Arity::AtLeast(n) => (
            got >= n,
            n,
            format!("{name} takes at least {n} argument{}, got {got}", plural(n)),
        ),
    };
    if ok {
        return Ok(());
    }
    let mut diag = Diagnostic::new(Kind::Arity, message, span);
    if style != CallStyle::Parens {
        let params: Vec<String> = ('a'..='z').take(wanted).map(String::from).collect();
        diag = diag.with_hint(format!("write `{name}({})`", params.join(", ")));
    }
    Err(diag)
}

/// The closest builtin or unit word (spec §6.1, §7.2.3).
fn suggestion(word: &str) -> Option<String> {
    let folded = builtins::fold_case(word);
    let limit = 2.min(word.chars().count().saturating_sub(1));
    // Names are compared without case (`folded`), unit symbols as written (`exact`).
    let mut folded_matcher = Matcher::new(&folded, limit);
    let mut exact_matcher = Matcher::new(word, limit);
    // The best word so far, as a prefix and the rest: only the chosen one is built.
    let mut best: Option<(usize, &'static str, &'static str)> = None;
    let mut consider = |d: usize, prefix: &'static str, rest: &'static str| {
        if d > 0 && d <= limit && best.is_none_or(|(bd, ..)| d < bd) {
            best = Some((d, prefix, rest));
        }
    };
    let names = builtins::Func::ALL
        .iter()
        .flat_map(|f| f.names().iter().copied())
        .chain(builtins::CONSTANTS.iter().map(|(name, _)| *name))
        .chain(builtins::WORD_OPS.iter().map(|(name, _)| *name));
    for name in names {
        consider(folded_matcher.distance(name.chars()), "", name);
    }
    // Only the unit words that could be close enough.
    let lengths = (word.chars().count(), folded.chars().count());
    table::suggestion_words_near(lengths, limit, |prefix, symbol, long| {
        let matcher = if long {
            &mut folded_matcher
        } else {
            &mut exact_matcher
        };
        consider(
            matcher.distance(prefix.chars().chain(symbol.chars())),
            prefix,
            symbol,
        );
    });
    best.map(|(_, prefix, rest)| format!("{prefix}{rest}"))
}

// ---- checks on a parsed body (spec §2.5.2, §7.9) ----

fn check_body(body: &Body, params: &[(String, Span)]) -> PResult<()> {
    let binding_error = check_bindings(body, params);
    let temperature_error = check_temperature(body);
    // Report the first one in source order (spec §6.1).
    match (binding_error, temperature_error) {
        (Some(a), Some(b)) => Err(if b.span.start < a.span.start { b } else { a }),
        (Some(e), None) | (None, Some(e)) => Err(e),
        (None, None) => Ok(()),
    }
}

fn check_bindings(body: &Body, params: &[(String, Span)]) -> Option<Diagnostic> {
    let names: Vec<&str> = body.bindings.iter().map(|b| b.name.as_str()).collect();
    for (i, binding) in body.bindings.iter().enumerate() {
        let name = &binding.name;
        if name == "ans" {
            return Some(Diagnostic::new(
                Kind::ReservedName,
                "`$ans` cannot be assigned",
                binding.name_span,
            ));
        }
        if params.iter().any(|(p, _)| p == name) {
            return Some(Diagnostic::new(
                Kind::DuplicateBinding,
                format!("`${name}` is already a parameter"),
                binding.name_span,
            ));
        }
        if names[..i].contains(&name.as_str()) {
            return Some(Diagnostic::new(
                Kind::DuplicateBinding,
                format!("`${name}` is bound twice"),
                binding.name_span,
            ));
        }
        let mut found = None;
        visit(&binding.value, &mut |e| {
            if found.is_none()
                && let ExprKind::Variable(v) = &e.kind
                && names[i..].contains(&v.as_str())
                && !names[..i].contains(&v.as_str())
            {
                found = Some(
                    Diagnostic::new(
                        Kind::UsedBeforeBound,
                        format!("local `${v}` is used before it is bound"),
                        e.span,
                    )
                    .with_hint(format!("move the binding of ${v} earlier")),
                );
            }
            true
        });
        if found.is_some() {
            return found;
        }
    }
    None
}

/// Visits `expr` and its sub-expressions in source order. `f` returns false to skip the
/// children of a node.
pub(crate) fn visit<'a>(expr: &'a Expr, f: &mut dyn FnMut(&'a Expr) -> bool) {
    if !f(expr) {
        return;
    }
    match &expr.kind {
        ExprKind::Number(_)
        | ExprKind::Quantity(_)
        | ExprKind::Unit(_)
        | ExprKind::Constant(_)
        | ExprKind::Variable(_)
        | ExprKind::Previous { .. }
        | ExprKind::StatementResult(_) => {}
        ExprKind::Group(inner) => visit(inner, f),
        ExprKind::Call(call) => {
            for arg in &call.args {
                visit(arg, f);
            }
        }
        ExprKind::Prefix { operand, .. } | ExprKind::Factorial { operand, .. } => visit(operand, f),
        ExprKind::Power { base, exponent, .. } => {
            visit(base, f);
            visit(exponent, f);
        }
        ExprKind::Chain(chain) => {
            visit(&chain.first, f);
            for link in &chain.rest {
                visit(&link.operand, f);
            }
        }
        ExprKind::Compare(c) => {
            visit(&c.lhs, f);
            visit(&c.rhs, f);
        }
        ExprKind::Convert(c) => visit(&c.value, f),
    }
}

/// The body's expressions in source order.
fn body_exprs(body: &Body) -> Vec<&Expr> {
    let bindings = body.bindings.iter().map(|b| &b.value);
    match body.style {
        BodyStyle::Where => std::iter::once(&body.result).chain(bindings).collect(),
        BodyStyle::Plain | BodyStyle::Block => {
            bindings.chain(std::iter::once(&body.result)).collect()
        }
    }
}

fn is_temperature(u: &UnitUse) -> bool {
    u.unit().unit.def().temperature
}

/// `20 °C` or `-40 °F`: a temperature scale may be used only in this form, as a whole value
/// or as the left side of `to` (spec §7.9).
fn is_temperature_literal(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Quantity(q) => {
            matches!(q.units.as_slice(), [u] if is_temperature(&u.unit) && u.power.is_none())
        }
        ExprKind::Prefix { operand, .. } => is_temperature_literal(operand),
        _ => false,
    }
}

fn temperature_error(unit: &UnitUse, span: Span, literal: Option<&Expr>) -> Diagnostic {
    let symbol = unit.unit().symbol();
    let hint = match literal {
        Some(e) => format!(
            "convert it to kelvin first: ({} to K)",
            render::expr_text(e)
        ),
        None => format!("write a number with the scale, such as (20 {symbol} to K)"),
    };
    Diagnostic::new(
        Kind::TemperatureContext,
        format!(
            "{symbol} is a temperature scale, not a unit, so it cannot be used in a calculation"
        ),
        span,
    )
    .with_hint(hint)
}

fn check_temperature(body: &Body) -> Option<Diagnostic> {
    body_exprs(body)
        .into_iter()
        .filter(|e| !is_temperature_literal(e))
        .find_map(check_temperature_expr)
}

/// The first use of `°C` or `°F` outside the places of spec §7.9.
fn check_temperature_expr(expr: &Expr) -> Option<Diagnostic> {
    let mut found: Option<Diagnostic> = None;
    visit(expr, &mut |e| {
        if found.is_some() {
            return false;
        }
        match &e.kind {
            // `-40 °F` inside a calculation: the error and its hint keep the sign.
            ExprKind::Prefix { operand, .. } if is_temperature_literal(e) => {
                if let ExprKind::Quantity(q) = &operand.kind
                    && let [u] = q.units.as_slice()
                {
                    found = Some(temperature_error(&u.unit, e.span, Some(e)));
                }
                return false;
            }
            ExprKind::Quantity(q) => {
                if let Some(u) = q.units.iter().find(|u| is_temperature(&u.unit)) {
                    found = Some(temperature_error(&u.unit, e.span, Some(e)));
                }
            }
            ExprKind::Unit(u) if is_temperature(u) => {
                found = Some(temperature_error(u, e.span, None));
            }
            ExprKind::Convert(c) => {
                if !is_temperature_literal(&c.value) {
                    found = check_temperature_expr(&c.value);
                }
                if found.is_none()
                    && let Target::Units { number, units } = &c.target
                {
                    let alone = number.is_none() && units.len() == 1;
                    if let Some(u) = units
                        .iter()
                        .find(|u| is_temperature(&u.unit) && !(alone && u.power.is_none()))
                    {
                        found = Some(temperature_error(&u.unit, u.span, None));
                    }
                }
                return false;
            }
            _ => {}
        }
        true
    });
    found
}
