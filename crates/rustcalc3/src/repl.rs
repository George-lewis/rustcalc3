//! The interactive loop (spec §5.3) and its history (§5.3.1).

use crate::style::Painter;
use rustcalc3_core::text::format_note;
use rustcalc3_core::{Outcome, Session};
use rustyline::error::ReadlineError;
use rustyline::{Config, DefaultEditor};
use std::io::Write;
use std::path::PathBuf;

/// What reading a line gave.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Read {
    Line(String),
    /// Ctrl-C.
    Interrupted,
    /// Ctrl-D, or the end of the input.
    Eof,
}

/// A source of lines with history: the line editor, or a script in tests.
pub(crate) trait LineReader {
    fn read(&mut self, prompt: &str) -> Read;
    /// Adds an accepted statement to the history.
    fn remember(&mut self, entry: &str, err: &mut dyn Write);
}

/// Runs the REPL until Ctrl-D on an empty line or `:quit`.
pub(crate) fn run(
    session: &mut Session,
    reader: &mut dyn LineReader,
    painter: Painter,
    out: &mut dyn Write,
    err: &mut dyn Write,
) {
    let mut statement = String::new();
    loop {
        // `… ` while a block is open (spec §5.3).
        let prompt = if statement.is_empty() { "> " } else { "… " };
        match reader.read(prompt) {
            Read::Line(line) => {
                if !statement.is_empty() {
                    statement.push('\n');
                }
                statement.push_str(&line);
                if Session::is_incomplete(&statement) {
                    continue;
                }
                let statement = std::mem::take(&mut statement);
                let result = session.execute(&statement);
                if !matches!(result, Ok(Outcome::Empty)) {
                    reader.remember(&statement, err);
                }
                match result {
                    Ok(Outcome::Quit) => return,
                    Ok(Outcome::Empty) => {}
                    Ok(outcome) => {
                        let _ = writeln!(out, "{}", painter.outcome(&outcome));
                        let _ = out.flush();
                        if let Some(note) = format_note(&outcome) {
                            let _ = writeln!(err, "{note}");
                        }
                    }
                    Err(d) => {
                        let _ = writeln!(err, "{}", painter.diagnostic(&d, &statement, ""));
                    }
                }
            }
            // Ctrl-C discards the line, or the whole statement in a block.
            Read::Interrupted => statement.clear(),
            // Ctrl-D in an open block discards it; on an empty line it exits.
            Read::Eof if !statement.is_empty() => statement.clear(),
            Read::Eof => return,
        }
    }
}

/// The line editor, with history kept in a file when one can be found (spec §5.3.1).
pub(crate) struct Editor {
    editor: DefaultEditor,
    history: Option<PathBuf>,
}

impl Editor {
    pub(crate) fn new(history: Option<PathBuf>, err: &mut dyn Write) -> Result<Self, String> {
        let config = Config::builder()
            .max_history_size(1000)
            .and_then(|b| b.history_ignore_dups(true))
            .map_err(|e| e.to_string())?
            .auto_add_history(false)
            .build();
        let mut editor = DefaultEditor::with_config(config).map_err(|e| e.to_string())?;
        let mut history = history;
        if let Some(path) = &history {
            let problem = match path.parent() {
                Some(dir) => std::fs::create_dir_all(dir).err().map(|e| e.to_string()),
                None => None,
            }
            .or_else(|| {
                path.exists()
                    .then(|| editor.load_history(path).err().map(|e| e.to_string()))
                    .flatten()
            });
            if let Some(problem) = problem {
                warn(err, path, &problem);
                history = None;
            }
        }
        Ok(Self { editor, history })
    }
}

fn warn(err: &mut dyn Write, path: &std::path::Path, problem: &str) {
    let _ = writeln!(
        err,
        "warning: history file {} cannot be used ({problem}); history is kept for this session only",
        path.display()
    );
}

impl LineReader for Editor {
    fn read(&mut self, prompt: &str) -> Read {
        match self.editor.readline(prompt) {
            Ok(line) => Read::Line(line),
            Err(ReadlineError::Interrupted) => Read::Interrupted,
            Err(_) => Read::Eof,
        }
    }

    fn remember(&mut self, entry: &str, err: &mut dyn Write) {
        let added = self.editor.add_history_entry(entry).unwrap_or(false);
        // Appended at once, so that history survives a crash.
        if added
            && let Some(path) = &self.history
            && let Err(e) = self.editor.append_history(path)
        {
            warn(err, path, &e.to_string());
            self.history = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcalc3_core::Config as SessionConfig;
    use std::collections::VecDeque;

    /// Scripted input; records the prompts and the history.
    #[derive(Default)]
    struct Script {
        input: VecDeque<Read>,
        prompts: Vec<String>,
        history: Vec<String>,
    }

    impl LineReader for Script {
        fn read(&mut self, prompt: &str) -> Read {
            self.prompts.push(prompt.to_owned());
            self.input.pop_front().unwrap_or(Read::Eof)
        }

        fn remember(&mut self, entry: &str, _: &mut dyn Write) {
            self.history.push(entry.to_owned());
        }
    }

    fn line(s: &str) -> Read {
        Read::Line(s.to_owned())
    }

    fn repl(input: Vec<Read>) -> (String, String, Script) {
        let mut session = Session::new(SessionConfig::default());
        let mut script = Script {
            input: input.into(),
            ..Script::default()
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        run(
            &mut session,
            &mut script,
            Painter::plain(),
            &mut out,
            &mut err,
        );
        (
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
            script,
        )
    }

    #[test]
    fn statements_errors_and_notes() {
        let (out, err, script) = repl(vec![
            line("2 + 3"),
            line(""),
            line("1/0"),
            line("sqrt 2 + sqrt 3 == sqrt(5 + 2 sqrt 6)"),
        ]);
        assert_eq!(
            out,
            "[ 2 + 3 ] => 5\n[ √(2) + √(3) == √(5 + 2 × √(6)) ] => ≈ 1\n"
        );
        assert_eq!(
            err,
            "error: division by zero\n  1/0\n  ^^^\n  note: decided by comparing 100 digits\n"
        );
        // Empty statements are not added to history; failed ones are.
        assert_eq!(
            script.history,
            ["2 + 3", "1/0", "sqrt 2 + sqrt 3 == sqrt(5 + 2 sqrt 6)"]
        );
    }

    #[test]
    fn blocks_use_the_continuation_prompt() {
        let (out, _, script) = repl(vec![line("{ $a = 2"), line("$a^2"), line("}"), line("1")]);
        assert_eq!(out, "[ { $a = 2; $a^2 } ] => 4\n[ 1 ] => 1\n");
        assert_eq!(script.prompts, ["> ", "… ", "… ", "> ", "> "]);
        // A block is one history entry, with its lines.
        assert_eq!(script.history, ["{ $a = 2\n$a^2\n}", "1"]);
    }

    #[test]
    fn ctrl_c_and_ctrl_d() {
        // Ctrl-C discards the line; in a block, the whole statement. Ctrl-D in a block discards
        // it without exiting; on an empty line it exits.
        let (out, _, script) = repl(vec![
            Read::Interrupted,
            line("{ 1"),
            Read::Interrupted,
            line("{ 2"),
            Read::Eof,
            line("3"),
            Read::Eof,
            line("4"),
        ]);
        assert_eq!(out, "[ 3 ] => 3\n");
        assert_eq!(script.prompts, ["> ", "> ", "… ", "> ", "… ", "> ", "> "]);
    }

    #[test]
    fn quit_exits() {
        let (out, _, _) = repl(vec![line(":quit"), line("1")]);
        assert_eq!(out, "");
    }
}
