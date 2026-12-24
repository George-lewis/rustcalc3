//! Plain-text output, as the CLI prints it without colour (spec §5.6, §6.3, §6.4).
//!
//! The CLI and the transcript tests both use these functions, so the spec examples test the
//! same text that users see.

use crate::{Diagnostic, Outcome, Span};
use std::fmt::Write as _;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// `text` without its `_` digit separators, if it is decimal digits with each `_` between two
/// digits, as in a number (spec §2.2): `1_000_000` is `1000000`. Otherwise `None`. For
/// whole-number arguments: of commands (spec §2.5.1) and of options (spec §5.2).
#[must_use]
pub fn without_separators(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let digit = |i: usize| bytes.get(i).is_some_and(u8::is_ascii_digit);
    let ok = !text.is_empty()
        && bytes.iter().enumerate().all(|(i, &b)| {
            b.is_ascii_digit() || (b == b'_' && i > 0 && digit(i - 1) && digit(i + 1))
        });
    ok.then(|| text.replace('_', ""))
}

/// The text printed for a successful statement (spec §5.6), without a trailing newline. Empty
/// for [`Outcome::Empty`] and [`Outcome::Command`]. A note goes elsewhere: see [`format_note`].
#[must_use]
pub fn format_outcome(outcome: &Outcome) -> String {
    match outcome {
        Outcome::Value {
            echo,
            value,
            settings,
            inputs,
            ..
        } => {
            let mut out = format!("[ {echo} ] => {value}");
            if !settings.0.is_empty() {
                let _ = write!(out, "\n  with: {settings}");
            }
            if !inputs.is_empty() {
                let list: Vec<String> = inputs
                    .iter()
                    .map(|(n, v)| crate::input_text(n, v))
                    .collect();
                let _ = write!(out, "\n  inputs: {}", list.join(", "));
            }
            out
        }
        Outcome::Defined { echo } => format!("[ {echo} ]"),
        Outcome::Variables(list) if list.is_empty() => "No variables".to_owned(),
        Outcome::Variables(list) => list
            .iter()
            .map(|(name, value)| format!("[ ${name} => {value} ]"))
            .collect::<Vec<_>>()
            .join("\n"),
        Outcome::Functions(list) if list.is_empty() => "No functions".to_owned(),
        Outcome::Functions(list) => list
            .iter()
            .map(|echo| format!("[ {echo} ]"))
            .collect::<Vec<_>>()
            .join("\n"),
        Outcome::Message(text) => text.clone(),
        Outcome::Settings { entries, brief, .. } => settings_lines(entries, *brief)
            .into_iter()
            .map(|line| line.plain())
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

/// The output of a command, the text that [`format_command`] shows after it: a message, or a
/// list of settings. `None` for other outcomes.
#[must_use]
pub fn command_output(outcome: &Outcome) -> Option<String> {
    matches!(outcome, Outcome::Message(_) | Outcome::Settings { .. })
        .then(|| format_outcome(outcome))
}

/// One line of a settings list (spec §3.9), in parts, so that a program can colour them:
/// `display.precision = 4  (default 10, from rc:3)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingLine {
    /// The full name, padded so that the `=` signs line up.
    pub name: String,
    pub value: String,
    /// True if the value is not the default.
    pub changed: bool,
    /// What follows the value, with its leading spaces: `  (default 10, from rc:3)`; empty if
    /// nothing does.
    pub note: String,
    /// For one setting alone (`:get NAME`): what it does and the values it takes.
    pub about: Option<String>,
}

impl SettingLine {
    /// The line without colour.
    #[must_use]
    pub fn plain(&self) -> String {
        let mut line = format!("{} = {}{}", self.name, self.value, self.note);
        if let Some(about) = &self.about {
            line.push_str("\n  ");
            line.push_str(about);
        }
        line
    }
}

/// The lines of a settings list (spec §3.9). In a `brief` list, a setting at its default has
/// no note; one that was set says where (`from rc:3`), and its default if its value differs.
/// Without `brief`, each line also says that a value is the default, and what the setting
/// does.
#[must_use]
pub fn settings_lines(entries: &[crate::SettingEntry], brief: bool) -> Vec<SettingLine> {
    // In a brief list, a value longer than this, such as a prompt, does not push the notes of
    // the others to the right, and its default is not shown.
    const LONG: usize = 20;
    let width = entries.iter().map(|e| e.info.name.len()).max().unwrap_or(0);
    let value_width = entries
        .iter()
        .map(|e| e.value.chars().count())
        .filter(|&n| n <= LONG)
        .max()
        .unwrap_or(0);
    entries
        .iter()
        .map(|e| {
            let changed = e.value != e.default;
            let set = e.source != crate::Source::Default;
            let default = if brief && e.default.chars().count() > LONG {
                "differs".to_owned()
            } else {
                format!("default {}", e.default)
            };
            let note = match (changed, set) {
                (true, true) => format!("{default}, from {}", e.source),
                (true, false) => default,
                (false, true) if brief => format!("from {}", e.source),
                (false, true) => format!("the default, from {}", e.source),
                (false, false) if brief => String::new(),
                (false, false) => "the default".to_owned(),
            };
            let note = if note.is_empty() {
                note
            } else if brief {
                // Notes line up after the longest value.
                let pad = value_width.saturating_sub(e.value.chars().count());
                format!("{}  ({note})", " ".repeat(pad))
            } else {
                format!(" ({note})")
            };
            SettingLine {
                name: if brief {
                    format!("{:<width$}", e.info.name)
                } else {
                    e.info.name.to_owned()
                },
                value: e.value.clone(),
                changed,
                note,
                about: (!brief).then(|| format!("{}; {}", e.info.about, e.info.values)),
            }
        })
        .collect()
}

/// The output of a command, shown after the command so that it is clear where it came from
/// (spec §5.6): `[ <command> ] => <output>`, or for output of several lines, `[ <command> ]` and
/// then each line indented by two spaces. `<command>` is the statement without a trailing
/// comment.
#[must_use]
pub fn format_command(statement: &str, output: &str) -> String {
    let command = command_text(statement);
    if output.contains('\n') {
        // Empty lines stay empty, without trailing spaces.
        let lines: Vec<String> = output
            .lines()
            .map(|line| {
                if line.is_empty() {
                    String::new()
                } else {
                    format!("  {line}")
                }
            })
            .collect();
        format!("[ {command} ]\n{}", lines.join("\n"))
    } else {
        format!("[ {command} ] => {output}")
    }
}

/// The text of a command statement without a trailing comment.
#[must_use]
pub fn command_text(statement: &str) -> &str {
    statement
        .split_once("//")
        .map_or(statement, |(command, _)| command)
        .trim()
}

/// The note printed after an approximately decided result (spec §6.4), such as
/// `  note: decided by comparing 100 digits`; the CLI prints it on stderr.
#[must_use]
pub fn format_note(outcome: &Outcome) -> Option<String> {
    match outcome {
        Outcome::Value {
            note: Some(note), ..
        } => Some(format!("  note: {note}")),
        _ => None,
    }
}

/// The text printed for a failed statement (spec §6.3), without a trailing newline.
///
/// If a source has several lines, only the line that holds the start of the span is shown, and
/// the carets stop at the end of that line. Tabs are shown as one space each. For an error in a
/// user function, the call trace follows (spec §6.2).
///
/// Carets use display columns: wide characters such as CJK count as 2 (spec §6.3).
#[must_use]
pub fn format_diagnostic(diagnostic: &Diagnostic, source: &str) -> String {
    let mut out = format!("error: {}", diagnostic.message);
    if diagnostic.trace.is_empty() {
        push_source(&mut out, "", source, diagnostic.span);
    } else {
        // At most 8 frames: otherwise the first 3, a count, and the last 3 (spec §6.2).
        let frames = &diagnostic.trace;
        let shown: Vec<Option<usize>> = if frames.len() > 8 {
            (0..3)
                .map(Some)
                .chain(std::iter::once(None))
                .chain((frames.len() - 3..frames.len()).map(Some))
                .collect()
        } else {
            (0..frames.len()).map(Some).collect()
        };
        for entry in shown {
            let Some(i) = entry else {
                let _ = write!(out, "\n  … {} more calls …", frames.len() - 6);
                continue;
            };
            let frame = &frames[i];
            let place = frame
                .function
                .as_ref()
                .map_or_else(|| "input".to_owned(), |name| format!("#{name}"));
            let label = if i == 0 {
                format!("in {place}: ")
            } else {
                format!("called from {place}: ")
            };
            push_source(&mut out, &label, &frame.source, frame.span);
        }
    }
    for hint in &diagnostic.hints {
        out.push_str("\n  hint: ");
        out.push_str(hint);
    }
    out
}

/// Adds `  <label><line>` and the caret line under `span`.
fn push_source(out: &mut String, label: &str, source: &str, span: Span) {
    // Find the line that holds the start of the span, and the column within it.
    let mut line_start = 0;
    let mut line = "";
    let mut position = 0;
    for text in source.split('\n') {
        let len = text.chars().count();
        line = text;
        line_start = position;
        if span.start <= position + len {
            break;
        }
        position += len + 1;
    }
    let line_len = line.chars().count();
    let column = span.start.saturating_sub(line_start).min(line_len);
    let end = span.end.saturating_sub(line_start).clamp(column, line_len);
    // Columns are display columns: a wide character takes 2 (spec §6.3).
    let shown: Vec<char> = line
        .chars()
        .map(|c| if c == '\t' { ' ' } else { c })
        .collect();
    let columns = |chars: &[char]| -> usize { chars.iter().map(|&c| char_width(c)).sum() };
    let indent = columns(&shown[..column]);
    let width = columns(&shown[column..end]).max(1);

    out.push_str("\n  ");
    out.push_str(label);
    out.extend(shown.iter());
    out.push_str("\n  ");
    out.push_str(&" ".repeat(label.width() + indent));
    out.push_str(&"^".repeat(width));
}

/// The display width of a character; control characters and combining marks count as 0.
fn char_width(c: char) -> usize {
    UnicodeWidthChar::width(c).unwrap_or(0)
}

#[cfg(test)]
mod separator_tests {
    use super::without_separators;

    #[test]
    fn separators_only_between_digits() {
        assert_eq!(without_separators("1_000_000").as_deref(), Some("1000000"));
        assert_eq!(without_separators("42").as_deref(), Some("42"));
        for bad in ["", "_1", "1_", "1__0", "1_a", "-1", "1.5", "_"] {
            assert_eq!(without_separators(bad), None, "{bad}");
        }
    }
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

    #[test]
    fn carets_use_display_width() {
        // `数` is 2 columns wide, so the caret under `@` moves 2 columns.
        let d = Diagnostic::new(Kind::UnexpectedCharacter, "x", Span::new(4, 5));
        assert_eq!(
            format_diagnostic(&d, "$数 + @"),
            "error: x\n  $数 + @\n       ^"
        );
        let d = Diagnostic::new(Kind::UnexpectedCharacter, "x", Span::new(1, 3));
        assert_eq!(format_diagnostic(&d, "$数数"), "error: x\n  $数数\n   ^^^^");
    }
}
