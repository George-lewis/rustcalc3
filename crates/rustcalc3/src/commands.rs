//! The commands of the program (spec §3.9): `:help`, `:examples`, `:quit`, `:load`, `:copy`,
//! `:clear`, `:version` and `:about`. The session carries out
//! its own commands and passes these on as [`Outcome::Command`]. `:time` is taken off a
//! statement before the session sees it (`crate::timing`).

use rustcalc3_core::{Diagnostic, Kind, Outcome, Span, unknown_command};

/// The names of the program's commands, for the hint of an unknown command.
const NAMES: &[&str] = &[
    "help", "examples", "quit", "q", "load", "copy", "clear", "version", "about", "time",
];

/// A command of the program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Program {
    Help,
    /// `:examples`, or `:examples TOPIC`, with the span of the topic.
    Examples {
        topic: Option<String>,
        span: Span,
    },
    Quit,
    /// `:load PATH`, with the span of the path.
    Load {
        path: String,
        span: Span,
    },
    /// `:copy`, with the span of its name: the output of the last statement to the clipboard.
    Copy {
        span: Span,
    },
    /// `:clear`: clears the screen.
    Clear,
    /// `:version`: the version and the build details.
    Version,
    /// `:about`: what rustcalc3 is, and where it lives.
    About,
}

/// The program's command in `outcome`, or `None` if it is not a command. An unknown name or a
/// wrong argument is an error.
pub(crate) fn parse(outcome: &Outcome) -> Option<Result<Program, Diagnostic>> {
    let Outcome::Command {
        name,
        name_span,
        argument,
        argument_span,
    } = outcome
    else {
        return None;
    };
    let no_argument = |program: Program| {
        if argument.is_empty() {
            Ok(program)
        } else {
            Err(Diagnostic::new(
                Kind::InvalidArgument,
                format!("unexpected argument `{argument}`"),
                *argument_span,
            ))
        }
    };
    Some(match name.to_ascii_lowercase().as_str() {
        "help" => no_argument(Program::Help),
        "quit" | "q" => no_argument(Program::Quit),
        "copy" => no_argument(Program::Copy { span: *name_span }),
        "clear" => no_argument(Program::Clear),
        "version" => no_argument(Program::Version),
        "about" => no_argument(Program::About),
        "examples" => Ok(Program::Examples {
            topic: (!argument.is_empty()).then(|| argument.clone()),
            span: *argument_span,
        }),
        "load" if argument.is_empty() => Err(Diagnostic::new(
            Kind::InvalidArgument,
            "`:load` needs a file",
            *argument_span,
        )),
        "load" => Ok(Program::Load {
            path: argument.clone(),
            span: *argument_span,
        }),
        _ => Err(unknown_command(name, *name_span, NAMES)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcalc3_core::{Config, Session};

    fn command(statement: &str) -> Result<Program, Diagnostic> {
        let outcome = Session::new(Config::default()).execute(statement).unwrap();
        parse(&outcome).unwrap()
    }

    #[test]
    fn program_commands() {
        let error = |statement: &str| command(statement).unwrap_err();
        assert_eq!(command(":HELP"), Ok(Program::Help));
        assert_eq!(command("  :q // bye"), Ok(Program::Quit));
        assert_eq!(
            command(":examples"),
            Ok(Program::Examples {
                topic: None,
                span: Span::new(9, 9)
            })
        );
        assert_eq!(
            command(":Examples units"),
            Ok(Program::Examples {
                topic: Some("units".into()),
                span: Span::new(10, 15)
            })
        );
        assert_eq!(error(":exmaples").hints, ["did you mean `:examples`?"]);
        assert_eq!(
            command(":load  my lib.calc "),
            Ok(Program::Load {
                path: "my lib.calc".into(),
                span: Span::new(7, 18)
            })
        );
        assert_eq!(error(":load").message, "`:load` needs a file");
        assert_eq!(error(":quit now").message, "unexpected argument `now`");
        let d = error(":lod x");
        assert_eq!(d.kind, Kind::UnknownCommand);
        assert_eq!(d.message, "unknown command `:lod`");
        assert_eq!(d.hints, ["did you mean `:load`?"]);
        assert_eq!(error(":sett").hints, ["did you mean `:set`?"]);
    }
}
