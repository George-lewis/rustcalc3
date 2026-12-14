//! Colour (spec §5.7, §6.3). With colour off, the text is exactly the core's plain text.

use rustcalc3_core::text::{format_diagnostic, format_outcome};
use rustcalc3_core::{Diagnostic, Outcome, Rendered, Role};
use std::io::IsTerminal;

const RESET: &str = "\x1b[0m";
const GREEN_BOLD: &str = "\x1b[1;32m";
const GREEN: &str = "\x1b[32m";
const MAGENTA_BOLD: &str = "\x1b[1;35m";
const MAGENTA: &str = "\x1b[35m";
const YELLOW: &str = "\x1b[33m";
const CYAN: &str = "\x1b[36m";
const RED: &str = "\x1b[31m";
const BLUE: &str = "\x1b[34m";
const RED_BOLD: &str = "\x1b[1;31m";
const CYAN_BOLD: &str = "\x1b[1;36m";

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
}

impl Painter {
    pub(crate) fn new(when: crate::cli::ColorWhen) -> Self {
        Self {
            out: enabled(when, std::io::stdout().is_terminal()),
            err: enabled(when, std::io::stderr().is_terminal()),
        }
    }

    #[cfg(test)]
    pub(crate) fn plain() -> Self {
        Self {
            out: false,
            err: false,
        }
    }

    /// The output of a successful statement (spec §5.6).
    pub(crate) fn outcome(self, outcome: &Outcome) -> String {
        if !self.out {
            return format_outcome(outcome);
        }
        match outcome {
            Outcome::Value { echo, value, .. } => {
                format!("[ {} ] => {}", rendered(echo, false), paint(BLUE, value))
            }
            Outcome::Defined { echo } => format!("[ {} ]", rendered(echo, true)),
            Outcome::Variables(list) if !list.is_empty() => list
                .iter()
                .map(|(name, value)| {
                    format!(
                        "[ {} => {} ]",
                        variable(&format!("${name}")),
                        paint(BLUE, value)
                    )
                })
                .collect::<Vec<_>>()
                .join("\n"),
            Outcome::Functions(list) if !list.is_empty() => list
                .iter()
                .map(|echo| format!("[ {} ]", rendered(echo, true)))
                .collect::<Vec<_>>()
                .join("\n"),
            other => format_outcome(other),
        }
    }

    /// The output of a command in script echo mode (spec §5.4): `[ <command> ] => <output>`, or
    /// for output of several lines, `[ <command> ]` and then each line indented by two spaces.
    pub(crate) fn command(self, command: &str, output: &str) -> String {
        let command = if self.out {
            paint(CYAN, command)
        } else {
            command.to_owned()
        };
        if output.contains('\n') {
            let lines: Vec<String> = output.lines().map(|line| format!("  {line}")).collect();
            format!("[ {command} ]\n{}", lines.join("\n"))
        } else {
            format!("[ {command} ] => {output}")
        }
    }

    /// Only the value of an expression or assignment, for one-shot and script mode.
    pub(crate) fn value(self, value: &str) -> String {
        if self.out {
            paint(BLUE, value)
        } else {
            value.to_owned()
        }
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
            out.push_str(&paint(RED_BOLD, "error"));
            out.push_str(rest);
        }
        // After the message, lines come in pairs: a source line, then its carets. A count of
        // omitted calls and the hints can follow.
        let mut caret_next = false;
        for line in lines {
            out.push('\n');
            if let Some(hint) = line.strip_prefix("  hint:") {
                out.push_str("  ");
                out.push_str(&paint(CYAN_BOLD, "hint"));
                out.push(':');
                out.push_str(hint);
            } else if line.starts_with("  … ") && line.ends_with(" more calls …") {
                out.push_str(line);
            } else if caret_next {
                let carets = line.trim_start_matches(' ');
                out.push_str(&line[..line.len() - carets.len()]);
                out.push_str(&paint(RED, carets));
                caret_next = false;
            } else {
                out.push_str(line);
                caret_next = true;
            }
        }
        out
    }
}

fn paint(style: &str, text: &str) -> String {
    if text.is_empty() {
        String::new()
    } else {
        format!("{style}{text}{RESET}")
    }
}

/// `$name`: `$` green, the name green and bold.
fn variable(text: &str) -> String {
    match text.strip_prefix('$') {
        Some(name) => format!("{}{}", paint(GREEN, "$"), paint(GREEN_BOLD, name)),
        None => paint(GREEN_BOLD, text),
    }
}

/// An echo with a colour for each role. In a definition, the first ` = ` is cyan.
fn rendered(r: &Rendered, definition: bool) -> String {
    let mut out = String::new();
    let mut equals_done = !definition;
    for segment in &r.0 {
        let text = segment.text.as_str();
        let styled = match segment.role {
            Role::Operator if !equals_done && text.trim() == "=" => {
                equals_done = true;
                paint(CYAN, text)
            }
            Role::Operator => paint(GREEN_BOLD, text),
            Role::Function => match text.strip_prefix('#') {
                Some(name) => format!("{}{}", paint(MAGENTA, "#"), paint(MAGENTA_BOLD, name)),
                None => paint(GREEN_BOLD, text),
            },
            Role::Variable => variable(text),
            Role::Constant | Role::Unit => paint(YELLOW, text),
            Role::Keyword => paint(CYAN, text),
            Role::Paren => paint(RED, text),
            _ => text.to_owned(),
        };
        out.push_str(&styled);
    }
    out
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
