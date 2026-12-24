//! Prompt templates (spec §5.10, decision 0009).
//!
//! A template is text with brace groups: placeholders (`{time}`, `{ans:8}`), styles
//! (`{bold green}`, `{@keyword}`) and `{reset}`. It is parsed once and rendered before each line.

use crate::theme::{self, Part, Theme};
use jiff::ZonedDateTime;
use rustcalc3_core::{Compare, Config, Display, Summary, UnitDisplay};
use std::time::Duration;

/// The default prompts (spec §5.3, §5.10.1): the time and the statement number, the time of
/// the last statement if it took 100 ms or more, a mark after a failure, the last result, and
/// `❯`; while a block is open, the depth and `...`. Colours come
/// from the theme.
pub(crate) const DEFAULT: &str = "{@paren}{time} [{@number}{n}{@paren}]{reset} {@hint}{elapsed:100ms}{reset} {@error}{status}{reset}{@result}{ans}{reset} {@keyword}❯{reset} ";
pub(crate) const DEFAULT_CONTINUATION: &str = "{@paren}{depth}...{reset} {@keyword}❯{reset} ";

/// A prompt for when a default does not parse, which a test rules out.
const FALLBACK: &str = "> ";

/// The width of `{ans}` without an argument.
const ANS_WIDTH: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Piece {
    Text(String),
    /// An escape sequence that starts a style.
    Style(String),
    /// The style of a theme part.
    Part(Part),
    Reset,
    Field(Field),
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Field {
    Time(String),
    Date(String),
    Number,
    Ans(usize),
    Status(String),
    /// How long the last statement took, if at least this long.
    Elapsed(Duration),
    Precision,
    Display,
    Base,
    Units,
    Compare,
    Vars,
    Funcs,
    Depth,
}

/// A parsed prompt template.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Template {
    pieces: Vec<Piece>,
}

/// What a template needs to know when it is rendered.
pub(crate) struct Context<'a> {
    pub now: ZonedDateTime,
    /// The number of the next statement, from 1.
    pub number: u64,
    /// The last statement failed.
    pub failed: bool,
    /// How long the last statement took; `None` before the first.
    pub elapsed: Option<Duration>,
    /// Open blocks.
    pub depth: usize,
    pub config: &'a Config,
    /// Facts about the session; the argument is the width for `$ans`.
    pub summary: &'a mut dyn FnMut(usize) -> Summary,
}

impl Template {
    /// Parses a template. Problems are errors that name the brace group.
    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        if text.contains(['\n', '\r']) {
            return Err("a prompt cannot contain a line break".to_owned());
        }
        let mut pieces = Vec::new();
        let mut literal = String::new();
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '{' if chars.peek() == Some(&'{') => {
                    chars.next();
                    literal.push('{');
                }
                '}' if chars.peek() == Some(&'}') => {
                    chars.next();
                    literal.push('}');
                }
                '}' => return Err("a `}` without a `{`; write `}}` for a brace".to_owned()),
                '{' => {
                    let mut group = String::new();
                    loop {
                        match chars.next() {
                            Some('}') => break,
                            Some(c) => group.push(c),
                            None => {
                                return Err(format!(
                                    "`{{{group}` is not closed; write `{{{{` for a brace"
                                ));
                            }
                        }
                    }
                    if !literal.is_empty() {
                        pieces.push(Piece::Text(std::mem::take(&mut literal)));
                    }
                    pieces.push(piece(&group)?);
                }
                c => literal.push(c),
            }
        }
        if !literal.is_empty() {
            pieces.push(Piece::Text(literal));
        }
        Ok(Self { pieces })
    }

    /// Renders the template: the plain text, for the line editor to measure, and the styled
    /// text, to show. With `colour` off, both are the plain text.
    pub(crate) fn render(
        &self,
        context: &mut Context,
        theme: &Theme,
        colour: bool,
    ) -> (String, String) {
        let mut plain = String::new();
        let mut styled = String::new();
        let mut styled_now = false;
        let mut start_style = |styled: &mut String, sequence: &str| {
            if styled_now {
                styled.push_str(theme::RESET);
            }
            styled.push_str(sequence);
            styled_now = !sequence.is_empty();
        };
        // A space right after a value that is empty is dropped, so that `{ans} ` leaves no
        // gap before the first result. Styles in between do not count (spec §5.10.1).
        let mut after_empty = false;
        for piece in &self.pieces {
            match piece {
                Piece::Text(text) => {
                    let text = match text.strip_prefix(' ') {
                        Some(rest) if after_empty => rest,
                        _ => text,
                    };
                    after_empty = false;
                    plain.push_str(text);
                    styled.push_str(text);
                }
                Piece::Style(sequence) if colour => start_style(&mut styled, sequence),
                Piece::Part(part) if colour => start_style(&mut styled, theme.style(*part)),
                Piece::Reset if colour => start_style(&mut styled, ""),
                Piece::Style(_) | Piece::Part(_) | Piece::Reset => {}
                Piece::Field(field) => {
                    let value = clean(&value(field, context));
                    after_empty = value.is_empty();
                    plain.push_str(&value);
                    styled.push_str(&value);
                }
            }
        }
        start_style(&mut styled, "");
        (plain, styled)
    }
}

/// One brace group, without the braces.
fn piece(group: &str) -> Result<Piece, String> {
    if group == "reset" {
        return Ok(Piece::Reset);
    }
    if let Some(name) = group.strip_prefix('@') {
        return theme::part_named(name)
            .map(Piece::Part)
            .ok_or_else(|| format!("`{{{group}}}`: unknown theme part `{name}`"));
    }
    let (name, argument) = match group.split_once(':') {
        Some((name, argument)) => (name, Some(argument)),
        None => (group, None),
    };
    let no_argument = |field: Field| match argument {
        None => Ok(Piece::Field(field)),
        Some(_) => Err(format!("`{{{name}}}` takes no argument")),
    };
    match name {
        "time" | "date" => {
            let default = if name == "time" {
                "%H:%M:%S"
            } else {
                "%Y-%m-%d"
            };
            let format = argument.unwrap_or(default).to_owned();
            // Find a bad format now, not when the prompt is shown.
            jiff::fmt::strtime::format(&format, &ZonedDateTime::now())
                .map_err(|e| format!("`{{{group}}}`: {e}"))?;
            Ok(Piece::Field(if name == "time" {
                Field::Time(format)
            } else {
                Field::Date(format)
            }))
        }
        "ans" => match argument {
            None => Ok(Piece::Field(Field::Ans(ANS_WIDTH))),
            Some(width) => width
                .parse()
                .map(|w| Piece::Field(Field::Ans(w)))
                .map_err(|_| {
                    format!("`{{{group}}}`: the width must be a whole number, such as {{ans:8}}")
                }),
        },
        "status" => Ok(Piece::Field(Field::Status(
            argument.unwrap_or("✗ ").to_owned(),
        ))),
        "elapsed" => match argument {
            None => Ok(Piece::Field(Field::Elapsed(Duration::ZERO))),
            Some(min) => crate::timing::parse_duration(min)
                .map(|d| Piece::Field(Field::Elapsed(d)))
                .ok_or_else(|| {
                    format!(
                        "`{{{group}}}`: the minimum must be a number and a unit (ns, us, ms, s, \
                         min, h), such as {{elapsed:500ms}}"
                    )
                }),
        },
        "n" => no_argument(Field::Number),
        "precision" => no_argument(Field::Precision),
        "display" => no_argument(Field::Display),
        "base" => no_argument(Field::Base),
        "units" => no_argument(Field::Units),
        "compare" => no_argument(Field::Compare),
        "vars" => no_argument(Field::Vars),
        "funcs" => no_argument(Field::Funcs),
        "depth" => no_argument(Field::Depth),
        _ => match theme::sgr(group) {
            Ok(sequence) => Ok(Piece::Style(sequence)),
            Err(_) => Err(format!("unknown placeholder or style `{{{group}}}`")),
        },
    }
}

fn value(field: &Field, c: &mut Context) -> String {
    match field {
        Field::Time(format) | Field::Date(format) => {
            jiff::fmt::strtime::format(format, &c.now).unwrap_or_default()
        }
        Field::Number => c.number.to_string(),
        Field::Ans(width) => (c.summary)(*width).ans.unwrap_or_default(),
        Field::Status(text) if c.failed => text.clone(),
        Field::Status(_) => String::new(),
        Field::Elapsed(min) => c
            .elapsed
            .filter(|d| d >= min)
            .map_or_default(crate::timing::format),
        Field::Precision => c.config.precision.to_string(),
        Field::Display => match c.config.display {
            Display::Fraction => "fraction",
            Display::Decimal => "decimal",
        }
        .to_owned(),
        Field::Base => match c.config.base {
            10 => "dec".to_owned(),
            16 => "hex".to_owned(),
            8 => "oct".to_owned(),
            2 => "bin".to_owned(),
            b => b.to_string(),
        },
        Field::Units => match c.config.units {
            UnitDisplay::Best => "best",
            UnitDisplay::Base => "base",
            UnitDisplay::Written => "written",
        }
        .to_owned(),
        Field::Compare => match c.config.compare {
            Compare::Strict => "strict",
            Compare::Tolerant => "tolerant",
        }
        .to_owned(),
        Field::Vars => (c.summary)(0).variables.to_string(),
        Field::Funcs => (c.summary)(0).functions.to_string(),
        Field::Depth => c.depth.to_string(),
    }
}

/// A value without control characters, so that it cannot break the line or add a style.
fn clean(value: &str) -> String {
    value
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

/// The prompts to use: the config file's templates, or the defaults. A template with a problem
/// gives a warning and its default is used.
pub(crate) fn templates(
    prompt: Option<&str>,
    continuation: Option<&str>,
    warn: &mut dyn FnMut(String),
) -> (Template, Template) {
    let mut load = |key: &str, text: Option<&str>, default: &str| {
        let default = || {
            Template::parse(default).unwrap_or_else(|_| Template {
                pieces: vec![Piece::Text(FALLBACK.to_owned())],
            })
        };
        match text.map(Template::parse) {
            Some(Ok(template)) => template,
            Some(Err(e)) => {
                let path = crate::config::path()
                    .map_or_else(|| "config.toml".to_owned(), |p| p.display().to_string());
                warn(format!("{path}: `{key}`: {e}; using the default prompt"));
                default()
            }
            None => default(),
        }
    };
    (
        load("prompt", prompt, DEFAULT),
        load("continuation_prompt", continuation, DEFAULT_CONTINUATION),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::{Timestamp, tz::TimeZone};

    fn render_with(text: &str, failed: bool, colour: bool) -> (String, String) {
        render_after(text, failed, colour, Duration::from_micros(1500))
    }

    /// As `render_with`, after a statement that took `elapsed`.
    fn render_after(text: &str, failed: bool, colour: bool, elapsed: Duration) -> (String, String) {
        let config = Config::default();
        let mut summary = |width: usize| Summary {
            ans: Some(if width == 0 || width >= 12 {
                "0.6666666667".to_owned()
            } else {
                "0.667".to_owned()
            }),
            variables: 2,
            functions: 1,
        };
        let mut context = Context {
            // 2026-12-14 19:54:07 UTC
            now: ZonedDateTime::new(
                Timestamp::from_second(1_797_278_047).unwrap(),
                TimeZone::UTC,
            ),
            number: 7,
            failed,
            elapsed: Some(elapsed),
            depth: 2,
            config: &config,
            summary: &mut summary,
        };
        Template::parse(text)
            .unwrap()
            .render(&mut context, Theme::default_theme(), colour)
    }

    fn render(text: &str) -> String {
        render_with(text, false, false).0
    }

    #[test]
    fn placeholders() {
        assert_eq!(render("> "), "> ");
        assert_eq!(render("{time} "), "19:54:07 ");
        assert_eq!(render("{time:%H:%M}|{date}"), "19:54|2026-12-14");
        assert_eq!(render("[{n}] "), "[7] ");
        assert_eq!(
            render("{ans}|{ans:12}|{ans:0}"),
            "0.667|0.6666666667|0.6666666667"
        );
        assert_eq!(
            render("{precision} {display} {base} {units} {compare}"),
            "10 decimal dec written tolerant"
        );
        assert_eq!(render("{vars} {funcs} {depth}"), "2 1 2");
        assert_eq!(render("{{x}}"), "{x}");
        assert_eq!(render("{status}> "), "> ");
        assert_eq!(render_with("{status}> ", true, false).0, "✗ > ");
        assert_eq!(render_with("{status:ERR }> ", true, false).0, "ERR > ");
        assert_eq!(
            render("{elapsed}|{elapsed:1ms}|{elapsed:2ms}|"),
            "1.5 ms|1.5 ms||"
        );
        // An empty value drops the space after it, as `{status}` does.
        assert_eq!(render("{elapsed:1s} > "), "> ");
    }

    #[test]
    fn styles() {
        // Without colour, styles are left out.
        assert_eq!(
            render_with("{bold green}a{reset}b", false, false),
            ("ab".into(), "ab".into())
        );
        // With colour, the plain text is still plain; each style ends before the next.
        let (plain, styled) = render_with("{bold green}a{#ff8800}b{reset}c{@hint}d", false, true);
        assert_eq!(plain, "abcd");
        assert_eq!(
            styled,
            "\x1b[1;32ma\x1b[0m\x1b[38;2;255;136;0mb\x1b[0mc\x1b[1;36md\x1b[0m"
        );
    }

    #[test]
    fn problems() {
        let error = |text: &str| Template::parse(text).unwrap_err();
        assert_eq!(error("{tiem}> "), "unknown placeholder or style `{tiem}`");
        assert_eq!(error("{@nope}"), "`{@nope}`: unknown theme part `nope`");
        assert_eq!(error("{n:3}"), "`{n}` takes no argument");
        assert!(error("{ans:x}").contains("whole number"));
        assert_eq!(
            error("{time:%!}"),
            "`{time:%!}`: strftime formatting failed: found unrecognized specifier directive `!`"
        );
        assert!(error("{time").contains("not closed"));
        assert!(error("a}b").contains("without a `{`"));
        assert!(error("a\nb").contains("line break"));
        // A bad template gives a warning, and the default is used.
        let mut warnings = Vec::new();
        let (main, continuation) = templates(Some("{tiem}"), None, &mut |w| warnings.push(w));
        assert_eq!(main, Template::parse(DEFAULT).unwrap());
        assert_eq!(continuation, Template::parse(DEFAULT_CONTINUATION).unwrap());
        assert_eq!(warnings.len(), 1);
        assert!(
            warnings[0].contains("`prompt`: unknown placeholder"),
            "{warnings:?}"
        );
    }

    /// The defaults parse, and show the time, the number, the time of a slow statement, the last
    /// result and the depth.
    #[test]
    fn default_prompts() {
        assert_eq!(
            render(DEFAULT),
            "19:54:07 [7] 0.667 ❯ ",
            "with no failure and a result"
        );
        assert_eq!(
            render_with(DEFAULT, true, false).0,
            "19:54:07 [7] ✗ 0.667 ❯ "
        );
        // The time of a slow statement, from 100 ms.
        let slow = |ms| render_after(DEFAULT, true, false, Duration::from_millis(ms)).0;
        assert_eq!(slow(99), "19:54:07 [7] ✗ 0.667 ❯ ");
        assert_eq!(slow(1234), "19:54:07 [7] 1.23 s ✗ 0.667 ❯ ");
        assert_eq!(render(DEFAULT_CONTINUATION), "2... ❯ ");
    }

    /// One space after an empty value is dropped, past styles (spec §5.10.1).
    #[test]
    fn space_after_an_empty_value() {
        let config = Config::default();
        let show = |ans: Option<&str>| {
            let mut summary = |_: usize| Summary {
                ans: ans.map(str::to_owned),
                variables: 0,
                functions: 0,
            };
            let mut context = Context {
                now: ZonedDateTime::new(Timestamp::from_second(0).unwrap(), TimeZone::UTC),
                number: 1,
                failed: false,
                elapsed: None,
                depth: 0,
                config: &config,
                summary: &mut summary,
            };
            Template::parse("[{n}] {status}{@result}{ans}{reset} ❯  x")
                .unwrap()
                .render(&mut context, Theme::default_theme(), false)
                .0
        };
        assert_eq!(show(None), "[1] ❯  x");
        assert_eq!(show(Some("2")), "[1] 2 ❯  x");
    }

    #[test]
    fn values_cannot_break_the_prompt() {
        assert_eq!(clean("a\nb\x1b[1mc"), "a b [1mc");
    }
}
