//! The program's own settings (spec §3.9): `repl.theme`, `repl.prompt` and
//! `repl.continuation_prompt`. They are registered with the session, which finds them by name
//! and passes `:config` commands about them on; they are checked and kept here.

use crate::prompt::{self, Template};
use rustcalc3_core::{
    Diagnostic, FrontEndAction, FrontEndRequest, Kind, Outcome, SettingEntry, SettingInfo, Source,
};

/// The program's settings, in the order that `:config` lists them, after the session's.
pub(crate) const SETTINGS: &[SettingInfo] = &[
    SettingInfo {
        name: "repl.theme",
        values: "a theme name; set it in the config file, or with --theme",
        about: "the colour theme; it cannot change while rustcalc3 runs",
    },
    SettingInfo {
        name: "repl.prompt",
        values: "a prompt template, such as \"{n} ❯ \"",
        about: "the prompt of the interactive mode",
    },
    SettingInfo {
        name: "repl.continuation_prompt",
        values: "a prompt template, such as \"{depth}... \"",
        about: "the prompt while a block is open",
    },
];

/// A prompt template: its text, as parsed, and where it came from.
struct Prompt {
    text: String,
    template: Template,
    source: Source,
}

impl Prompt {
    fn default(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            template: Template::parse(text).unwrap_or_else(|_| fallback()),
            source: Source::Default,
        }
    }
}

fn fallback() -> Template {
    Template::parse("> ").unwrap_or_else(|_| unreachable!("a plain prompt parses"))
}

/// The values of the program's settings.
pub(crate) struct ReplSettings {
    theme: String,
    theme_source: Source,
    prompt: Prompt,
    continuation: Prompt,
}

impl ReplSettings {
    /// The settings at the start: the theme in use (`theme`, from `source`), and the prompts
    /// of the config file. A prompt with a problem gives a warning, and its default is used.
    pub(crate) fn new(
        theme: (String, Source),
        file: &crate::config::ConfigFile,
        warn: &mut dyn FnMut(String),
    ) -> Self {
        let mut load = |key: &str, text: Option<&str>, default: &str| match text {
            None => Prompt::default(default),
            Some(text) => {
                let (template, _) = prompt::templates(Some(text), None, &mut |w| {
                    warn(w.replace("`prompt`", &format!("`{key}`")));
                });
                if Template::parse(text).is_ok() {
                    Prompt {
                        text: text.to_owned(),
                        template,
                        source: Source::ConfigFile,
                    }
                } else {
                    Prompt::default(default)
                }
            }
        };
        let prompt = load("prompt", file.prompt.as_deref(), prompt::DEFAULT);
        let continuation = load(
            "continuation_prompt",
            file.continuation_prompt.as_deref(),
            prompt::DEFAULT_CONTINUATION,
        );
        Self {
            theme: theme.0,
            theme_source: theme.1,
            prompt,
            continuation,
        }
    }

    /// The defaults, for tests: the default theme and prompts.
    #[cfg(test)]
    pub(crate) fn for_tests() -> Self {
        Self::with_prompts(prompt::DEFAULT, prompt::DEFAULT_CONTINUATION)
    }

    /// The default theme and these prompts, for tests.
    #[cfg(test)]
    pub(crate) fn with_prompts(main: &str, continuation: &str) -> Self {
        let file = crate::config::ConfigFile {
            prompt: Some(main.to_owned()),
            continuation_prompt: Some(continuation.to_owned()),
            theme: None,
        };
        Self::new(("default".to_owned(), Source::Default), &file, &mut |_| {})
    }

    /// The settings when the program starts: the theme of `--theme` or the config file, and
    /// the prompts of the config file. Problems with prompts are shown only in the REPL, where
    /// prompts are.
    pub(crate) fn at_start(
        option: Option<&str>,
        file: &crate::config::ConfigFile,
        repl: bool,
    ) -> Self {
        let theme = match (option, &file.theme) {
            (Some(name), _) => (name.to_owned(), Source::Option),
            (None, Some(name)) => (name.clone(), Source::ConfigFile),
            (None, None) => ("default".to_owned(), Source::Default),
        };
        Self::new(theme, file, &mut |w| {
            if repl {
                eprintln!("warning: {w}");
            }
        })
    }

    /// The prompts of the REPL.
    pub(crate) fn prompts(&self) -> crate::repl::Prompts {
        crate::repl::Prompts {
            main: self.prompt.template.clone(),
            continuation: self.continuation.template.clone(),
        }
    }

    fn entry(&self, name: &str) -> SettingEntry {
        let info = *SETTINGS
            .iter()
            .find(|s| s.name == name)
            .unwrap_or(&SETTINGS[0]);
        let quoted = |text: &str| format!("\"{text}\"");
        let (value, default, source) = match name {
            "repl.prompt" => (
                quoted(&self.prompt.text),
                quoted(prompt::DEFAULT),
                self.prompt.source.clone(),
            ),
            "repl.continuation_prompt" => (
                quoted(&self.continuation.text),
                quoted(prompt::DEFAULT_CONTINUATION),
                self.continuation.source.clone(),
            ),
            // Quoted like the prompts, so that the built-in theme reads `"default"`.
            _ => (
                quoted(&self.theme),
                quoted("default"),
                self.theme_source.clone(),
            ),
        };
        SettingEntry {
            info,
            value,
            default,
            source,
        }
    }

    /// Carries out what the session passed on about these settings, and adds them to the whole
    /// list of settings. `source` is where the statement came from. Other results are as
    /// they were.
    pub(crate) fn resolve(
        &mut self,
        result: Result<Outcome, Diagnostic>,
        source: &Source,
    ) -> Result<Outcome, Diagnostic> {
        match result {
            Ok(Outcome::Settings {
                mut entries,
                brief,
                all: true,
            }) => {
                entries.extend(SETTINGS.iter().map(|s| self.entry(s.name)));
                Ok(Outcome::Settings {
                    entries,
                    brief,
                    all: true,
                })
            }
            Ok(Outcome::FrontEnd(request)) => self.carry_out(request, source),
            other => other,
        }
    }

    fn carry_out(
        &mut self,
        request: FrontEndRequest,
        source: &Source,
    ) -> Result<Outcome, Diagnostic> {
        let line = |me: &Self, name: &str| {
            let e = me.entry(name);
            format!("{} = {}", e.info.name, e.value)
        };
        match request.action {
            FrontEndAction::Get => Ok(Outcome::Settings {
                brief: request.names.len() > 1,
                entries: request.names.iter().map(|n| self.entry(n)).collect(),
                all: false,
            }),
            FrontEndAction::Set { value, span } => {
                let name = request.names.first().copied().unwrap_or_default();
                let prompt = match name {
                    "repl.prompt" => &mut self.prompt,
                    "repl.continuation_prompt" => &mut self.continuation,
                    _ => return Err(theme_is_fixed(request.span)),
                };
                let template = Template::parse(&value).map_err(|e| {
                    Diagnostic::new(Kind::InvalidArgument, format!("{name}: {e}"), span)
                })?;
                *prompt = Prompt {
                    text: value,
                    template,
                    source: source.clone(),
                };
                Ok(Outcome::Message(line(self, name)))
            }
            FrontEndAction::Reset { all } => {
                if !all && request.names == ["repl.theme"] {
                    return Err(theme_is_fixed(request.span));
                }
                for name in &request.names {
                    match *name {
                        "repl.prompt" => self.prompt = Prompt::default(prompt::DEFAULT),
                        "repl.continuation_prompt" => {
                            self.continuation = Prompt::default(prompt::DEFAULT_CONTINUATION);
                        }
                        // The theme stays: it cannot change while the program runs.
                        _ => {}
                    }
                }
                Ok(Outcome::Message(if all {
                    "Every setting is back to its default, but repl.theme".to_owned()
                } else {
                    request
                        .names
                        .iter()
                        .filter(|n| **n != "repl.theme")
                        .map(|n| line(self, n))
                        .collect::<Vec<_>>()
                        .join("\n")
                }))
            }
            _ => Ok(Outcome::Empty),
        }
    }
}

/// The error for changing `repl.theme`, named at `span`.
fn theme_is_fixed(span: rustcalc3_core::Span) -> Diagnostic {
    Diagnostic::new(
        Kind::InvalidArgument,
        "repl.theme cannot change while rustcalc3 runs",
        span,
    )
    .with_hint("set `theme` in the config file, or start rustcalc3 with --theme")
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcalc3_core::{Config, Session};

    fn setup() -> (Session, ReplSettings) {
        let mut session = Session::new(Config::default());
        session.register_front_end(SETTINGS).unwrap();
        let file = crate::config::ConfigFile {
            prompt: Some("{n}> ".into()),
            ..Default::default()
        };
        let settings = ReplSettings::new(("nord".into(), Source::ConfigFile), &file, &mut |_| {});
        (session, settings)
    }

    fn run(session: &mut Session, settings: &mut ReplSettings, statement: &str) -> String {
        match settings.resolve(session.execute(statement), &Source::Session) {
            Ok(outcome) => rustcalc3_core::text::format_outcome(&outcome),
            Err(d) => rustcalc3_core::text::format_diagnostic(&d, statement),
        }
    }

    /// The program's settings are found by full and short name, listed with the session's,
    /// and changed or refused here (spec §3.9).
    #[test]
    fn repl_settings() {
        let (mut s, mut r) = setup();
        let list = run(&mut s, &mut r, ":config");
        let tail: Vec<&str> = list.lines().rev().take(3).collect();
        assert_eq!(
            tail,
            [
                "repl.continuation_prompt = \"{@paren}{depth}...{reset} {@keyword}❯{reset} \"",
                "repl.prompt              = \"{n}> \"     (differs, from config file)",
                "repl.theme               = \"nord\"      (default \"default\", from config file)",
            ],
            "{list}"
        );
        assert_eq!(
            run(&mut s, &mut r, ":set prompt \"[{n}] ❯ \" // keep the space"),
            "repl.prompt = \"[{n}] ❯ \""
        );
        assert_eq!(
            run(&mut s, &mut r, ":get repl.prompt"),
            "repl.prompt = \"[{n}] ❯ \" (default \"{@paren}{time} [{@number}{n}{@paren}]{reset} \
             {@hint}{elapsed:100ms}{reset} {@error}{status}{reset}{@result}{ans}{reset} \
             {@keyword}❯{reset} \", from session)\n  the prompt of the interactive mode; a prompt \
             template, such as \"{n} ❯ \""
        );
        assert!(run(&mut s, &mut r, ":set prompt {nope}").starts_with(
            "error: repl.prompt: unknown placeholder or style `{nope}`\n  :set prompt {nope}\n              ^^^^^^"
        ));
        assert!(
            run(&mut s, &mut r, ":set theme nord")
                .starts_with("error: repl.theme cannot change while rustcalc3 runs")
        );
        assert!(
            run(&mut s, &mut r, "1 with prompt x")
                .starts_with("error: `with` cannot change `repl.prompt`")
        );
        assert_eq!(
            run(&mut s, &mut r, ":set thme x").lines().last().unwrap(),
            "  hint: did you mean `repl.theme`?"
        );
        assert_eq!(
            run(&mut s, &mut r, ":config reset prompt"),
            format!("repl.prompt = \"{}\"", prompt::DEFAULT)
        );
        assert_eq!(
            run(&mut s, &mut r, ":config reset"),
            "Every setting is back to its default, but repl.theme"
        );
        assert_eq!(run(&mut s, &mut r, ":get repl").lines().count(), 3);
    }

    /// Names that clash with the session's are refused.
    #[test]
    fn registration_checks_names() {
        static CLASH: &[SettingInfo] = &[SettingInfo {
            name: "repl.precision",
            values: "",
            about: "",
        }];
        static NAMESPACE: &[SettingInfo] = &[SettingInfo {
            name: "display.font",
            values: "",
            about: "",
        }];
        let mut s = Session::new(Config::default());
        assert!(s.register_front_end(CLASH).is_err());
        assert!(s.register_front_end(NAMESPACE).is_err());
    }
}
