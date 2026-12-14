//! Colours for a line as it is typed (spec §5.3). The line is lexed, not parsed, so a line that
//! is not finished is coloured too.

use super::lexer::lex;
use super::token::TokenKind;
use std::ops::Range;

/// What a piece of a typed line is. The names follow the parts of a theme (spec §5.10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Highlight {
    Number,
    Operator,
    Function,
    UserFunction,
    UserFunctionSigil,
    Variable,
    VariableSigil,
    Constant,
    Unit,
    Keyword,
    Paren,
    Punctuation,
    /// The `=` of a function definition.
    Definition,
    /// A command name such as `:set`.
    Command,
}

/// The pieces of `line` to colour, as byte ranges in order. Text not in a piece (spaces,
/// comments, unknown words, errors) has no colour.
#[must_use]
pub fn highlight(line: &str) -> Vec<(Range<usize>, Highlight)> {
    // Token spans count characters; the caller needs bytes.
    let mut bytes: Vec<usize> = line.char_indices().map(|(i, _)| i).collect();
    bytes.push(line.len());
    let at = |chars: usize| bytes[chars.min(bytes.len() - 1)];

    let mut pieces = Vec::new();
    let trimmed = line.trim_start();
    if trimmed.starts_with(':') {
        // A command: its name, then its arguments as ordinary tokens.
        let start = line.len() - trimmed.len();
        let end = trimmed
            .find(char::is_whitespace)
            .map_or(line.len(), |i| start + i);
        pieces.push((start..end, Highlight::Command));
        let offset = line[..end].chars().count();
        for (range, kind) in tokens(&line[end..], false) {
            pieces.push((at(range.start + offset)..at(range.end + offset), kind));
        }
        return pieces;
    }
    let definition = line.trim_start().starts_with('#');
    for (range, kind) in tokens(line, definition) {
        pieces.push((at(range.start)..at(range.end), kind));
    }
    pieces
}

/// Pieces by character ranges. `definition`: the first `=` is the `=` of a definition.
fn tokens(source: &str, definition: bool) -> Vec<(Range<usize>, Highlight)> {
    let mut pieces = Vec::new();
    let mut equals_done = !definition;
    for token in lex(source) {
        let span = token.span.start..token.span.end;
        let kind = match token.kind {
            TokenKind::Number(_) => Highlight::Number,
            TokenKind::Variable(_) => {
                pieces.push((span.start..span.start + 1, Highlight::VariableSigil));
                pieces.push((span.start + 1..span.end, Highlight::Variable));
                continue;
            }
            TokenKind::Function(_) => {
                pieces.push((span.start..span.start + 1, Highlight::UserFunctionSigil));
                pieces.push((span.start + 1..span.end, Highlight::UserFunction));
                continue;
            }
            TokenKind::Previous { .. } | TokenKind::StatementResult(_) => Highlight::Variable,
            TokenKind::Dollar => Highlight::VariableSigil,
            TokenKind::Hash => Highlight::UserFunctionSigil,
            TokenKind::Keyword(_) | TokenKind::Arrow => Highlight::Keyword,
            TokenKind::Assign if !equals_done => {
                equals_done = true;
                Highlight::Definition
            }
            TokenKind::WordOp(_)
            | TokenKind::Op(_)
            | TokenKind::Dot
            | TokenKind::Superscript(_)
            | TokenKind::Assign => Highlight::Operator,
            TokenKind::Builtin(_) => Highlight::Function,
            TokenKind::Constant(_) => Highlight::Constant,
            TokenKind::Unit(_) => Highlight::Unit,
            TokenKind::LParen | TokenKind::RParen | TokenKind::LBrace | TokenKind::RBrace => {
                Highlight::Paren
            }
            TokenKind::Comma | TokenKind::Semicolon | TokenKind::Colon => Highlight::Punctuation,
            TokenKind::Word(_) | TokenKind::Newline | TokenKind::Error(_) => continue,
        };
        pieces.push((span, kind));
    }
    pieces
}

/// The byte position of the bracket that matches the one just before the cursor, or else the
/// one under it, as `(bracket, match)`. Only `( )` and `{ }` count, and only as tokens, so a
/// bracket in a comment is ignored. A bracket without a match gives `None`.
#[must_use]
pub fn matching_bracket(line: &str, cursor: usize) -> Option<(usize, usize)> {
    let mut bytes: Vec<usize> = line.char_indices().map(|(i, _)| i).collect();
    bytes.push(line.len());
    // Brackets as (byte position, opening, pair): 0 for ( ), 1 for { }.
    let brackets: Vec<(usize, bool, u8)> = lex(line)
        .into_iter()
        .filter_map(|t| {
            let (open, pair) = match t.kind {
                TokenKind::LParen => (true, 0),
                TokenKind::RParen => (false, 0),
                TokenKind::LBrace => (true, 1),
                TokenKind::RBrace => (false, 1),
                _ => return None,
            };
            Some((bytes[t.span.start], open, pair))
        })
        .collect();
    let before = line[..cursor.min(line.len())]
        .char_indices()
        .next_back()
        .map(|(i, _)| i);
    let index = before
        .and_then(|b| brackets.iter().position(|&(p, ..)| p == b))
        .or_else(|| brackets.iter().position(|&(p, ..)| p == cursor))?;
    let (position, open, pair) = brackets[index];
    let mut depth = 0usize;
    let candidates: Box<dyn Iterator<Item = &(usize, bool, u8)>> = if open {
        Box::new(brackets[index + 1..].iter())
    } else {
        Box::new(brackets[..index].iter().rev())
    };
    for &(p, o, kind) in candidates {
        if kind != pair {
            continue;
        }
        if o == open {
            depth += 1;
        } else if depth == 0 {
            return Some((position, p));
        } else {
            depth -= 1;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(line: &str) -> Vec<(&str, Highlight)> {
        highlight(line)
            .into_iter()
            .map(|(r, h)| (&line[r], h))
            .collect()
    }

    #[test]
    fn pieces() {
        use Highlight as H;
        assert_eq!(
            shown("2 pi * sqrt($r) to km"),
            [
                ("2", H::Number),
                ("pi", H::Constant),
                ("*", H::Operator),
                ("sqrt", H::Function),
                ("(", H::Paren),
                ("$", H::VariableSigil),
                ("r", H::Variable),
                (")", H::Paren),
                ("to", H::Keyword),
                ("km", H::Unit),
            ]
        );
        assert_eq!(
            shown("#f $x = $x == 1"),
            [
                ("#", H::UserFunctionSigil),
                ("f", H::UserFunction),
                ("$", H::VariableSigil),
                ("x", H::Variable),
                ("=", H::Definition),
                ("$", H::VariableSigil),
                ("x", H::Variable),
                ("==", H::Operator),
                ("1", H::Number),
            ]
        );
        // Unfinished lines are coloured too; unknown words and comments are not.
        assert_eq!(
            shown("π × (1 + zork // note"),
            [
                ("π", H::Constant),
                ("×", H::Operator),
                ("(", H::Paren),
                ("1", H::Number),
                ("+", H::Operator),
            ]
        );
        assert_eq!(
            shown("  :set precision 50"),
            [(":set", H::Command), ("50", H::Number)]
        );
    }

    #[test]
    fn brackets() {
        // Just before the cursor first, then under it.
        assert_eq!(matching_bracket("(1 + (2))", 9), Some((8, 0)));
        assert_eq!(matching_bracket("(1 + (2))", 8), Some((7, 5)));
        assert_eq!(matching_bracket("(1 + (2))", 0), Some((0, 8)));
        assert_eq!(matching_bracket("{ (1) }", 1), Some((0, 6)));
        // Unicode before a bracket: positions are bytes.
        assert_eq!(matching_bracket("(π)", 4), Some((3, 0)));
        // No match, no bracket, or a bracket in a comment.
        assert_eq!(matching_bracket("(1 + 2", 1), None);
        assert_eq!(matching_bracket("1 + 2", 3), None);
        assert_eq!(matching_bracket("1 // (", 6), None);
    }
}
