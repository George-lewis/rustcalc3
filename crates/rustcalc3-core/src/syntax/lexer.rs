//! The lexer (spec §2.1–§2.2, §7.3.3, §7.4). It is context-free: a word is classified from fixed
//! tables, and the only look-ahead past a token is the `min` rule (spec §2.2.4).

use super::token::{BaseStyle, NumberLit, Superscript, Token, TokenKind};
use crate::builtins::{self, Func, Op};
use crate::diag::{Diagnostic, Kind, Span};
use crate::units::table;

/// Statements longer than this are rejected (spec §2.6).
pub(crate) const MAX_INPUT_BYTES: usize = 64 * 1024;

/// Turns a statement into tokens. Never fails: lexical errors become [`TokenKind::Error`]
/// tokens, and lexing goes on after them.
pub(crate) fn lex(source: &str) -> Vec<Token> {
    let chars: Vec<char> = source.chars().collect();
    if source.len() > MAX_INPUT_BYTES {
        let span = Span::new(0, chars.len());
        return vec![Token {
            kind: TokenKind::Error(Diagnostic::new(
                Kind::InputTooLong,
                "input is longer than 64 KiB",
                span,
            )),
            span,
        }];
    }
    let mut lexer = Lexer {
        chars,
        pos: 0,
        tokens: Vec::new(),
    };
    lexer.run();
    lexer.tokens
}

/// For `_`, 1; for `_N` with ASCII digits N, N (as large as fits). Otherwise `None`.
fn previous_result(word: &str) -> Option<usize> {
    let digits = word.strip_prefix('_')?;
    if digits.is_empty() {
        return Some(1);
    }
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(digits.parse().unwrap_or(usize::MAX))
}

/// True while `input` has a `{` that is not closed (spec §2.1).
pub(crate) fn is_incomplete(input: &str) -> bool {
    open_blocks(input) > 0
}

/// The number of `{` in `input` that are not closed. Comments are skipped.
pub(crate) fn open_blocks(input: &str) -> usize {
    let mut depth: usize = 0;
    for token in lex(input) {
        match token.kind {
            TokenKind::LBrace => depth += 1,
            TokenKind::RBrace => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    depth
}

/// Identifier characters (spec §2.2.3): XID plus `_`. `·` (U+00B7) is `XID_Continue` in Unicode,
/// but here it is the unit product (spec §7.4), so it is excluded.
fn is_ident_start(c: char) -> bool {
    c == '_' || unicode_ident::is_xid_start(c)
}

fn is_ident_continue(c: char) -> bool {
    c != '·' && unicode_ident::is_xid_continue(c)
}

fn superscript_digit(c: char) -> Option<char> {
    match c {
        '⁰' => Some('0'),
        '¹' => Some('1'),
        '²' => Some('2'),
        '³' => Some('3'),
        '⁴' => Some('4'),
        '⁵' => Some('5'),
        '⁶' => Some('6'),
        '⁷' => Some('7'),
        '⁸' => Some('8'),
        '⁹' => Some('9'),
        _ => None,
    }
}

/// `digits = digit { [ "_" ] digit }` over a slice of characters, for digits in `radix`.
fn valid_digits(s: &[char], radix: u32) -> bool {
    !s.is_empty()
        && s.first() != Some(&'_')
        && s.last() != Some(&'_')
        && s.windows(2).all(|w| !(w[0] == '_' && w[1] == '_'))
        && s.iter().all(|&c| c == '_' || c.is_digit(radix))
}

fn strip_underscores(s: &[char]) -> String {
    s.iter().filter(|&&c| c != '_').collect()
}

struct Lexer {
    chars: Vec<char>,
    pos: usize,
    tokens: Vec<Token>,
}

impl Lexer {
    fn peek(&self, offset: usize) -> Option<char> {
        self.chars.get(self.pos + offset).copied()
    }

    fn text(&self, start: usize, end: usize) -> String {
        self.chars[start..end].iter().collect()
    }

    fn push(&mut self, kind: TokenKind, start: usize) {
        self.tokens.push(Token {
            kind,
            span: Span::new(start, self.pos),
        });
    }

    fn error(&mut self, kind: Kind, message: String, start: usize) {
        let span = Span::new(start, self.pos);
        self.tokens.push(Token {
            kind: TokenKind::Error(Diagnostic::new(kind, message, span)),
            span,
        });
    }

    fn run(&mut self) {
        while let Some(c) = self.peek(0) {
            let start = self.pos;
            if c == '\n' {
                self.pos += 1;
                self.push(TokenKind::Newline, start);
            } else if c.is_whitespace() {
                self.pos += 1;
            } else if c == '/' && self.peek(1) == Some('/') {
                while self.peek(0).is_some_and(|c| c != '\n') {
                    self.pos += 1;
                }
            } else if c.is_ascii_digit() || c == '.' {
                self.number();
            } else if is_ident_start(c) {
                self.word();
            } else if c == '$' || c == '#' {
                self.sigil(c);
            } else if c == '@' {
                self.statement_result();
            } else {
                self.symbol(c);
            }
        }
    }

    fn take_while(&mut self, f: impl Fn(char) -> bool) -> usize {
        while self.peek(0).is_some_and(&f) {
            self.pos += 1;
        }
        self.pos
    }

    fn number(&mut self) {
        let start = self.pos;
        let run_end = self.take_while(|c| c.is_ascii_digit() || c == '.' || c == '_');
        let run = &self.chars[start..run_end];

        if run == ['0'] && matches!(self.peek(0), Some('x' | 'o' | 'b')) {
            self.prefixed(start);
            return;
        }
        if self.peek(0) == Some('\'') {
            self.radix_literal(start);
            return;
        }

        // number = digits [ "." [ digits ] ] [ exponent ] | "." digits [ exponent ]
        let (int, frac) = match run.iter().position(|&c| c == '.') {
            Some(dot) => (&run[..dot], Some(&run[dot + 1..])),
            None => (run, None),
        };
        let valid = match frac {
            None => valid_digits(int, 10),
            Some(frac) if int.is_empty() => valid_digits(frac, 10),
            Some(frac) => valid_digits(int, 10) && (frac.is_empty() || valid_digits(frac, 10)),
        };
        if !valid {
            let text = self.text(start, run_end);
            self.error(
                Kind::MalformedNumber,
                format!("malformed number `{text}`"),
                start,
            );
            return;
        }
        let int = strip_underscores(int);
        let frac = frac.map_or_else(String::new, strip_underscores);

        // The exponent is part of the number only if a digit follows the `e` and sign.
        let mut exponent = String::new();
        if matches!(self.peek(0), Some('e' | 'E')) {
            let sign_len = usize::from(matches!(self.peek(1), Some('+' | '-')));
            if self.peek(1 + sign_len).is_some_and(|c| c.is_ascii_digit()) {
                if self.peek(1) == Some('-') {
                    exponent.push('-');
                }
                self.pos += 1 + sign_len;
                let digits_start = self.pos;
                let digits_end = self.take_while(|c| c.is_ascii_digit());
                exponent.push_str(&self.text(digits_start, digits_end));
            }
        }
        self.push(
            TokenKind::Number(NumberLit::Decimal {
                int,
                frac,
                exponent,
            }),
            start,
        );
    }

    /// The run after a prefix or `'`: letters, digits, `.` and `_` (spec §2.2.2).
    fn based_run(&mut self) -> usize {
        self.take_while(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_')
    }

    fn malformed(&mut self, start: usize) {
        let text = self.text(start, self.pos);
        self.error(
            Kind::MalformedNumber,
            format!("malformed number `{text}`"),
            start,
        );
    }

    fn prefixed(&mut self, start: usize) {
        let radix = match self.peek(0) {
            Some('x') => 16,
            Some('o') => 8,
            _ => 2,
        };
        self.pos += 1;
        let digits_start = self.pos;
        let digits_end = self.based_run();
        let digits = &self.chars[digits_start..digits_end];
        if !valid_digits(digits, radix) {
            self.malformed(start);
            return;
        }
        let int = strip_underscores(digits).to_ascii_lowercase();
        let written = strip_underscores(&self.chars[start..digits_end]);
        self.push(
            TokenKind::Number(NumberLit::Based {
                radix,
                int,
                frac: String::new(),
                style: BaseStyle::Prefix,
                written,
            }),
            start,
        );
    }

    fn radix_literal(&mut self, start: usize) {
        let radix_text: String = self.chars[start..self.pos].iter().collect();
        self.pos += 1; // the `'`
        let digits_start = self.pos;
        let digits_end = self.based_run();
        let radix = if radix_text.len() <= 2 && radix_text.chars().all(|c| c.is_ascii_digit()) {
            radix_text
                .parse::<u32>()
                .ok()
                .filter(|r| (2..=36).contains(r))
        } else {
            None
        };
        let Some(radix) = radix else {
            self.malformed(start);
            return;
        };
        let digits = &self.chars[digits_start..digits_end];
        let (int, frac) = match digits.iter().position(|&c| c == '.') {
            Some(dot) => (&digits[..dot], Some(&digits[dot + 1..])),
            None => (digits, None),
        };
        if !valid_digits(int, radix) || frac.is_some_and(|f| !valid_digits(f, radix)) {
            self.malformed(start);
            return;
        }
        let int = strip_underscores(int).to_ascii_lowercase();
        let frac = frac.map_or_else(String::new, |f| strip_underscores(f).to_ascii_lowercase());
        let written = strip_underscores(&self.chars[start..digits_end]);
        self.push(
            TokenKind::Number(NumberLit::Based {
                radix,
                int,
                frac,
                style: BaseStyle::Radix,
                written,
            }),
            start,
        );
    }

    fn ident(&mut self) -> String {
        let start = self.pos;
        self.pos += 1;
        let end = self.take_while(is_ident_continue);
        self.text(start, end)
    }

    /// The next character after spaces and tabs on this line.
    fn next_on_line(&self) -> Option<char> {
        self.chars[self.pos..]
            .iter()
            .copied()
            .find(|&c| c == '\n' || !c.is_whitespace())
    }

    fn word(&mut self) {
        let start = self.pos;
        let word = self.ident();
        // `_` and `_N` name earlier results (spec §2.2.4, §3.5).
        if let Some(back) = previous_result(&word) {
            let bare = word == "_";
            self.push(TokenKind::Previous { back, bare }, start);
            return;
        }
        // The `min` rule comes before the tables (spec §2.2.4).
        if word == "min"
            && self.next_on_line() != Some('(')
            && let Some(unit) = table::lookup_word("min")
        {
            self.push(TokenKind::Unit(unit), start);
            return;
        }
        let folded = builtins::fold_case(&word);
        let kind = if let Some(k) = builtins::keyword(&folded) {
            TokenKind::Keyword(k)
        } else if let Some(op) = builtins::word_op(&folded) {
            TokenKind::WordOp(op)
        } else if let Some(f) = builtins::function(&folded) {
            TokenKind::Builtin(f)
        } else if let Some(c) = builtins::constant(&folded) {
            TokenKind::Constant(c)
        } else if let Some(unit) = table::lookup_word(&word) {
            TokenKind::Unit(unit)
        } else {
            TokenKind::Word(word)
        };
        self.push(kind, start);
    }

    fn sigil(&mut self, sigil: char) {
        let start = self.pos;
        self.pos += 1;
        if self.peek(0).is_some_and(is_ident_start) {
            let name = self.ident();
            let kind = if sigil == '$' {
                TokenKind::Variable(name)
            } else {
                TokenKind::Function(name)
            };
            self.push(kind, start);
        } else if sigil == '$' {
            self.push(TokenKind::Dollar, start);
        } else {
            self.push(TokenKind::Hash, start);
        }
    }

    fn symbol(&mut self, c: char) {
        let start = self.pos;
        let next = self.peek(1);
        let (kind, len) = match (c, next) {
            ('-', Some('>')) => (TokenKind::Arrow, 2),
            ('*', Some('*')) => (TokenKind::Op(Op::Power), 2),
            ('<', Some('=')) => (TokenKind::Op(Op::LessEq), 2),
            ('>', Some('=')) => (TokenKind::Op(Op::GreaterEq), 2),
            ('=', Some('=')) => (TokenKind::Op(Op::Equal), 2),
            ('!', Some('=')) => (TokenKind::Op(Op::NotEqual), 2),
            ('°', Some('C' | 'F')) => {
                let symbol: String = [c, next.unwrap_or('C')].iter().collect();
                match table::lookup_word(&symbol) {
                    Some(unit) => (TokenKind::Unit(unit), 2),
                    None => return self.unexpected(start),
                }
            }
            ('°', _) => match table::lookup_word("°") {
                Some(unit) => (TokenKind::Unit(unit), 1),
                None => return self.unexpected(start),
            },
            ('+', _) => (TokenKind::Op(Op::Plus), 1),
            ('-' | '−', _) => (TokenKind::Op(Op::Minus), 1),
            ('*' | '×', _) => (TokenKind::Op(Op::Times), 1),
            ('⋅' | '·', _) => (TokenKind::Dot, 1),
            ('/' | '÷', _) => (TokenKind::Op(Op::Divide), 1),
            ('%', _) => (TokenKind::Op(Op::Modulo), 1),
            ('^', _) => (TokenKind::Op(Op::Power), 1),
            ('<', _) => (TokenKind::Op(Op::Less), 1),
            ('≤', _) => (TokenKind::Op(Op::LessEq), 1),
            ('>', _) => (TokenKind::Op(Op::Greater), 1),
            ('≥', _) => (TokenKind::Op(Op::GreaterEq), 1),
            ('≠', _) => (TokenKind::Op(Op::NotEqual), 1),
            ('!', _) => (TokenKind::Op(Op::Factorial), 1),
            ('√', _) => (TokenKind::Builtin(Func::Sqrt), 1),
            ('=', _) => (TokenKind::Assign, 1),
            ('(', _) => (TokenKind::LParen, 1),
            (')', _) => (TokenKind::RParen, 1),
            (',', _) => (TokenKind::Comma, 1),
            (':', _) => (TokenKind::Colon, 1),
            ('{', _) => (TokenKind::LBrace, 1),
            ('}', _) => (TokenKind::RBrace, 1),
            (';', _) => (TokenKind::Semicolon, 1),
            _ => return self.superscript_or_unexpected(start),
        };
        self.pos += len;
        self.push(kind, start);
    }

    fn superscript_or_unexpected(&mut self, start: usize) {
        let negative = self.peek(0) == Some('⁻');
        let first_digit = usize::from(negative);
        if self.peek(first_digit).and_then(superscript_digit).is_none() {
            return self.unexpected(start);
        }
        self.pos += first_digit;
        let mut digits = String::new();
        while let Some(d) = self.peek(0).and_then(superscript_digit) {
            digits.push(d);
            self.pos += 1;
        }
        self.push(
            TokenKind::Superscript(Superscript { negative, digits }),
            start,
        );
    }

    /// `@N`: the result of statement N (spec §2.2.4, §3.5).
    fn statement_result(&mut self) {
        let start = self.pos;
        self.pos += 1;
        let end = self.take_while(is_ident_continue);
        let digits = self.text(start + 1, end);
        if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
            let number = digits.parse().unwrap_or(u64::MAX);
            self.push(TokenKind::StatementResult(number), start);
        } else if digits.is_empty() {
            self.pos = start;
            self.unexpected(start);
        } else {
            self.error(
                Kind::UnexpectedCharacter,
                format!("`@{digits}` is not a statement number; write `@` and digits, as `@5`"),
                start,
            );
        }
    }

    fn unexpected(&mut self, start: usize) {
        self.pos += 1;
        let c = self.chars[start];
        self.error(
            Kind::UnexpectedCharacter,
            format!("unexpected character `{c}`"),
            start,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builtins::{Const, Keyword};
    use proptest::prelude::*;

    /// A compact description of a token, for readable tests.
    fn show(t: &Token) -> String {
        match &t.kind {
            TokenKind::Number(NumberLit::Decimal {
                int,
                frac,
                exponent,
            }) => {
                let mut s = format!("num:{int}");
                if !frac.is_empty() {
                    s = format!("{s}.{frac}");
                }
                if !exponent.is_empty() {
                    s = format!("{s}e{exponent}");
                }
                s
            }
            TokenKind::Number(NumberLit::Based {
                radix, int, frac, ..
            }) => {
                if frac.is_empty() {
                    format!("based{radix}:{int}")
                } else {
                    format!("based{radix}:{int}.{frac}")
                }
            }
            TokenKind::Variable(n) => format!("${n}"),
            TokenKind::Function(n) => format!("#{n}"),
            TokenKind::Dollar => "$".into(),
            TokenKind::Hash => "#".into(),
            TokenKind::Keyword(k) => format!("kw:{k:?}"),
            TokenKind::WordOp(o) => format!("wordop:{o:?}"),
            TokenKind::Op(o) => format!("op:{o:?}"),
            TokenKind::Builtin(f) => format!("fn:{}", f.names()[0]),
            TokenKind::Constant(c) => format!("const:{c:?}"),
            TokenKind::Unit(u) => format!("unit:{}", u.unit.symbol()),
            TokenKind::Word(w) => format!("word:{w}"),
            TokenKind::Previous { back, bare } => format!("prev:{back}:{bare}"),
            TokenKind::StatementResult(n) => format!("at:{n}"),
            TokenKind::Superscript(s) => {
                format!("sup:{}{}", if s.negative { "-" } else { "" }, s.digits)
            }
            TokenKind::Error(d) => format!("error:{}:{}", d.kind, d.message),
            other => format!("{other:?}"),
        }
    }

    fn toks(source: &str) -> Vec<String> {
        lex(source).iter().map(show).collect()
    }

    fn spans(source: &str) -> Vec<(usize, usize)> {
        lex(source)
            .iter()
            .map(|t| (t.span.start, t.span.end))
            .collect()
    }

    #[test]
    fn exponent_table_spec_2_2_2() {
        assert_eq!(toks("2e3"), ["num:2e3"]);
        assert_eq!(toks("2e-3"), ["num:2e-3"]);
        assert_eq!(toks("2e+3"), ["num:2e3"]);
        assert_eq!(toks("2e"), ["num:2", "const:E"]);
        assert_eq!(toks("2e - 3"), ["num:2", "const:E", "op:Minus", "num:3"]);
        assert_eq!(toks("2ex"), ["num:2", "word:ex"]);
        assert_eq!(toks("2E3"), ["num:2e3"]);
    }

    #[test]
    fn decimal_numbers() {
        assert_eq!(toks("1_000_000"), ["num:1000000"]);
        assert_eq!(toks("0.1"), ["num:0.1"]);
        assert_eq!(toks(".5"), ["num:.5"]);
        assert_eq!(toks("10."), ["num:10"]);
        assert_eq!(toks("1.5e-7"), ["num:1.5e-7"]);
        assert_eq!(toks("1.e5"), ["num:1e5"]);
        assert_eq!(toks("23"), ["num:23"]);
        assert_eq!(toks("2 3"), ["num:2", "num:3"]);
    }

    #[test]
    fn malformed_numbers_spec_2_2_2() {
        for bad in ["1.2.3", "1..2", ".", "1__0", "1_", "1._5"] {
            assert_eq!(
                toks(bad),
                [format!("error:malformed-number:malformed number `{bad}`")],
                "{bad}"
            );
        }
        // `_1` is a name, not a number: an earlier result (spec §3.5)
        assert_eq!(toks("_1"), ["prev:1:false"]);
        assert_eq!(toks("_"), ["prev:1:true"]);
        assert_eq!(toks("_x1"), ["word:_x1"]);
        // the whole run is one error
        assert_eq!(spans("1.2.3 + 1"), [(0, 5), (6, 7), (8, 9)]);
    }

    #[test]
    fn based_numbers_spec_2_2_2() {
        assert_eq!(toks("0xff"), ["based16:ff"]);
        assert_eq!(toks("0xFF"), ["based16:ff"]);
        assert_eq!(toks("0o755"), ["based8:755"]);
        assert_eq!(toks("0b1010_0101"), ["based2:10100101"]);
        assert_eq!(toks("16'ff"), ["based16:ff"]);
        assert_eq!(toks("36'zz"), ["based36:zz"]);
        assert_eq!(toks("2'0.1"), ["based2:0.1"]);
        assert_eq!(toks("3'0.1"), ["based3:0.1"]);
        assert_eq!(toks("16'f_f"), ["based16:ff"]);
        // no exponent in another base
        assert_eq!(toks("0x1e5"), ["based16:1e5"]);
        // uppercase prefixes are not prefixes
        assert_eq!(toks("0XFF"), ["num:0", "word:XFF"]);
        assert_eq!(toks("0B"), ["num:0", "unit:B"]);
        // a lowercase prefix always starts a based literal
        assert_eq!(
            toks("0bit"),
            ["error:malformed-number:malformed number `0bit`"]
        );
        assert_eq!(toks("0 bit"), ["num:0", "unit:bit"]);
        for bad in [
            "0b102", "0xff.8", "0x", "16'", "37'1", "1'0", "8'9", "100'1", "0x_f",
        ] {
            assert_eq!(
                toks(bad),
                [format!("error:malformed-number:malformed number `{bad}`")],
                "{bad}"
            );
        }
    }

    #[test]
    fn based_literal_keeps_its_spelling_for_the_echo() {
        let t = lex("0xF_F 16'f_f");
        let written: Vec<_> = t
            .iter()
            .map(|t| match &t.kind {
                TokenKind::Number(NumberLit::Based { written, style, .. }) => {
                    (written.clone(), *style)
                }
                k => panic!("{k:?}"),
            })
            .collect();
        assert_eq!(
            written,
            [
                ("0xFF".to_owned(), BaseStyle::Prefix),
                ("16'ff".to_owned(), BaseStyle::Radix)
            ]
        );
    }

    #[test]
    fn names_spec_2_2_3() {
        assert_eq!(toks("$ΔT $größe $x_1"), ["$ΔT", "$größe", "$x_1"]);
        assert_eq!(
            toks("$🍕"),
            ["$", "error:unexpected-character:unexpected character `🍕`"]
        );
        assert_eq!(toks("$1x"), ["$", "num:1", "word:x"]);
        assert_eq!(toks("$ x"), ["$", "word:x"]);
        assert_eq!(toks("#"), ["#"]);
        assert_eq!(toks("#area"), ["#area"]);
        assert_eq!(toks("$Rate $rate"), ["$Rate", "$rate"]);
    }

    #[test]
    fn words_spec_2_2_4() {
        assert_eq!(toks("SIN Sin sin"), ["fn:sin", "fn:sin", "fn:sin"]);
        assert_eq!(toks("pie"), ["word:pie"]);
        assert_eq!(toks("pi π Pi"), ["const:Pi", "const:Pi", "const:Pi"]);
        assert_eq!(toks("e E"), ["const:E", "const:E"]);
        assert_eq!(toks("plus MOD"), ["wordop:Plus", "wordop:Modulo"]);
        assert_eq!(toks("to TO where"), ["kw:To", "kw:To", "kw:Where"]);
        // target words are ordinary words; the parser reads them after `to`
        assert_eq!(toks("hex"), ["word:hex"]);
        assert_eq!(toks("√"), ["fn:sqrt"]);
        assert_eq!(toks("root"), ["fn:sqrt"]);
    }

    #[test]
    fn min_rule_spec_2_2_4() {
        assert_eq!(toks("min"), ["unit:min"]);
        assert_eq!(toks("5 min"), ["num:5", "unit:min"]);
        assert_eq!(toks("min 3 5"), ["unit:min", "num:3", "num:5"]);
        assert_eq!(toks("min(3, 4)")[0], "fn:min");
        assert_eq!(toks("min (3)")[0], "fn:min");
        assert_eq!(toks("MIN 3 4")[0], "fn:min");
        assert_eq!(toks("Min 3")[0], "fn:min");
        // the `(` must be on the same line
        assert_eq!(toks("min\n(3)")[0], "unit:min");
        assert_eq!(toks("minute minutes")[0], "unit:min");
    }

    #[test]
    fn symbols_spec_2_2_5() {
        assert_eq!(toks("**"), ["op:Power"]);
        assert_eq!(toks("5!=120"), ["num:5", "op:NotEqual", "num:120"]);
        assert_eq!(toks("(5!) == 120")[2], "op:Factorial");
        assert_eq!(toks("−"), ["op:Minus"]);
        assert_eq!(toks("× ÷ ⋅ ·"), ["op:Times", "op:Divide", "Dot", "Dot"]);
        assert_eq!(
            toks("≤ <= ≥ >= ≠ =="),
            [
                "op:LessEq",
                "op:LessEq",
                "op:GreaterEq",
                "op:GreaterEq",
                "op:NotEqual",
                "op:Equal"
            ]
        );
        assert_eq!(toks("{ ; }"), ["LBrace", "Semicolon", "RBrace"]);
        assert_eq!(
            toks("@"),
            ["error:unexpected-character:unexpected character `@`"]
        );
        assert_eq!(toks("@12"), ["at:12"]);
        assert_eq!(toks("2@3"), ["num:2", "at:3"]);
        assert_eq!(
            toks("1 @ 2"),
            [
                "num:1",
                "error:unexpected-character:unexpected character `@`",
                "num:2"
            ]
        );
    }

    #[test]
    fn comments_spec_2_2_1() {
        assert_eq!(toks("$tax = 0.13 // HST"), ["$tax", "Assign", "num:0.13"]);
        assert_eq!(toks("// only a comment"), Vec::<String>::new());
        assert_eq!(toks("1 // a\n2"), ["num:1", "Newline", "num:2"]);
        assert_eq!(toks("6 / 2"), ["num:6", "op:Divide", "num:2"]);
    }

    #[test]
    fn units_spec_7_3_and_7_4() {
        assert_eq!(toks("5 km/h"), ["num:5", "unit:km", "op:Divide", "unit:h"]);
        assert_eq!(toks("m²"), ["unit:m", "sup:2"]);
        assert_eq!(toks("s⁻¹"), ["unit:s", "sup:-1"]);
        assert_eq!(toks("3²"), ["num:3", "sup:2"]);
        assert_eq!(
            toks("m⁻"),
            [
                "unit:m",
                "error:unexpected-character:unexpected character `⁻`"
            ]
        );
        assert_eq!(toks("30°"), ["num:30", "unit:°"]);
        assert_eq!(toks("20 °C"), ["num:20", "unit:°C"]);
        assert_eq!(toks("°F"), ["unit:°F"]);
        assert_eq!(toks("degC degF"), ["unit:°C", "unit:°F"]);
        assert_eq!(toks("kg·m"), ["unit:kg", "Dot", "unit:m"]);
        assert_eq!(toks("µs μs us"), ["unit:µs", "unit:µs", "unit:µs"]);
        assert_eq!(
            toks("kΩ Ω ohm \u{2126}"),
            ["unit:kΩ", "unit:Ω", "unit:Ω", "unit:Ω"]
        );
        assert_eq!(toks("->"), ["Arrow"]);
        assert_eq!(toks("2->3"), ["num:2", "Arrow", "num:3"]);
        assert_eq!(toks("60 mph to km/h")[2], "kw:To");
    }

    #[test]
    fn spans_are_char_positions() {
        // `×` is two bytes but one position (spec §2.1)
        assert_eq!(spans("2 × pie"), [(0, 1), (2, 3), (4, 7)]);
        assert_eq!(spans("$x=1"), [(0, 2), (2, 3), (3, 4)]);
    }

    #[test]
    fn input_too_long_spec_2_6() {
        let long = "1".repeat(MAX_INPUT_BYTES + 1);
        assert_eq!(
            toks(&long),
            ["error:input-too-long:input is longer than 64 KiB"]
        );
    }

    #[test]
    fn incomplete_blocks_spec_2_1() {
        assert!(is_incomplete("#f $a = {"));
        assert!(is_incomplete("#f $a = {\n  $b = 1"));
        assert!(!is_incomplete("#f $a = { $a }"));
        assert!(!is_incomplete("1 + 2"));
        assert!(!is_incomplete("// {"));
        assert!(!is_incomplete("(1 +"));
        assert!(!is_incomplete("}"));
        assert!(is_incomplete("{ {\n}"));
    }

    #[test]
    fn identifier_characters() {
        // spec §7.4: these are identifier characters
        for c in ['\u{b5}', '\u{3bc}', '\u{3a9}', '\u{2126}', 'π', 'τ', 'φ'] {
            assert!(is_ident_start(c), "{c}");
        }
        // spec §7.3.3, §7.4: these are not
        for c in ['·', '²', '³', '¹', '⁻', '°', '√', '×'] {
            assert!(!is_ident_continue(c), "{c}");
        }
    }

    #[test]
    fn keyword_and_constant_types() {
        assert_eq!(lex("where e")[0].kind, TokenKind::Keyword(Keyword::Where));
        assert_eq!(lex("where e")[1].kind, TokenKind::Constant(Const::E));
    }

    fn check_spans(source: &str) {
        let len = source.chars().count();
        let mut last_end = 0;
        for t in lex(source) {
            assert!(t.span.start >= last_end, "overlapping tokens in {source:?}");
            assert!(t.span.start <= t.span.end && t.span.end <= len);
            // every token covers at least one character
            assert!(t.span.end > t.span.start || len == 0);
            last_end = t.span.end;
        }
    }

    proptest! {
        // The lexer never panics, and its spans are ordered and inside the input (G5).
        #[test]
        fn lexer_never_panics_on_any_text(s in "\\PC*") {
            check_spans(&s);
        }

        #[test]
        fn lexer_never_panics_on_token_soup(
            s in "[0-9a-zA-Z_.'$#xob(){};,:=<>!+*/^%°·⋅×÷√−²³⁻ \n µΩπ-]{0,40}"
        ) {
            check_spans(&s);
            let _ = is_incomplete(&s);
        }
    }
}
