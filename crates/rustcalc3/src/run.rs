//! Script mode and the RC file (spec §5.4, §5.5): statements read from a text.

use crate::style::Painter;
use rustcalc3_core::{Diagnostic, Outcome, Session};
use std::io::Write;

/// One statement and the line it starts on, counting from 1.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Statement {
    pub text: String,
    pub line: usize,
}

/// Splits a text into statements: one per line, except that the lines of an open block are
/// joined (spec §5.4). A block still open at the end is returned as it is; running it gives the
/// *unclosed block* error.
pub(crate) fn statements(source: &str) -> Vec<Statement> {
    let mut out = Vec::new();
    let mut text = String::new();
    let mut start = 0;
    for (i, line) in source.lines().enumerate() {
        if text.is_empty() {
            start = i + 1;
            text.push_str(line);
        } else {
            text.push('\n');
            text.push_str(line);
        }
        if !Session::is_incomplete(&text) {
            out.push(Statement {
                text: std::mem::take(&mut text),
                line: start,
            });
        }
    }
    if !text.is_empty() {
        out.push(Statement { text, line: start });
    }
    out
}

/// The line of a diagnostic: the line of the statement that holds the start of its span, or for
/// an error inside a function, of the call in the statement (spec §5.4).
pub(crate) fn line_of(d: &Diagnostic, statement: &Statement) -> usize {
    let span = d.trace.last().map_or(d.span, |frame| frame.span);
    let newlines = statement
        .text
        .chars()
        .take(span.start)
        .filter(|&c| c == '\n')
        .count();
    statement.line + newlines
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    /// Script mode: print results, with the full echo if `echo`.
    Script { echo: bool },
    /// The RC file: silent, except for errors.
    Rc,
}

/// Runs every statement of `source` in order. Errors are reported with `name:LINE: ` in front,
/// and running continues. Returns true if every statement succeeded. `:quit` stops reading.
pub(crate) fn run(
    session: &mut Session,
    source: &str,
    name: &str,
    mode: Mode,
    painter: Painter,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> bool {
    let mut ok = true;
    for statement in statements(source) {
        match session.execute(&statement.text) {
            Ok(Outcome::Quit) => break,
            Ok(outcome) => {
                let Mode::Script { echo } = mode else {
                    continue;
                };
                let text = match &outcome {
                    // With --echo, comment lines and blank lines are copied, for context.
                    Outcome::Empty if echo => Some(statement.text.clone()),
                    Outcome::Empty => None,
                    Outcome::Value { plain, .. } if !echo => Some(painter.value(plain)),
                    Outcome::Defined { .. } if !echo => None,
                    // With --echo, a command is shown before its output, so that the output
                    // cannot be mistaken for a line of the script.
                    Outcome::Message(text) if echo => {
                        Some(painter.command(command_text(&statement.text), text))
                    }
                    other => Some(painter.outcome(other)),
                };
                if let Some(text) = text {
                    let _ = writeln!(out, "{text}");
                }
                if let Outcome::Value {
                    note: Some(note), ..
                } = &outcome
                {
                    let _ = writeln!(err, "{name}:{}: note: {note}", statement.line);
                }
            }
            Err(d) => {
                ok = false;
                let prefix = format!("{name}:{}: ", line_of(&d, &statement));
                let _ = writeln!(err, "{}", painter.diagnostic(&d, &statement.text, &prefix));
            }
        }
    }
    ok
}

/// The text of a command statement without a trailing comment, for the echo.
pub(crate) fn command_text(statement: &str) -> &str {
    statement
        .split_once("//")
        .map_or(statement, |(command, _)| command)
        .trim()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcalc3_core::Config;

    #[test]
    fn statements_join_the_lines_of_a_block() {
        let s = statements("1\n{ $a = 2\n  $a }\n\n// x\n{ 3");
        let got: Vec<(&str, usize)> = s.iter().map(|s| (s.text.as_str(), s.line)).collect();
        assert_eq!(
            got,
            [
                ("1", 1),
                ("{ $a = 2\n  $a }", 2),
                ("", 4),
                ("// x", 5),
                ("{ 3", 6)
            ]
        );
    }

    fn script(source: &str, echo: bool) -> (String, String, bool) {
        let mut session = Session::new(Config::default());
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let ok = run(
            &mut session,
            source,
            "f",
            Mode::Script { echo },
            Painter::plain(),
            &mut out,
            &mut err,
        );
        (
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
            ok,
        )
    }

    #[test]
    fn script_output_spec_5_4() {
        assert_eq!(
            script("$r = 2\npi $r^2\n", false),
            ("2\n12.56637061\n".into(), String::new(), true)
        );
        assert_eq!(
            script("#f $x = $x\n$\n#\n:set precision 4\n", false).0,
            "No variables\n[ #f($x) = $x ]\nprecision = 4\n"
        );
        assert_eq!(
            script("$r = 2\n#f $x = $x\n", true).0,
            "[ $r = 2 ] => 2\n[ #f($x) = $x ]\n"
        );
        // With --echo, comment lines and blank lines are copied; without, they print nothing.
        let source = "// Area of a circle.\n  // radius in m\n\n$r = 2 // trailing\n";
        assert_eq!(
            script(source, true).0,
            "// Area of a circle.\n  // radius in m\n\n[ $r = 2 ] => 2\n"
        );
        assert_eq!(script(source, false).0, "2\n");
        // With --echo, a command is shown before its output.
        assert_eq!(
            script(":set precision 4 // fewer\n$x = 1\n:unset $x\n", true).0,
            "[ :set precision 4 ] => precision = 4\n[ $x = 1 ] => 1\n[ :unset $x ] => Removed $x\n"
        );
        let listing = script(":set\n", true).0;
        assert!(listing.starts_with("[ :set ]\n  precision = 10\n  display = decimal\n"));
    }

    #[test]
    fn errors_have_file_and_line_and_running_continues() {
        let (out, err, ok) = script("1\n1/0\n{ $a = 2;\n  $nope }\n3", false);
        assert_eq!(out, "1\n3\n");
        assert!(!ok);
        assert_eq!(
            err,
            "f:2: error: division by zero\n  1/0\n  ^^^\n\
             f:4: error: unknown variable `$nope`\n    $nope }\n    ^^^^^\n"
        );
        // An error inside a function: the line of the call.
        let (_, err, _) = script("#g $x = 1/$x\n\n#g(0)", false);
        assert!(
            err.starts_with("f:3: error: division by zero\n  in #g: 1/$x"),
            "{err}"
        );
        // A block still open at the end: the line of its `{`.
        let (_, err, _) = script("1\n{ $a = 1\n$a", false);
        assert!(err.starts_with("f:2: error:"), "{err}");
    }

    #[test]
    fn notes_and_quit() {
        let (out, err, ok) = script("sqrt 2 + sqrt 3 == sqrt(5 + 2 sqrt 6)\n:quit\n1/0", false);
        assert_eq!(out, "1\n");
        assert_eq!(err, "f:1: note: decided by comparing 100 digits\n");
        assert!(ok);
    }

    #[test]
    fn rc_mode_is_silent_except_for_errors() {
        let mut session = Session::new(Config::default());
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let source = "$g = 9.8\nsqrt 2 + sqrt 3 == sqrt(5 + 2 sqrt 6)\n$oops";
        let ok = run(
            &mut session,
            source,
            "rc",
            Mode::Rc,
            Painter::plain(),
            &mut out,
            &mut err,
        );
        assert!(!ok);
        assert_eq!(out, b"");
        assert!(
            String::from_utf8(err)
                .unwrap()
                .starts_with("rc:3: error: unknown variable `$oops`")
        );
        assert!(session.execute("$g").is_ok());
    }
}
