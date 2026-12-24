//! Colour (spec §5.7, §6.3). With colour off, the text is exactly the core's plain text.

use crate::help::{Help, RowKind};
use rustcalc3_core::text::{format_diagnostic, format_outcome};
use rustcalc3_core::{Diagnostic, Highlight, Outcome, Rendered, Role};
use std::io::IsTerminal;

use crate::theme::{Part, Theme};

/// Whether colour is on for one output stream (spec §5.7).
pub(crate) fn enabled(when: crate::cli::ColorWhen, stream_is_terminal: bool) -> bool {
    match when {
        crate::cli::ColorWhen::Always => true,
        crate::cli::ColorWhen::Never => false,
        crate::cli::ColorWhen::Auto => {
            stream_is_terminal && std::env::var_os("NO_COLOR").is_none_or(|v| v.is_empty())
        }
    }
}

/// Colour decisions for stdout and stderr.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Painter {
    pub out: bool,
    pub err: bool,
    pub theme: &'static Theme,
}

/// Whether colour is on for stdout and for stderr (spec §5.7).
pub(crate) fn enabled_for(when: crate::cli::ColorWhen) -> (bool, bool) {
    (
        enabled(when, std::io::stdout().is_terminal()),
        enabled(when, std::io::stderr().is_terminal()),
    )
}

impl Painter {
    #[cfg(test)]
    pub(crate) fn plain() -> Self {
        Self {
            out: false,
            err: false,
            theme: Theme::default_theme(),
        }
    }

    /// The output of a successful statement (spec §5.6).
    pub(crate) fn outcome(self, outcome: &Outcome) -> String {
        if !self.out {
            return format_outcome(outcome);
        }
        let t = self.theme;
        match outcome {
            Outcome::Value {
                echo,
                value,
                settings,
                inputs,
                ..
            } => {
                let mut out = format!(
                    "[ {} ] => {}",
                    rendered(t, echo, false),
                    t.paint(Part::Result, value)
                );
                // The settings of a `with` clause (spec §2.5.3).
                if !settings.0.is_empty() {
                    out = format!(
                        "{out}\n  {} {}",
                        t.paint(Part::Hint, "with:"),
                        rendered(t, settings, false)
                    );
                }
                // The values the statement read (spec §5.6).
                if !inputs.is_empty() {
                    let list: Vec<String> = inputs
                        .iter()
                        .map(|(name, value)| {
                            let (name, relation, value) = rustcalc3_core::input_parts(name, value);
                            format!(
                                "{} {} {}",
                                variable(t, name),
                                t.paint(Part::Operator, relation),
                                t.paint(Part::Result, value)
                            )
                        })
                        .collect();
                    let comma = t.paint(Part::Punctuation, ",");
                    out = format!(
                        "{out}\n  {} {}",
                        t.paint(Part::Hint, "inputs:"),
                        list.join(&format!("{comma} "))
                    );
                }
                out
            }
            Outcome::Defined { echo } => format!("[ {} ]", rendered(t, echo, true)),
            Outcome::Variables(list) if !list.is_empty() => list
                .iter()
                .map(|(name, value)| {
                    format!(
                        "[ {} => {} ]",
                        variable(t, &format!("${name}")),
                        t.paint(Part::Result, value)
                    )
                })
                .collect::<Vec<_>>()
                .join("\n"),
            Outcome::Functions(list) if !list.is_empty() => list
                .iter()
                .map(|echo| format!("[ {} ]", rendered(t, echo, true)))
                .collect::<Vec<_>>()
                .join("\n"),
            other => format_outcome(other),
        }
    }

    /// `:help`, with the input of each row coloured as it is while typing, and the values of
    /// the examples in the result style.
    pub(crate) fn help(self, help: &Help) -> String {
        if !self.out {
            return help.lines().join("\n");
        }
        let t = self.theme;
        let mut lines = Vec::new();
        if !help.intro.is_empty() {
            lines.push(help.intro.clone());
        }
        for section in &help.sections {
            if !lines.is_empty() {
                lines.push(String::new());
            }
            lines.push(t.paint(Part::Heading, &format!("{}:", section.title)));
            let width = section.column_width();
            for row in &section.rows {
                let mut line = format!("  {}", input(t, &row.input, None));
                if !row.text.is_empty() {
                    line.push_str(&" ".repeat(row.padding(width)));
                    match row.kind {
                        RowKind::Example => {
                            line.push_str("=> ");
                            line.push_str(&t.paint(Part::Result, &row.text));
                        }
                        RowKind::Syntax | RowKind::Command => line.push_str(&row.text),
                    }
                }
                lines.push(line);
            }
        }
        if !help.outro.is_empty() {
            lines.push(String::new());
            lines.push(help.outro.clone());
        }
        lines.join("\n")
    }

    /// The output of a command after the command (spec §5.6), as
    /// [`format_command`](rustcalc3_core::text::format_command), with the command in colour.
    pub(crate) fn command(self, statement: &str, output: &str) -> String {
        let plain = rustcalc3_core::text::format_command(statement, output);
        if !self.out {
            return plain;
        }
        let command = rustcalc3_core::text::command_text(statement);
        // The plain text starts with `[ <command> ]`; colour that command.
        let rest = &plain[2 + command.len()..];
        format!("[ {}{rest}", self.theme.paint(Part::Command, command))
    }

    /// The output of a command (spec §3.9): a message, or a list of settings whose changed
    /// values are in the result colour and whose notes are in the hint colour. `None` for
    /// other outcomes.
    pub(crate) fn command_output(self, outcome: &Outcome) -> Option<String> {
        let Outcome::Settings { entries, brief, .. } = outcome else {
            return rustcalc3_core::text::command_output(outcome);
        };
        let lines = rustcalc3_core::text::settings_lines(entries, *brief);
        if !self.out {
            return rustcalc3_core::text::command_output(outcome);
        }
        let t = self.theme;
        let text = lines
            .iter()
            .map(|line| {
                let value = if line.changed {
                    t.paint(Part::Result, &line.value)
                } else {
                    line.value.clone()
                };
                let mut out = format!("{} = {value}{}", line.name, t.paint(Part::Hint, &line.note));
                if let Some(about) = &line.about {
                    out.push_str("\n  ");
                    out.push_str(&t.paint(Part::Hint, about));
                }
                out
            })
            .collect::<Vec<_>>()
            .join("\n");
        Some(text)
    }

    /// Only the value of an expression or assignment, for one-shot and script mode.
    pub(crate) fn value(self, value: &str) -> String {
        if self.out {
            self.theme.paint(Part::Result, value)
        } else {
            value.to_owned()
        }
    }

    /// How long a statement took (spec §5.12), for stderr: `  time: 1.2 ms`, or with `prefix`
    /// (`FILE:LINE: `), `FILE:LINE: time: 1.2 ms`.
    pub(crate) fn time(self, elapsed: std::time::Duration, prefix: &str) -> String {
        let lead = if prefix.is_empty() { "  " } else { prefix };
        let label = if self.err {
            self.theme.paint(Part::Hint, "time:")
        } else {
            "time:".to_owned()
        };
        format!("{lead}{label} {}", crate::timing::format(elapsed))
    }

    /// A diagnostic (spec §6.3), with `prefix` (`FILE:LINE: `) before `error:`.
    pub(crate) fn diagnostic(self, d: &Diagnostic, source: &str, prefix: &str) -> String {
        let text = format_diagnostic(d, source);
        if !self.err {
            return format!("{prefix}{text}");
        }
        let mut lines = text.lines();
        let mut out = String::new();
        if let Some(first) = lines.next() {
            let rest = first.strip_prefix("error").unwrap_or(first);
            out.push_str(prefix);
            out.push_str(&self.theme.paint(Part::Error, "error"));
            out.push_str(rest);
        }
        // After the message, lines come in pairs: a source line, then its carets. A count of
        // omitted calls and the hints can follow.
        let mut caret_next = false;
        for line in lines {
            out.push('\n');
            if let Some(hint) = line.strip_prefix("  hint:") {
                out.push_str("  ");
                out.push_str(&self.theme.paint(Part::Hint, "hint"));
                out.push(':');
                out.push_str(hint);
            } else if line.starts_with("  … ") && line.ends_with(" more calls …") {
                out.push_str(line);
            } else if caret_next {
                let carets = line.trim_start_matches(' ');
                out.push_str(&line[..line.len() - carets.len()]);
                out.push_str(&self.theme.paint(Part::Caret, carets));
                caret_next = false;
            } else {
                out.push_str(line);
                caret_next = true;
            }
        }
        out
    }
}

/// `$name`: the sigil and the name in their own styles.
fn variable(theme: &Theme, text: &str) -> String {
    match text.strip_prefix('$') {
        Some(name) => format!(
            "{}{}",
            theme.paint(Part::VariableSigil, "$"),
            theme.paint(Part::Variable, name)
        ),
        None => theme.paint(Part::Variable, text),
    }
}

/// An echo with a style for each role. In a definition, the first ` = ` has its own style.
fn rendered(theme: &Theme, r: &Rendered, definition: bool) -> String {
    let mut out = String::new();
    let mut equals_done = !definition;
    for segment in &r.0 {
        let text = segment.text.as_str();
        let styled = match segment.role {
            Role::Operator if !equals_done && text.trim() == "=" => {
                equals_done = true;
                theme.paint(Part::Definition, text)
            }
            Role::Operator => theme.paint(Part::Operator, text),
            Role::Function => match text.strip_prefix('#') {
                Some(name) => format!(
                    "{}{}",
                    theme.paint(Part::UserFunctionSigil, "#"),
                    theme.paint(Part::UserFunction, name)
                ),
                None => theme.paint(Part::Function, text),
            },
            Role::Variable => variable(theme, text),
            Role::Number => theme.paint(Part::Number, text),
            Role::Constant => theme.paint(Part::Constant, text),
            Role::Unit => theme.paint(Part::Unit, text),
            Role::Keyword => theme.paint(Part::Keyword, text),
            Role::Paren => theme.paint(Part::Paren, text),
            // Spaces are not styled, so that an underline or background stays on the text.
            Role::Punctuation if text.trim().is_empty() => text.to_owned(),
            Role::Punctuation => theme.paint(Part::Punctuation, text),
            _ => text.to_owned(),
        };
        out.push_str(&styled);
    }
    out
}

/// Input in the colours of the theme, as it is shown while typing (spec §5.3). `pair` is a
/// bracket pair to show in the `bracket_match` style.
pub(crate) fn input(theme: &Theme, line: &str, pair: Option<(usize, usize)>) -> String {
    let is_pair = |start: usize| pair.is_some_and(|(a, b)| a == start || b == start);
    let mut out = String::with_capacity(line.len() * 2);
    let mut done = 0;
    for (range, kind) in rustcalc3_core::highlight(line) {
        out.push_str(&line[done..range.start]);
        let part = if is_pair(range.start) {
            Part::BracketMatch
        } else {
            highlight_part(kind)
        };
        out.push_str(&theme.paint(part, &line[range.clone()]));
        done = range.end;
    }
    out.push_str(&line[done..]);
    out
}

fn highlight_part(kind: Highlight) -> Part {
    match kind {
        Highlight::Number => Part::Number,
        Highlight::Operator => Part::Operator,
        Highlight::Function => Part::Function,
        Highlight::UserFunction => Part::UserFunction,
        Highlight::UserFunctionSigil => Part::UserFunctionSigil,
        Highlight::Variable => Part::Variable,
        Highlight::VariableSigil => Part::VariableSigil,
        Highlight::Constant => Part::Constant,
        Highlight::Unit => Part::Unit,
        Highlight::Keyword => Part::Keyword,
        Highlight::Paren => Part::Paren,
        Highlight::Punctuation => Part::Punctuation,
        Highlight::Definition => Part::Definition,
        Highlight::Command => Part::Command,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcalc3_core::{Config, Session};

    fn strip(text: &str) -> String {
        let mut out = String::new();
        let mut chars = text.chars();
        while let Some(c) = chars.next() {
            if c == '\x1b' {
                for c in chars.by_ref() {
                    if c == 'm' {
                        break;
                    }
                }
            } else {
                out.push(c);
            }
        }
        out
    }

    /// With the codes removed, coloured text is exactly the plain text (spec §5.7).
    #[test]
    fn colour_changes_nothing_but_colour() {
        let colour = Painter {
            out: true,
            err: true,
            theme: Theme::default_theme(),
        };
        let mut s = Session::new(Config::default());
        for statement in [
            "#hyp $a $b = sqrt($a^2 + $b^2) where $c = 1",
            "$x = #hyp(3, 4 km/km) + pi",
            "5 km to m",
            "$",
            "#",
            ":set precision 4",
        ] {
            let outcome = s.execute(statement).unwrap();
            let painted = colour.outcome(&outcome);
            // Command output has no roles, so it stays plain.
            if !matches!(outcome, Outcome::Message(_)) {
                assert_ne!(painted, format_outcome(&outcome), "{statement}");
            }
            assert_eq!(strip(&painted), format_outcome(&outcome), "{statement}");
            assert_eq!(Painter::plain().outcome(&outcome), format_outcome(&outcome));
        }
        for statement in ["#f $x = 1/$x", "#g $y = #f($y - 1)"] {
            s.execute(statement).unwrap();
        }
        for statement in ["#g(1)", "2 × pie", "1 +"] {
            let d = s.execute(statement).unwrap_err();
            let painted = colour.diagnostic(&d, statement, "f:1: ");
            assert_eq!(
                strip(&painted),
                format!("f:1: {}", format_diagnostic(&d, statement))
            );
            assert!(painted.contains("\x1b[1;31merror\x1b[0m"));
            assert!(painted.contains("\x1b[31m^"));
        }
    }
}
