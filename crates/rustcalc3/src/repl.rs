//! The interactive loop (spec §5.3) and its history (§5.3.1).

use crate::clipboard::Tee;
use crate::commands::Program;
use crate::prompt::{Context, Template};
use crate::run::Done;
use crate::style::Painter;
use crate::theme::Theme;
use rustcalc3_core::text::format_note;
use rustcalc3_core::{Diagnostic, Kind, Outcome, Session};
use rustyline::completion::Completer;
use rustyline::error::ReadlineError;
use rustyline::highlight::{CmdKind, Highlighter};
use rustyline::hint::Hinter;
use rustyline::history::DefaultHistory;
use rustyline::validate::Validator;
use rustyline::{Config, Helper};
use std::borrow::Cow;
use std::cell::RefCell;
use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};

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
    /// Reads a line after `prompt`, which is shown as `styled`.
    fn read(&mut self, prompt: &str, styled: &str) -> Read;
    /// Adds an accepted statement to the history.
    fn remember(&mut self, entry: &str, err: &mut dyn Write);
    /// Clears the screen (`:clear`).
    fn clear_screen(&mut self);
}

/// The prompt templates: the main one, and the one while a block is open (spec §5.3, §5.10).
pub(crate) struct Prompts {
    pub main: Template,
    pub continuation: Template,
}

/// Runs the REPL until Ctrl-D on an empty line or `:quit`.
pub(crate) fn run(
    session: &mut Session,
    front: &mut crate::front::ReplSettings,
    reader: &mut dyn LineReader,
    painter: Painter,
    out: &mut dyn Write,
    err: &mut dyn Write,
) {
    let mut statement = String::new();
    // For `{status}`. `{n}` comes from the session, which numbers statements (spec §3.5).
    let mut failed = false;
    // The plain text that the last statement printed, for `:copy`.
    let mut last_output: Option<String> = None;
    // How long the last statement took, for `{elapsed}` (spec §5.10.1).
    let mut elapsed: Option<Duration> = None;
    loop {
        // The prompts can change with `:set prompt` (spec §3.9).
        let prompts = front.prompts();
        let (prompt, styled) =
            render_prompt(session, &prompts, &statement, failed, elapsed, painter);
        match reader.read(&prompt, &styled) {
            Read::Line(line) => {
                if !statement.is_empty() {
                    statement.push('\n');
                }
                statement.push_str(&line);
                if Session::is_incomplete(&statement) {
                    continue;
                }
                let statement = std::mem::take(&mut statement);
                // `:time STATEMENT` runs the statement and shows how long it took (spec §5.12).
                let (text, time_span) = match crate::timing::split(&statement) {
                    Some((inner, span)) => (inner.trim_start(), Some(span)),
                    None => (statement.as_str(), None),
                };
                // What this statement prints, for a later `:copy`.
                let kept = RefCell::new(Vec::new());
                let mut tout = Tee {
                    inner: &mut *out,
                    kept: &kept,
                };
                let mut terr = Tee {
                    inner: &mut *err,
                    kept: &kept,
                };
                let start = Instant::now();
                // A `:load` before may have left the source at a line of its file.
                session.set_source(rustcalc3_core::Source::Session);
                let result = session.execute(text);
                let result = front.resolve(result, &rustcalc3_core::Source::Session);
                let mut took = start.elapsed();
                let empty = matches!(result, Ok(Outcome::Empty));
                if !empty || time_span.is_some() {
                    reader.remember(&statement, &mut terr);
                    failed = result.is_err();
                }
                if let (Ok(Outcome::Empty), Some(span)) = (&result, time_span) {
                    failed = true;
                    let d = crate::timing::needs_statement(span);
                    let _ = writeln!(terr, "{}", painter.diagnostic(&d, &statement, ""));
                    continue;
                }
                let timed = time_span.is_some()
                    || (session.config().timing && crate::timing::counts(text, &result));
                let command = result.as_ref().ok().and_then(crate::commands::parse);
                // `:clear` clears the screen through the line editor (spec §5.3).
                if let Some(Ok(Program::Clear)) = command {
                    reader.clear_screen();
                    continue;
                }
                // `:copy` puts the output of the last statement on the clipboard (spec §5.3).
                if let Some(Ok(Program::Copy { span })) = command {
                    failed = !copy(
                        last_output.as_deref(),
                        text,
                        span,
                        painter,
                        &mut tout,
                        &mut terr,
                    );
                    continue;
                }
                let is_command = command.is_some();
                let Some(failure) = finish(
                    session, front, result, command, text, painter, &mut tout, &mut terr,
                ) else {
                    return;
                };
                failed = failure;
                // A command of the program, such as `:load`, ran after the session was done.
                if is_command {
                    took = start.elapsed();
                }
                if let Some(text) = crate::clipboard::kept_text(&kept) {
                    last_output = Some(text);
                }
                // After the output, and not kept for `:copy`.
                if timed {
                    let _ = writeln!(err, "{}", painter.time(took, ""));
                }
                // Empty statements keep the time of the last one, as they keep its number.
                if !empty {
                    elapsed = Some(took);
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

/// Prints what a statement gave, or carries out the command of the program it is (spec §5.6).
/// `text` is the statement without `:time`. Returns whether it failed, or `None` for `:quit`.
#[allow(clippy::too_many_arguments, reason = "the state of one REPL step")]
fn finish(
    session: &mut Session,
    front: &mut crate::front::ReplSettings,
    result: Result<Outcome, Diagnostic>,
    command: Option<Result<Program, Diagnostic>>,
    text: &str,
    painter: Painter,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Option<bool> {
    let failed = match (result, command) {
        (_, Some(command)) => {
            let mode = crate::run::Mode::Script { echo: true };
            let done = command.and_then(|c| {
                crate::run::Runner::new(session, front, mode, painter, out, err)
                    .program(c, text, None)
            });
            match done {
                Ok(Done::Quit) => return None,
                Ok(Done::Ran(ran)) => !ran.ok(),
                Err(d) => {
                    let _ = writeln!(err, "{}", painter.diagnostic(&d, text, ""));
                    true
                }
            }
        }
        (Ok(Outcome::Empty), None) => false,
        (Ok(outcome), None) => {
            // A command is shown before its output, as everywhere (spec §5.6).
            let shown = match painter.command_output(&outcome) {
                Some(output) => painter.command(text, &output),
                None => painter.outcome(&outcome),
            };
            let _ = writeln!(out, "{shown}");
            let _ = out.flush();
            if let Some(note) = format_note(&outcome) {
                let _ = writeln!(err, "{note}");
            }
            false
        }
        (Err(d), None) => {
            let _ = writeln!(err, "{}", painter.diagnostic(&d, text, ""));
            true
        }
    };
    Some(failed)
}

/// The prompt as plain text and as shown: the continuation prompt while a block is open in
/// `statement` (spec §5.3).
fn render_prompt(
    session: &mut Session,
    prompts: &Prompts,
    statement: &str,
    failed: bool,
    elapsed: Option<Duration>,
    painter: Painter,
) -> (String, String) {
    let template = if statement.is_empty() {
        &prompts.main
    } else {
        &prompts.continuation
    };
    let config = session.config().clone();
    let number = session.next_statement();
    let mut summary = |width| session.summary(width);
    let mut context = Context {
        now: jiff::ZonedDateTime::now(),
        number,
        failed,
        elapsed,
        depth: Session::open_blocks(statement),
        config: &config,
        summary: &mut summary,
    };
    template.render(&mut context, painter.theme, painter.out)
}

/// `:copy`: puts `last`, the plain text that the last statement printed, on the terminal's
/// clipboard, and says how many lines it was (spec §5.3). Returns false if there was nothing to
/// copy.
fn copy(
    last: Option<&str>,
    statement: &str,
    span: rustcalc3_core::Span,
    painter: Painter,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> bool {
    let Some(text) = last else {
        let d = Diagnostic::new(Kind::InvalidArgument, "nothing to copy yet", span);
        let _ = writeln!(err, "{}", painter.diagnostic(&d, statement, ""));
        return false;
    };
    let lines = text.lines().count();
    let message = format!("Copied {lines} line{}", if lines == 1 { "" } else { "s" });
    let _ = write!(out, "{}", crate::clipboard::osc52(text));
    let _ = writeln!(out, "{}", painter.command(statement, &message));
    true
}

/// The line editor, with history kept in a file when one can be found (spec §5.3.1).
pub(crate) struct Editor {
    editor: rustyline::Editor<LineStyle, DefaultHistory>,
    history: Option<PathBuf>,
}

/// Colours for the line editor: the prompt with its styles, and the line as it is typed, with
/// the bracket that matches the one at the cursor (spec §5.3). The editor is given the plain
/// prompt and line, so that it measures them without the escape codes (decision 0009).
struct LineStyle {
    prompt: String,
    theme: &'static Theme,
    colour: bool,
    /// The editor is drawing the line once more after Enter (or after a forced redraw), when
    /// the cursor no longer marks a bracket pair.
    final_draw: std::cell::Cell<bool>,
}

impl Highlighter for LineStyle {
    fn highlight<'l>(&self, line: &'l str, pos: usize) -> Cow<'l, str> {
        if self.colour {
            // No bracket pair is marked in a line that has been entered (spec §5.3).
            if self.final_draw.get() {
                return Cow::Owned(crate::style::input(self.theme, line, None));
            }
            Cow::Owned(paint_line(self.theme, line, pos))
        } else {
            Cow::Borrowed(line)
        }
    }

    fn highlight_prompt<'b, 's: 'b, 'p: 'b>(
        &'s self,
        prompt: &'p str,
        _default: bool,
    ) -> Cow<'b, str> {
        if self.prompt.is_empty() {
            Cow::Borrowed(prompt)
        } else {
            Cow::Borrowed(&self.prompt)
        }
    }

    /// Every key and cursor move can change the colours, so the line is always redrawn.
    fn highlight_char(&self, _line: &str, _pos: usize, kind: CmdKind) -> bool {
        self.final_draw.set(kind == CmdKind::ForcedRefresh);
        self.colour
    }
}

impl Completer for LineStyle {
    type Candidate = String;
}

impl Hinter for LineStyle {
    type Hint = String;
}

impl Validator for LineStyle {}

impl Helper for LineStyle {}

/// `line` with the colours of the theme, and the bracket pair at the cursor `pos` (a byte
/// position) in the `bracket_match` style. The text is not changed, only coloured.
fn paint_line(theme: &Theme, line: &str, pos: usize) -> String {
    crate::style::input(theme, line, rustcalc3_core::matching_bracket(line, pos))
}

impl Editor {
    /// `theme` and `colour` colour the prompt and the typed line.
    pub(crate) fn new(
        history: Option<PathBuf>,
        theme: &'static Theme,
        colour: bool,
        err: &mut dyn Write,
    ) -> Result<Self, String> {
        let config = Config::builder()
            .max_history_size(1000)
            .and_then(|b| b.history_ignore_dups(true))
            .map_err(|e| e.to_string())?
            .auto_add_history(false)
            .build();
        let mut editor = rustyline::Editor::with_config(config).map_err(|e| e.to_string())?;
        editor.set_helper(Some(LineStyle {
            prompt: String::new(),
            theme,
            colour,
            final_draw: std::cell::Cell::new(false),
        }));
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
    fn read(&mut self, prompt: &str, styled: &str) -> Read {
        if let Some(helper) = self.editor.helper_mut() {
            styled.clone_into(&mut helper.prompt);
        }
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

    fn clear_screen(&mut self) {
        // The same as Ctrl-L. It fails only if the terminal cannot be written, and then there
        // is no screen to clear.
        let _ = self.editor.clear_screen();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Part;
    use rustcalc3_core::Config as SessionConfig;
    use std::collections::VecDeque;

    /// Scripted input; records the prompts, the history and how often the screen was cleared.
    #[derive(Default)]
    struct Script {
        input: VecDeque<Read>,
        prompts: Vec<String>,
        history: Vec<String>,
        clears: usize,
    }

    impl LineReader for Script {
        fn read(&mut self, prompt: &str, _styled: &str) -> Read {
            self.prompts.push(prompt.to_owned());
            self.input.pop_front().unwrap_or(Read::Eof)
        }

        fn remember(&mut self, entry: &str, _: &mut dyn Write) {
            self.history.push(entry.to_owned());
        }

        fn clear_screen(&mut self) {
            self.clears += 1;
        }
    }

    fn line(s: &str) -> Read {
        Read::Line(s.to_owned())
    }

    /// Prompt templates for a test: the main one and the continuation one.
    struct Prompts {
        main: &'static str,
        continuation: &'static str,
    }

    fn default_prompts() -> Prompts {
        Prompts {
            main: "> ",
            continuation: "... ",
        }
    }

    fn repl(input: Vec<Read>) -> (String, String, Script) {
        repl_with(input, &default_prompts())
    }

    fn repl_with(input: Vec<Read>, prompts: &Prompts) -> (String, String, Script) {
        let mut front =
            crate::front::ReplSettings::with_prompts(prompts.main, prompts.continuation);
        let mut session = Session::new(SessionConfig::default());
        let mut script = Script {
            input: input.into(),
            ..Script::default()
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        run(
            &mut session,
            &mut front,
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

    /// `:clear` clears the screen and prints nothing; the session is kept (spec §5.3).
    #[test]
    fn clear_the_screen() {
        let (out, err, script) = repl(vec![line("$a = 2"), line(":clear"), line("$a")]);
        assert_eq!(script.clears, 1);
        assert_eq!(err, "");
        assert_eq!(out, "[ $a = 2 ] => 2\n[ $a ] => 2\n");
    }

    /// `:copy` puts what the last statement printed on the clipboard, with OSC 52, as plain
    /// text (spec §5.3).
    #[test]
    fn copy_the_last_output() {
        use crate::clipboard::osc52;
        let (out, err, _) = repl(vec![
            line(":copy"),
            line("$a = 1"),
            line("$b = 2/3"),
            line(""),
            line(":copy"),
            line(":copy"),
            line("$"),
            line(":copy"),
            line("1/0"),
            line(":copy"),
        ]);
        assert!(err.starts_with("error: nothing to copy yet"), "{err}");
        let value = "[ $b = 2 ÷ 3 ] => ≈ 0.6666666667";
        let once = format!("{}[ :copy ] => Copied 1 line\n", osc52(value));
        // The empty line and `:copy` itself leave the output to copy as it was.
        assert_eq!(out.matches(&once).count(), 2, "{out}");
        let vars = "[ $a => 1 ]\n[ $ans => ≈ 0.6666666667 ]\n[ $b => ≈ 0.6666666667 ]";
        assert!(
            out.contains(&format!("{}[ :copy ] => Copied 3 lines\n", osc52(vars))),
            "{out}"
        );
        // An error is output too.
        let error = "error: division by zero\n  1/0\n  ^^^";
        assert!(out.contains(&osc52(error)), "{out}");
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
            "[ 2 + 3 ] => 5\n[ √(2) + √(3) == √(5 + 2√(6)) ] => ≈ 1\n"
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
        assert_eq!(out, "[ { $a = 2; $a² } ] => 4\n[ 1 ] => 1\n");
        assert_eq!(script.prompts, ["> ", "... ", "... ", "> ", "> "]);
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
        assert_eq!(
            script.prompts,
            ["> ", "> ", "... ", "> ", "... ", "> ", "> "]
        );
    }

    /// Templates see the session: statement numbers, the last status, `$ans`, settings and
    /// open blocks (spec §5.10).
    #[test]
    fn prompt_templates() {
        let prompts = Prompts {
            main: "[{n}] {status}{ans} {precision}> ",
            continuation: "{depth}... ",
        };
        let (_, _, script) = repl_with(
            vec![
                line("2/3"),
                line(""),
                line("1/0"),
                line(":set precision 4"),
                line("{ $a = 1"),
                line("$a }"),
            ],
            &prompts,
        );
        assert_eq!(
            script.prompts,
            [
                "[1] 10> ",
                "[2] 0.666667 10> ",
                "[2] 0.666667 10> ",
                "[3] ✗ 0.666667 10> ",
                "[4] 0.6667 4> ",
                "1... ",
                "[5] 1 4> ",
            ]
        );
    }

    /// `:time` and `timing` in the REPL (spec §5.12): the time follows the output on stderr,
    /// and `:copy` leaves it out. `{elapsed}` shows the time of the last statement, kept over
    /// empty lines (spec §5.10.1).
    #[test]
    fn timing() {
        use crate::clipboard::osc52;
        use crate::timing::mask;
        let prompts = Prompts {
            main: "{elapsed}> ",
            continuation: "... ",
        };
        let (out, err, script) = repl_with(
            vec![
                line(":time 2 + 2"),
                line(""),
                line(":copy"),
                line(":time"),
                line(":set timing on"),
                line("1/0"),
                line("#f $x = $x"),
            ],
            &prompts,
        );
        assert_eq!(
            out,
            format!(
                "[ 2 + 2 ] => 4\n{}[ :copy ] => Copied 1 line\n[ :set timing on ] => session.timing = \"on\"\n[ #f($x) = $x ]\n",
                osc52("[ 2 + 2 ] => 4")
            )
        );
        assert_eq!(
            mask(&err),
            "  time: T\nerror: `:time` needs a statement\n  :time\n  ^^^^^\n  \
             hint: write the statement after it, such as `:time 2000!`\n\
             error: division by zero\n  1/0\n  ^^^\n  time: T\n"
        );
        // `:time` goes into the history as typed.
        assert_eq!(script.history[0], ":time 2 + 2");
        assert_eq!(script.prompts[0], "> ");
        for prompt in &script.prompts[1..] {
            assert_ne!(prompt, "> ");
        }
    }

    /// The typed line keeps its text; pieces get their theme parts, and the bracket pair at the
    /// cursor gets `bracket_match` (spec §5.3).
    #[test]
    fn typed_line_colours() {
        let theme = Theme::default_theme();
        let strip = |s: &str| {
            let mut out = String::new();
            let mut chars = s.chars();
            while let Some(c) = chars.next() {
                if c == '\x1b' {
                    chars.by_ref().find(|&c| c == 'm');
                } else {
                    out.push(c);
                }
            }
            out
        };
        let line = "sqrt($r) + (2π";
        let painted = paint_line(theme, line, line.len());
        assert_eq!(strip(&painted), line);
        assert!(painted.starts_with(&theme.paint(Part::Function, "sqrt")));
        assert!(painted.contains(&theme.paint(Part::Constant, "π")));
        // The cursor is after `)`: it and its `(` are marked; the open `(` is not.
        let painted = paint_line(theme, line, 8);
        assert!(painted.contains(&format!(
            "{}{}",
            theme.paint(Part::Function, "sqrt"),
            theme.paint(Part::BracketMatch, "(")
        )));
        assert!(painted.contains(&theme.paint(Part::BracketMatch, ")")));
        assert!(painted.contains(&format!(
            "{}{}",
            theme.paint(Part::Paren, "("),
            theme.paint(Part::Number, "2")
        )));
    }

    /// `:load` in the REPL: statements as in script mode with echo, a summary, and the status
    /// for the prompt (spec §5.11).
    #[test]
    fn load_in_the_repl() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("lib.calc");
        std::fs::write(&file, "$a = 2\n$a / 0\n").unwrap();
        let prompts = Prompts {
            main: "{status}> ",
            continuation: "... ",
        };
        let (out, err, script) = repl_with(
            vec![line(&format!(":load {}", file.display())), line("$a")],
            &prompts,
        );
        assert_eq!(out, "[ $a = 2 ] => 2\n[ $a ] => 2\n");
        let name = file.display();
        assert!(
            err.starts_with(&format!("{name}:2: error: division by zero\n")),
            "{err}"
        );
        assert!(
            err.ends_with(&format!("loaded {name}: 2 statements, 1 failed\n")),
            "{err}"
        );
        assert_eq!(script.prompts, ["> ", "✗ > ", "> "]);
    }

    /// A command is shown before its output (spec §5.6).
    #[test]
    fn commands_are_shown_before_their_output() {
        let (out, _, _) = repl(vec![
            line(":set precision 22 // more"),
            line(":set"),
            line(":quit"),
        ]);
        assert!(
            out.starts_with(
                "[ :set precision 22 ] => display.precision = 22\n[ :set ]\n  display.precision        = 22          (default 10, from session)\n  display.format           = \"decimal\"\n"
            ),
            "{out}"
        );
    }

    #[test]
    fn quit_exits() {
        let (out, _, _) = repl(vec![line(":quit"), line("1")]);
        assert_eq!(out, "");
    }
}
