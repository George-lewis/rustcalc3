//! The `rustcalc3` command-line program (spec chapter 5).

mod cli;
mod clipboard;
mod commands;
mod config;
mod help;
mod init;
mod prompt;
mod rc;
mod repl;
mod run;
mod style;
mod theme;
mod timing;

use rustcalc3_core::text::format_note;
use rustcalc3_core::{Config, Outcome, Session, Source};
use std::io::{IsTerminal, Read, Write};
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;
use style::Painter;

// musl's own allocator makes big-number work 1.5–2× slower; jemalloc brings the musl builds
// level with glibc (docs/performance.md). glibc builds keep the system allocator, which starts
// fastest.
#[cfg(target_env = "musl")]
#[global_allocator]
static GLOBAL: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

/// The allocator above, for `:about`.
const ALLOCATOR: &str = if cfg!(target_env = "musl") {
    "jemalloc"
} else {
    "the system allocator"
};

fn main() -> ExitCode {
    // Usage errors exit with 2, --help and --version with 0 (spec §5.2, §5.8).
    let args = cli::Args::parse();
    ExitCode::from(start(&args))
}

/// Runs the program; returns the exit code (spec §5.8).
fn start(args: &cli::Args) -> u8 {
    if let Some(mode) = args.init {
        let mode = match mode {
            cli::InitArg::Missing => init::Mode::Missing,
            cli::InitArg::Overwrite => init::Mode::Overwrite,
        };
        return init::run(args.rc.as_ref(), mode);
    }
    if let Some(name) = &args.dump_theme {
        return theme::dump(name);
    }
    let mut warn = |w: String| eprintln!("warning: {w}");
    let file = config::read(&mut warn);
    let (out, err) = style::enabled_for(args.color);
    // With colour off on both streams, no style is ever shown, so the theme is not loaded
    // (spec §5.10). A theme named with --theme is, because its problems are errors.
    let theme = if !out && !err && args.theme.is_none() {
        theme::Theme::plain()
    } else {
        match theme::load(args.theme.as_deref(), file.theme.as_deref(), &mut warn) {
            Ok(theme) => theme,
            Err(e) => {
                eprintln!("error: {e}");
                return 2;
            }
        }
    };
    // One theme for the whole run.
    let painter = Painter {
        out,
        err,
        theme: Box::leak(Box::new(theme)),
    };
    // Inputs are shown by default only in the REPL (spec §5.6). The RC file and options can
    // change that.
    let repl = args.expression.is_empty() && args.file.is_none() && std::io::stdin().is_terminal();
    // On the REPL's first start, the RC and config files are written from their templates
    // (spec §5.3). They hold only comments, so nothing changes until the user edits them.
    if repl {
        for line in init::first_start() {
            eprintln!("{line}");
        }
    }
    let config = Config {
        show_inputs: repl,
        ..Config::default()
    };
    let mut session = if main_stack_is_enough() {
        Session::on_this_thread(config)
    } else {
        Session::new(config)
    };
    // Settings given as options apply to the RC file too, and again after it, so that they
    // win over it. The values were checked when the options were parsed, so these commands
    // cannot fail.
    let settings = args.settings();
    session.set_source(Source::Option);
    for setting in &settings {
        let _ = session.execute(setting);
    }
    let (mut out, mut err) = (std::io::stdout(), std::io::stderr());

    // The RC file runs first in every mode; its errors do not change the exit code.
    if !args.no_rc {
        match rc::read(args.rc.as_ref()) {
            Ok(Some(text)) => {
                let origin = run::Origin {
                    name: "rc".to_owned(),
                    path: rc::path(args.rc.as_ref()).map(|rc| rc.path),
                };
                run::Runner::new(&mut session, run::Mode::Rc, painter, &mut out, &mut err)
                    .run(&text, &origin);
            }
            Ok(None) => {}
            Err(message) => {
                eprintln!("error: {message}");
                return 2;
            }
        }
    }

    session.set_source(Source::Option);
    for setting in &settings {
        let _ = session.execute(setting);
    }
    session.set_source(Source::Session);

    if !args.expression.is_empty() {
        let echo = args.echo(std::io::stdout().is_terminal());
        return one_shot(&mut session, &args.expression.join(" "), echo, painter);
    }
    let script = match &args.file {
        Some(path) if path != Path::new("-") => match std::fs::read_to_string(path) {
            Ok(text) => Some((text, path.display().to_string(), Some(path.clone()))),
            Err(e) => {
                eprintln!("error: cannot read {}: {e}", path.display());
                return 2;
            }
        },
        Some(_) => Some((read_stdin(), "stdin".to_owned(), None)),
        None if !std::io::stdin().is_terminal() => Some((read_stdin(), "stdin".to_owned(), None)),
        None => None,
    };
    if let Some((text, name, path)) = script {
        let echo = args.echo(std::io::stdout().is_terminal());
        let mode = run::Mode::Script { echo };
        let ran = run::Runner::new(&mut session, mode, painter, &mut out, &mut err)
            .run(&text, &run::Origin { name, path });
        return u8::from(!ran.ok());
    }
    interactive(&mut session, &file, painter)
}

fn read_stdin() -> String {
    let mut text = String::new();
    let _ = std::io::stdin().read_to_string(&mut text);
    text
}

/// One-shot mode (spec §5.6): with `echo`, the output of the REPL; otherwise the plain value
/// only. Definitions and lists print as in the REPL. With `:time` or the `timing` setting, the
/// time follows on stderr (spec §5.12).
fn one_shot(session: &mut Session, statement: &str, echo: bool, painter: Painter) -> u8 {
    let (text, time_span) = match timing::split(statement) {
        Some((inner, span)) => (inner.trim_start(), Some(span)),
        None => (statement, None),
    };
    let start = Instant::now();
    let result = session.execute(text);
    let mut elapsed = start.elapsed();
    if let (Ok(Outcome::Empty), Some(span)) = (&result, time_span) {
        let d = timing::needs_statement(span);
        eprintln!("{}", painter.diagnostic(&d, statement, ""));
        return 1;
    }
    let timed = time_span.is_some() || (session.config().timing && timing::counts(text, &result));
    let code = if let Some(command) = result.as_ref().ok().and_then(commands::parse) {
        let (mut out, mut err) = (std::io::stdout(), std::io::stderr());
        let mode = run::Mode::Script { echo };
        let done = command.and_then(|c| {
            run::Runner::new(session, mode, painter, &mut out, &mut err).program(c, text, None)
        });
        elapsed = start.elapsed();
        match done {
            Ok(run::Done::Quit) => 0,
            Ok(run::Done::Ran(ran)) => u8::from(!ran.ok()),
            Err(d) => {
                eprintln!("{}", painter.diagnostic(&d, text, ""));
                1
            }
        }
    } else {
        match result {
            Ok(outcome) => {
                let output = match (&outcome, painter.command_output(&outcome)) {
                    (Outcome::Empty | Outcome::Command { .. }, _) => None,
                    (Outcome::Value { plain, .. }, _) if !echo => Some(painter.value(plain)),
                    (_, Some(output)) if echo => Some(painter.command(text, &output)),
                    (_, Some(output)) => Some(output),
                    (other, None) => Some(painter.outcome(other)),
                };
                if let Some(output) = output {
                    let _ = writeln!(std::io::stdout(), "{output}");
                }
                if let Some(note) = format_note(&outcome) {
                    eprintln!("{note}");
                }
                0
            }
            Err(d) => {
                eprintln!("{}", painter.diagnostic(&d, text, ""));
                1
            }
        }
    };
    if timed {
        eprintln!("{}", painter.time(elapsed, ""));
    }
    code
}

/// The REPL (spec §5.3). Ctrl-C while a statement runs cancels it.
fn interactive(session: &mut Session, file: &config::ConfigFile, painter: Painter) -> u8 {
    // Prompts are only shown here, so problems with them are only reported here.
    let (main, continuation) = prompt::templates(
        file.prompt.as_deref(),
        file.continuation_prompt.as_deref(),
        &mut |w| eprintln!("warning: {w}"),
    );
    let prompts = repl::Prompts { main, continuation };
    let interrupter = session.interrupter();
    // If the handler cannot be set, Ctrl-C keeps its default effect.
    let _ = ctrlc::set_handler(move || interrupter.interrupt());
    let mut err = std::io::stderr();
    let mut editor =
        match repl::Editor::new(rc::history_path(), painter.theme, painter.out, &mut err) {
            Ok(editor) => editor,
            Err(e) => {
                eprintln!("error: cannot start the line editor: {e}");
                return 2;
            }
        };
    repl::run(
        session,
        &mut editor,
        &prompts,
        painter,
        &mut std::io::stdout(),
        &mut err,
    );
    0
}

/// True if the main thread may grow its stack to [`Session::STACK_NEEDED`], so the session can
/// run there without a thread of its own. On Unix the main thread's stack grows up to the
/// `RLIMIT_STACK` limit (`ulimit -s`, normally 8 MiB). Elsewhere (Windows gives 1 MiB) it is not
/// checked, and the session starts a thread.
fn main_stack_is_enough() -> bool {
    #[cfg(unix)]
    {
        let limit = rustix::process::getrlimit(rustix::process::Resource::Stack);
        limit
            .current
            .is_none_or(|bytes| bytes >= Session::STACK_NEEDED as u64)
    }
    #[cfg(not(unix))]
    {
        false
    }
}
