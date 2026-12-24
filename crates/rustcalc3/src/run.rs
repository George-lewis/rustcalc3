//! Script mode, the RC file and `:load` (spec §5.4, §5.5, §5.11): statements read from a text.

use crate::commands::{self, Program};
use crate::style::Painter;
use rustcalc3_core::{Diagnostic, Kind, Outcome, Session, Source, Span};
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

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

/// Where a text came from.
pub(crate) struct Origin {
    /// The name in diagnostics: the path as given, `stdin` or `rc`.
    pub name: String,
    /// The file, if the text is one. Relative `:load` paths start from its folder, and loading
    /// it again while it runs is a loop.
    pub path: Option<PathBuf>,
}

/// What running a text gave.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Ran {
    /// Statements run, not counting empty ones. A `:load` counts as one.
    pub statements: usize,
    /// Statements that failed. A `:load` fails if any statement of its file fails.
    pub failed: usize,
    /// Ctrl-C stopped the text.
    pub interrupted: bool,
}

impl Ran {
    pub(crate) fn ok(self) -> bool {
        self.failed == 0
    }
}

/// What a command of the program did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Done {
    /// `:quit`: stop reading.
    Quit,
    /// `:help` (nothing ran) or `:load` (the file ran).
    Ran(Ran),
}

/// How deeply `:load` can nest (spec §5.11).
const MAX_LOAD_DEPTH: usize = 16;

/// Runs texts in a session: script files, the RC file, and the files of `:load`.
pub(crate) struct Runner<'a> {
    session: &'a mut Session,
    /// The program's own settings, which `:config` may name (spec §3.9).
    front: &'a mut crate::front::ReplSettings,
    mode: Mode,
    painter: Painter,
    out: &'a mut dyn Write,
    err: &'a mut dyn Write,
    /// The files that are running, outermost first, as canonical paths.
    loading: Vec<PathBuf>,
}

impl<'a> Runner<'a> {
    pub(crate) fn new(
        session: &'a mut Session,
        front: &'a mut crate::front::ReplSettings,
        mode: Mode,
        painter: Painter,
        out: &'a mut dyn Write,
        err: &'a mut dyn Write,
    ) -> Self {
        Self {
            session,
            front,
            mode,
            painter,
            out,
            err,
            loading: Vec::new(),
        }
    }

    /// Runs every statement of `source` in order. Errors are reported with `NAME:LINE: ` in
    /// front, and running continues. `:quit` stops reading this text, and Ctrl-C stops it and
    /// every text that loaded it.
    pub(crate) fn run(&mut self, source: &str, origin: &Origin) -> Ran {
        let canonical = origin
            .path
            .as_ref()
            .and_then(|p| std::fs::canonicalize(p).ok());
        if let Some(path) = &canonical {
            self.loading.push(path.clone());
        }
        let dir = origin.path.as_ref().and_then(|p| p.parent());
        let mut ran = Ran::default();
        for original in statements(source) {
            // `:time STATEMENT` runs the statement and shows how long it took (spec §5.12).
            // `time_command` keeps the command as written, for the error of a bare `:time`.
            let (statement, time_command) = match crate::timing::split(&original.text) {
                Some((inner, span)) => (
                    Statement {
                        text: inner.trim_start().to_owned(),
                        line: original.line,
                    },
                    Some((span, original.text.clone())),
                ),
                None => (original, None),
            };
            let start = Instant::now();
            let source = Source::File {
                name: origin.name.clone(),
                line: statement.line,
            };
            self.session.set_source(source.clone());
            let result = self.session.execute(&statement.text);
            let result = self.front.resolve(result, &source);
            if let (Ok(Outcome::Empty), Some((span, text))) = (&result, &time_command) {
                ran.statements += 1;
                ran.failed += 1;
                let command = Statement {
                    text: text.clone(),
                    line: statement.line,
                };
                self.report(
                    &crate::timing::needs_statement(*span),
                    &command,
                    &origin.name,
                );
                continue;
            }
            if !matches!(result, Ok(Outcome::Empty)) {
                ran.statements += 1;
            }
            let timed = time_command.is_some()
                || (self.session.config().timing
                    && crate::timing::counts(&statement.text, &result));
            let result = match result {
                Ok(outcome) => {
                    if let Some(command) = commands::parse(&outcome) {
                        command.and_then(|c| self.program(c, &statement.text, dir))
                    } else {
                        self.print(&outcome, &statement, &origin.name);
                        Ok(Done::Ran(Ran::default()))
                    }
                }
                Err(d) => Err(d),
            };
            let elapsed = start.elapsed();
            // The error comes before the time.
            if let Err(d) = &result {
                self.report(d, &statement, &origin.name);
            }
            if timed && matches!(self.mode, Mode::Script { .. }) {
                let prefix = format!("{}:{}: ", origin.name, statement.line);
                let _ = writeln!(self.err, "{}", self.painter.time(elapsed, &prefix));
            }
            match result {
                Ok(Done::Quit) => break,
                Ok(Done::Ran(inner)) => {
                    ran.failed += usize::from(!inner.ok());
                    if inner.interrupted {
                        ran.interrupted = true;
                        break;
                    }
                }
                Err(d) => {
                    ran.failed += 1;
                    if d.kind == Kind::Interrupted {
                        ran.interrupted = true;
                        break;
                    }
                }
            }
        }
        if canonical.is_some() {
            self.loading.pop();
        }
        ran
    }

    /// Carries out a command of the program (spec §3.9). `statement` is the command as
    /// written, and `dir` the folder of the file that holds it, if any.
    pub(crate) fn program(
        &mut self,
        program: Program,
        statement: &str,
        dir: Option<&Path>,
    ) -> Result<Done, Diagnostic> {
        match program {
            Program::Quit => Ok(Done::Quit),
            Program::Help => {
                self.show(statement, &crate::help::help());
                Ok(Done::Ran(Ran::default()))
            }
            Program::Examples { topic, span } => {
                let examples = crate::help::examples(topic.as_deref())
                    .map_err(|message| Diagnostic::new(Kind::InvalidArgument, message, span))?;
                self.show(statement, &examples);
                Ok(Done::Ran(Ran::default()))
            }
            Program::Load { path, span } => self.load(&path, span, dir).map(Done::Ran),
            Program::Version => {
                self.message(statement, &version());
                Ok(Done::Ran(Ran::default()))
            }
            Program::About => {
                self.message(statement, &about());
                Ok(Done::Ran(Ran::default()))
            }
            // The REPL clears its screen with the line editor (spec §5.3). In script and
            // one-shot mode the screen is cleared only when stdout is a terminal, so that
            // output to a file or a pipe stays clean; the RC file prints nothing.
            Program::Clear => {
                if matches!(self.mode, Mode::Script { .. }) && std::io::stdout().is_terminal() {
                    let _ = write!(self.out, "{CLEAR_SCREEN}");
                    let _ = self.out.flush();
                }
                Ok(Done::Ran(Ran::default()))
            }
            // The REPL carries out `:copy` itself (spec §5.3).
            Program::Copy { span } => Err(Diagnostic::new(
                Kind::InvalidArgument,
                "`:copy` works only in the interactive mode",
                span,
            )),
        }
    }

    /// Prints `text` as the output of the command `statement` (spec §5.6). The RC file prints
    /// nothing.
    fn message(&mut self, statement: &str, text: &str) {
        if let Mode::Script { echo } = self.mode {
            let text = if echo {
                self.painter.command(statement, text)
            } else {
                text.to_owned()
            };
            let _ = writeln!(self.out, "{text}");
        }
    }

    /// Prints help text for `statement`, as command output (spec §5.6). The RC file prints
    /// nothing.
    fn show(&mut self, statement: &str, help: &crate::help::Help) {
        if let Mode::Script { echo } = self.mode {
            let text = self.painter.help(help);
            let text = if echo {
                self.painter.command(statement, &text)
            } else {
                text
            };
            let _ = writeln!(self.out, "{text}");
        }
    }

    /// `:load PATH` (spec §5.11): runs the file's statements. `dir` is the folder of the file
    /// that holds the command, if any. A file that cannot be read, a loop, or nesting too deep
    /// is an error about the command, at `span`.
    pub(crate) fn load(
        &mut self,
        path: &str,
        span: Span,
        dir: Option<&Path>,
    ) -> Result<Ran, Diagnostic> {
        let failed = |message: String| Diagnostic::new(Kind::LoadFailed, message, span);
        let path = resolve(path, dir);
        let shown = path.display().to_string();
        let text = std::fs::read_to_string(&path)
            .map_err(|e| failed(format!("cannot read {shown}: {}", io_message(&e))))?;
        let canonical = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
        if self.loading.contains(&canonical) {
            return Err(failed(format!("{shown} is already being loaded"))
                .with_hint("a file cannot load itself, directly or through other files"));
        }
        if self.loading.len() >= MAX_LOAD_DEPTH {
            return Err(failed(format!(
                "files are loaded too deeply (limit {MAX_LOAD_DEPTH})"
            )));
        }
        let start = Instant::now();
        let ran = self.run(
            &text,
            &Origin {
                name: shown.clone(),
                path: Some(path),
            },
        );
        if self.mode == (Mode::Script { echo: true }) {
            let count = |n: usize| format!("{n} statement{}", if n == 1 { "" } else { "s" });
            let failed = match ran.failed {
                0 => String::new(),
                n => format!(", {n} failed"),
            };
            let stopped = if ran.interrupted { ", interrupted" } else { "" };
            // With `timing` on, the time the whole file took (spec §5.12).
            let took = if self.session.config().timing {
                format!(" in {}", crate::timing::format(start.elapsed()))
            } else {
                String::new()
            };
            let _ = writeln!(
                self.err,
                "loaded {shown}: {}{failed}{stopped}{took}",
                count(ran.statements)
            );
        }
        Ok(ran)
    }

    fn print(&mut self, outcome: &Outcome, statement: &Statement, name: &str) {
        let Mode::Script { echo } = self.mode else {
            return;
        };
        let painter = self.painter;
        let text = match outcome {
            // With --echo, comment lines and blank lines are copied, for context.
            Outcome::Empty if echo => Some(statement.text.clone()),
            Outcome::Empty => None,
            Outcome::Value { plain, .. } if !echo => Some(painter.value(plain)),
            Outcome::Defined { .. } if !echo => None,
            // With --echo, a command is shown before its output, so that the output cannot be
            // mistaken for a line of the script.
            other => match painter.command_output(other) {
                Some(text) if echo => Some(painter.command(&statement.text, &text)),
                Some(text) => Some(text),
                None => Some(painter.outcome(other)),
            },
        };
        if let Some(text) = text {
            let _ = writeln!(self.out, "{text}");
            let _ = self.out.flush();
        }
        if let Outcome::Value {
            note: Some(note), ..
        } = outcome
        {
            let _ = writeln!(self.err, "{name}:{}: note: {note}", statement.line);
        }
    }

    fn report(&mut self, d: &Diagnostic, statement: &Statement, name: &str) {
        let prefix = format!("{name}:{}: ", line_of(d, statement));
        let _ = writeln!(
            self.err,
            "{}",
            self.painter.diagnostic(d, &statement.text, &prefix)
        );
    }
}

/// Moves the cursor home and clears the screen, keeping the scrollback: what the line editor
/// writes for Ctrl-L in the REPL.
const CLEAR_SCREEN: &str = "\x1b[H\x1b[J";

/// `:version`: `rustcalc3 0.1.1 (1a2b3c4d5 2026-12-22, x86_64-unknown-linux-gnu)`. The commit
/// and its date are left out for a build that was not made from a git checkout.
pub(crate) fn version() -> String {
    let commit = env!("RUSTCALC3_COMMIT");
    let target = env!("RUSTCALC3_TARGET");
    let details = [commit, target]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    format!("rustcalc3 {} ({details})", env!("CARGO_PKG_VERSION"))
}

/// `:about`: a short description, the version, how this program was built, and the
/// repository.
fn about() -> String {
    format!(
        "rustcalc3 {}: {}.\nFractions, roots and π stay exact; rounded results are marked ≈.\n\
         {}\nSource, issues and releases: {}",
        env!("CARGO_PKG_VERSION"),
        env!("CARGO_PKG_DESCRIPTION"),
        built_with(),
        env!("CARGO_PKG_REPOSITORY"),
    )
}

/// `Built with rustc 1.100.1 for x86_64-unknown-linux-gnu: glibc 2.35 (static), the system
/// allocator, profile-guided optimisation.`
fn built_with() -> String {
    let rustc = env!("RUSTCALC3_RUSTC");
    let mut text = String::from("Built");
    if !rustc.is_empty() {
        text.push_str(" with ");
        text.push_str(rustc);
    }
    text.push_str(" for ");
    text.push_str(env!("RUSTCALC3_TARGET"));
    let mut parts = vec![env!("RUSTCALC3_LIBC"), crate::ALLOCATOR];
    if !env!("RUSTCALC3_PGO").is_empty() {
        parts.push("profile-guided optimisation");
    }
    if cfg!(debug_assertions) {
        parts.push("debug build");
    }
    parts.retain(|p| !p.is_empty());
    format!("{text}: {}.", parts.join(", "))
}

/// The file that a `:load` path names: `~/` is the home folder, and a relative path starts from
/// `dir`, or else the current folder.
fn resolve(path: &str, dir: Option<&Path>) -> PathBuf {
    if let Some(rest) = path.strip_prefix("~/")
        && let Some(home) = home()
    {
        return home.join(rest);
    }
    let path = Path::new(path);
    match dir {
        Some(dir) if path.is_relative() => dir.join(path),
        _ => path.to_path_buf(),
    }
}

/// The home folder: `$HOME` if it is set, on every system (Git Bash and MSYS set it on
/// Windows), or else the system's.
fn home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
        .or_else(|| directories::BaseDirs::new().map(|b| b.home_dir().to_path_buf()))
}

/// An I/O error for people: `No such file or directory`, without `(os error 2)`. The common
/// errors have the same words on every system (Windows says "The system cannot find the file
/// specified"), so messages and scripts that match them do not depend on the system.
fn io_message(e: &std::io::Error) -> String {
    use std::io::ErrorKind;
    match e.kind() {
        ErrorKind::NotFound => return "No such file or directory".to_owned(),
        ErrorKind::PermissionDenied => return "Permission denied".to_owned(),
        ErrorKind::IsADirectory => return "Is a directory".to_owned(),
        _ => {}
    }
    let text = e.to_string();
    match text.find(" (os error") {
        Some(i) => text[..i].to_owned(),
        None => text,
    }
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

    fn origin(name: &str) -> Origin {
        Origin {
            name: name.to_owned(),
            path: None,
        }
    }

    fn script(source: &str, echo: bool) -> (String, String, bool) {
        let mut session = Session::new(Config::default());
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let mut front = crate::front::ReplSettings::for_tests();
        let ok = Runner::new(
            &mut session,
            &mut front,
            Mode::Script { echo },
            Painter::plain(),
            &mut out,
            &mut err,
        )
        .run(source, &origin("f"))
        .ok();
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
            "No variables\n[ #f($x) = $x ]\ndisplay.precision = 4\n"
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
            "[ :set precision 4 ] => display.precision = 4\n[ $x = 1 ] => 1\n[ :unset $x ] => Removed $x\n"
        );
        let listing = script(":set\n", true).0;
        assert!(listing.starts_with(
            "[ :set ]\n  display.precision        = 10\n  display.format           = \"decimal\"\n"
        ));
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

    /// `timing` and `:time` (spec §5.12): the time of a statement on stderr, after its error
    /// if it failed. Definitions, lists and commands are timed only by `:time`.
    #[test]
    fn timing_in_scripts() {
        use crate::timing::mask;
        let source = "$a = 2\n:set timing on\n$a + 1\n#g $x = 1\n:set precision 3\n1/0\n\
                      :set timing off\n$a\n:time $a * 2\n:TIME :set precision 4\n:time // x\n";
        let (out, err, ok) = script(source, false);
        assert_eq!(
            out,
            "2\nsession.timing = \"on\"\n3\ndisplay.precision = 3\nsession.timing = \"off\"\n2\n4\ndisplay.precision = 4\n"
        );
        assert!(!ok);
        assert_eq!(
            mask(&err),
            "f:3: time: T\n\
             f:6: error: division by zero\n  1/0\n  ^^^\nf:6: time: T\n\
             f:9: time: T\nf:10: time: T\n\
             f:11: error: `:time` needs a statement\n  :time // x\n  ^^^^^\n  \
             hint: write the statement after it, such as `:time 2000!`\n"
        );
        // `:time` changes `$ans` like the statement does.
        assert_eq!(script(":time 6 * 7\n$ans\n", false).0, "42\n42\n");
    }

    /// A setting made in a file says so: the file's name and the line (spec §3.9).
    #[test]
    fn settings_from_a_file() {
        let (out, _, ok) = script("\n:set precision 4\n:get precision\n", false);
        assert!(ok);
        assert_eq!(
            out,
            "display.precision = 4\ndisplay.precision = 4 (default 10, from f:2)\n  \
             significant digits in results; [1, 1000]\n"
        );
    }

    /// With `timing` on, the summary of `:load` gives the time the file took (spec §5.12).
    #[test]
    fn timing_a_load() {
        use crate::timing::mask;
        let dir = std::env::temp_dir().join(format!("rustcalc3-timing-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let lib = dir.join("lib.calc");
        std::fs::write(&lib, "1 + 1\n").unwrap();
        let source = format!(":set timing on\n:load {}\n", lib.display());
        let (_, err, ok) = script(&source, true);
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(ok);
        assert_eq!(
            mask(&err),
            format!(
                "{}:1: time: T\nloaded {}: 1 statement in T\n",
                lib.display(),
                lib.display()
            )
        );
    }

    #[test]
    fn rc_mode_is_silent_except_for_errors() {
        let mut session = Session::new(Config::default());
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let source = "$g = 9.8\nsqrt 2 + sqrt 3 == sqrt(5 + 2 sqrt 6)\n$oops";
        let mut front = crate::front::ReplSettings::for_tests();
        let ok = Runner::new(
            &mut session,
            &mut front,
            Mode::Rc,
            Painter::plain(),
            &mut out,
            &mut err,
        )
        .run(source, &origin("rc"))
        .ok();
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
