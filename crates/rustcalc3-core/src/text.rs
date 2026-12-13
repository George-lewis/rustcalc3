//! Plain-text output, as the CLI prints it without colour (spec §5.6, §6.3, §6.4).
//!
//! The CLI and the transcript tests both use these functions, so the spec examples test the
//! same text that users see.

use crate::{Diagnostic, Outcome};

/// The text printed for a successful statement. Empty for [`Outcome::Empty`] and
/// [`Outcome::Quit`].
#[must_use]
pub fn format_outcome(outcome: &Outcome) -> String {
    match outcome {
        Outcome::Empty | Outcome::Quit => String::new(),
        Outcome::Message(text) => text.clone(),
    }
}

/// The text printed for a failed statement (spec §6.3), without a trailing newline.
///
/// If `source` has several lines, only the line that holds the start of the span is shown, and
/// the carets stop at the end of that line. Tabs are shown as one space each.
///
/// Carets use one column per `char`. Display width (wide characters count as 2) is added in
/// stage 7.
#[must_use]
pub fn format_diagnostic(diagnostic: &Diagnostic, source: &str) -> String {
    let mut out = format!("error: {}", diagnostic.message);

    // Find the line that holds the start of the span, and the column within it.
    let mut line_start = 0;
    let mut line = "";
    let mut position = 0;
    for text in source.split('\n') {
        let len = text.chars().count();
        line = text;
        line_start = position;
        if diagnostic.span.start <= position + len {
            break;
        }
        position += len + 1;
    }
    let line_len = line.chars().count();
    let column = diagnostic
        .span
        .start
        .saturating_sub(line_start)
        .min(line_len);
    let end = diagnostic
        .span
        .end
        .saturating_sub(line_start)
        .clamp(column, line_len);
    let width = (end - column).max(1);

    out.push_str("\n  ");
    out.extend(line.chars().map(|c| if c == '\t' { ' ' } else { c }));
    out.push_str("\n  ");
    out.push_str(&" ".repeat(column));
    out.push_str(&"^".repeat(width));
    for hint in &diagnostic.hints {
        out.push_str("\n  hint: ");
        out.push_str(hint);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::format_diagnostic;
    use crate::{Diagnostic, Kind, Span};

    fn render(span: Span, source: &str) -> String {
        format_diagnostic(&Diagnostic::new(Kind::UnexpectedToken, "msg", span), source)
    }

    #[test]
    fn carets_under_span() {
        // spec §6.3, example "1 < 2 < 3"
        assert_eq!(
            render(Span::new(6, 7), "1 < 2 < 3"),
            "error: msg\n  1 < 2 < 3\n        ^"
        );
    }

    #[test]
    fn empty_span_at_end_is_one_caret_after_last_char() {
        // spec §6.3, example "1 + 2 +"
        assert_eq!(
            render(Span::new(7, 7), "1 + 2 +"),
            "error: msg\n  1 + 2 +\n         ^"
        );
    }

    #[test]
    fn multi_line_source_shows_the_line_of_the_span() {
        // spec §6.3: only the line that holds the start of the span
        let source = "{\n  $a = 1\n  $b +\n}";
        // "$b" starts at char 13: "{\n" is 2, "  $a = 1\n" is 9, then "  " is 2.
        assert_eq!(
            render(Span::new(13, 15), source),
            "error: msg\n    $b +\n    ^^"
        );
    }

    #[test]
    fn span_past_line_end_is_cut() {
        assert_eq!(render(Span::new(1, 9), "ab\ncd"), "error: msg\n  ab\n   ^");
    }

    #[test]
    fn hints_follow_carets() {
        let d = Diagnostic::new(Kind::UnknownName, "unknown name `pie`", Span::new(4, 7))
            .with_hint("did you mean `pi`?");
        assert_eq!(
            format_diagnostic(&d, "2 × pie"),
            "error: unknown name `pie`\n  2 × pie\n      ^^^\n  hint: did you mean `pi`?"
        );
    }
}
