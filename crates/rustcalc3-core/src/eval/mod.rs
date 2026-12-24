//! The evaluator and the session environment (spec §3.3–§3.9).
//!
//! Each statement is parsed, compiled (`compile.rs`) and run (`vm.rs`). The session changes only
//! after the statement has succeeded, so a failed statement leaves it exactly as it was
//! (spec §3.3).

mod compile;
mod vm;

#[cfg(test)]
mod tests;

use crate::diag::{Diagnostic, Kind, Span};
use crate::number::{Ctx, Style};
use crate::settings::{self, Setting};
use crate::syntax::ast::{Command, NameArg, Stmt};
use crate::syntax::{parser, render};
use crate::units::display;
use crate::units::quantity::{Quantity, UnitCtx};
use crate::usage;
use crate::{Compare, Config, Display, Exponent, Outcome, Rendered, Summary};
use compile::Code;
use rand::{Rng as _, SeedableRng as _};
use rand_chacha::ChaCha8Rng;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::rc::Rc;
use std::sync::mpsc;
use std::thread;

/// The stack of the evaluation thread. Parsing, rendering and compiling recurse once per level
/// of nesting (at most 256, spec §2.6); unoptimized builds need several MiB for that. Only the
/// pages that are used take memory.
const STACK_SIZE: usize = 64 * 1024 * 1024;

/// The stack that the deepest statement needs, with a wide margin: measured at about 0.75 MiB
/// in optimized builds and 5.9 MiB in unoptimized ones (`stack_probe` in the tests). Nothing
/// else uses native recursion: computed reals use a work stack (architecture.md §3).
pub(crate) const STACK_NEEDED: usize = if cfg!(debug_assertions) {
    16 * 1024 * 1024
} else {
    2 * 1024 * 1024
};

/// A statement's result, the settings after it, and the number of the next statement.
type Reply = (Result<Outcome, Diagnostic>, Config, u64);

/// A request to the evaluation thread.
#[derive(Debug)]
pub(crate) enum Request {
    /// A statement, and where it comes from (for the sources of settings it sets).
    Execute(String, settings::Source),
    Summary {
        ans_width: usize,
    },
    /// The settings that the front end registered (spec §3.9).
    Register(&'static [settings::SettingInfo]),
}

/// The evaluation thread's answer to a [`Request`].
#[derive(Debug)]
pub(crate) enum Answer {
    Execute(Reply),
    Summary(Summary),
    Registered,
}

/// Runs statements on a thread of its own with a big stack. The session state is created on
/// that thread and never leaves it; statements go in and results come out as plain data.
#[derive(Debug)]
pub(crate) enum Runner {
    Thread {
        requests: Option<mpsc::Sender<Request>>,
        replies: mpsc::Receiver<Answer>,
        thread: Option<thread::JoinHandle<()>>,
    },
    /// Statements run on the caller's thread: chosen by a caller with [`STACK_NEEDED`] of stack,
    /// or used if the thread cannot be started.
    Here(Box<State>),
}

impl Runner {
    pub(crate) fn new(config: Config, interrupter: &crate::Interrupter) -> Self {
        let flag = interrupter.0.clone();
        let (requests, inbox) = mpsc::channel::<Request>();
        let (outbox, replies) = mpsc::channel::<Answer>();
        let thread_config = config.clone();
        let spawned = thread::Builder::new()
            .name("rustcalc3-eval".to_owned())
            .stack_size(STACK_SIZE)
            .spawn(move || {
                crate::interrupt::install(flag);
                let mut state = State::new(thread_config);
                while let Ok(request) = inbox.recv() {
                    let answer = match request {
                        Request::Execute(statement, source) => {
                            state.source = source;
                            let result = state.execute(&statement);
                            Answer::Execute((result, state.config.clone(), state.next_statement))
                        }
                        Request::Summary { ans_width } => Answer::Summary(state.summary(ans_width)),
                        Request::Register(front) => {
                            state.front = front;
                            Answer::Registered
                        }
                    };
                    if outbox.send(answer).is_err() {
                        break;
                    }
                }
            });
        if let Ok(thread) = spawned {
            Runner::Thread {
                requests: Some(requests),
                replies,
                thread: Some(thread),
            }
        } else {
            Runner::here(config, interrupter)
        }
    }

    /// Runs statements on the caller's thread.
    pub(crate) fn here(config: Config, interrupter: &crate::Interrupter) -> Self {
        crate::interrupt::install(interrupter.0.clone());
        Runner::Here(Box::new(State::new(config)))
    }

    /// Runs a statement; returns its result and the settings after it.
    pub(crate) fn execute(&mut self, statement: &str, source: &settings::Source) -> Reply {
        match self.ask(Request::Execute(statement.to_owned(), source.clone())) {
            Answer::Execute(reply) => reply,
            _ => unreachable!("an answer to another request"),
        }
    }

    /// Tells the session the settings that the front end registered (spec §3.9).
    pub(crate) fn register(&mut self, front: &'static [settings::SettingInfo]) {
        self.ask(Request::Register(front));
    }

    /// Facts about the session for a prompt (spec §5.10).
    pub(crate) fn summary(&mut self, ans_width: usize) -> Summary {
        match self.ask(Request::Summary { ans_width }) {
            Answer::Summary(summary) => summary,
            _ => unreachable!("an answer to another request"),
        }
    }

    fn ask(&mut self, request: Request) -> Answer {
        match self {
            Runner::Here(state) => match request {
                Request::Execute(statement, source) => {
                    state.source = source;
                    let result = state.execute(&statement);
                    Answer::Execute((result, state.config.clone(), state.next_statement))
                }
                Request::Summary { ans_width } => Answer::Summary(state.summary(ans_width)),
                Request::Register(front) => {
                    state.front = front;
                    Answer::Registered
                }
            },
            Runner::Thread {
                requests,
                replies,
                thread,
            } => {
                if let Some(requests) = requests
                    && requests.send(request).is_ok()
                    && let Ok(answer) = replies.recv()
                {
                    return answer;
                }
                // The thread has stopped, so it panicked: pass the panic on.
                if let Some(thread) = thread.take()
                    && let Err(payload) = thread.join()
                {
                    std::panic::resume_unwind(payload);
                }
                unreachable!("the evaluation thread stopped without a panic")
            }
        }
    }
}

impl Drop for Runner {
    fn drop(&mut self) {
        if let Runner::Thread {
            requests, thread, ..
        } = self
        {
            // Closing the channel ends the thread's loop.
            requests.take();
            if let Some(thread) = thread.take() {
                let _ = thread.join();
            }
        }
    }
}

/// A user function (spec §3.6.1).
#[derive(Debug)]
pub(crate) struct Function {
    pub name: String,
    pub params: Vec<String>,
    pub code: Code,
    /// The body as written, for traces (spec §6.2).
    pub source: String,
    /// The echo of the definition, for the function list (spec §5.6).
    pub echo: Rendered,
}

/// Variables and functions. Maps keep names sorted in code point order (spec §3.7).
#[derive(Debug, Default, Clone)]
pub(crate) struct Env {
    pub vars: BTreeMap<String, Quantity>,
    pub funcs: BTreeMap<String, Rc<Function>>,
    /// The latest results with the numbers of their statements, oldest first; the last is
    /// `$ans` (spec §3.5).
    pub results: VecDeque<(u64, Quantity)>,
}

/// Names and values in brief, for `show_inputs` (spec §5.6).
type Inputs = Vec<(String, String)>;

/// The most display columns an input value takes (spec §5.6).
const INPUT_WIDTH: usize = 12;

/// A value in at most [`INPUT_WIDTH`] columns, or a little more for `≈ ` (spec §5.6): its
/// result text if it fits, else its exact form (`2√2`), else fewer digits. An approximate value
/// starts with `≈ `.
fn brief(q: &Quantity, uc: &crate::units::quantity::UnitCtx) -> String {
    use unicode_width::UnicodeWidthStr as _;
    let Ok(shown) = display::show(q, uc) else {
        return "…".to_owned();
    };
    let text = shown.text;
    if text.width() <= INPUT_WIDTH + 2 {
        return text;
    }
    if let Some((exact, _)) = text.split_once(" ≈ ")
        && exact.width() <= INPUT_WIDTH
    {
        return exact.to_owned();
    }
    let short = display::show_within(q, uc, INPUT_WIDTH).unwrap_or_else(|_| "…".to_owned());
    if text.contains('≈') {
        format!("≈ {short}")
    } else {
        short
    }
}

/// The body is only a name, such as `$r` or `(_2)`: its value is the result, so no inputs are
/// shown.
fn is_one_name(body: &crate::syntax::ast::Body) -> bool {
    use crate::syntax::ast::ExprKind;
    let mut e = &body.result;
    while let ExprKind::Group(inner) = &e.kind {
        e = inner;
    }
    body.bindings.is_empty()
        && matches!(
            e.kind,
            ExprKind::Variable(_) | ExprKind::Previous { .. } | ExprKind::StatementResult(_)
        )
}

/// How many results `_N` can reach back (spec §3.5).
pub(crate) const MAX_RESULTS: usize = 1000;

impl Env {
    /// Sets `$ans` to the result of statement `number`, and keeps it for `_N` and `@N` (spec
    /// §3.5).
    fn set_ans(&mut self, number: u64, value: Quantity) {
        if self.results.len() == MAX_RESULTS {
            self.results.pop_front();
        }
        self.results.push_back((number, value.clone()));
        self.vars.insert("ans".to_owned(), value);
    }
}

/// The session's state (spec §3.7).
#[derive(Debug)]
pub(crate) struct State {
    pub config: Config,
    pub env: Env,
    pub rng: Rng,
    /// The number of the next non-empty statement, from 1 (spec §3.5).
    pub next_statement: u64,
    /// The number of the last `:reset`, which forgot the results before it.
    pub cleared: u64,
    /// The settings the session started with, which `:config reset` puts back.
    pub defaults: Config,
    /// Where each setting that was set got its value, by full name (spec §3.9).
    pub sources: HashMap<&'static str, settings::Source>,
    /// Where the statements now running come from.
    pub source: settings::Source,
    /// The settings that the front end registered (spec §3.9).
    pub front: &'static [settings::SettingInfo],
}

/// The session's random number generator (spec §3.7). Without a seed, it is seeded from the
/// operating system when a statement first uses it: most sessions never do, and the seeding
/// took 20–30 µs of every start.
#[derive(Debug)]
pub(crate) struct Rng(Option<ChaCha8Rng>);

impl Rng {
    fn new(seed: Option<u64>) -> Self {
        Self(seed.map(ChaCha8Rng::seed_from_u64))
    }

    pub(crate) fn next_u64(&mut self) -> u64 {
        self.0.get_or_insert_with(rand::make_rng).next_u64()
    }
}

impl State {
    pub(crate) fn new(config: Config) -> Self {
        let rng = Rng::new(config.seed);
        Self {
            defaults: config.clone(),
            config,
            env: Env::default(),
            rng,
            next_statement: 1,
            cleared: 0,
            sources: HashMap::new(),
            source: settings::Source::Session,
            front: &[],
        }
    }

    /// The context of a computation, with the settings in effect. Building it also hands the
    /// limits of computed reals to the engine, so every computation runs with them.
    fn ctx(&self) -> Ctx {
        crate::number::real::set_limits(self.config.limits.real());
        Ctx {
            exact_bits: self.config.limits.exact_bits(),
            compare_digits: self.config.compare_digits,
            strict: self.config.compare == Compare::Strict,
            complex: self.config.complex,
        }
    }

    fn style(&self) -> Style {
        Style {
            precision: u32::from(self.config.precision),
            fraction: self.config.display == Display::Fraction,
            power: self.config.exponent == Exponent::Power,
            polar: self.config.polar,
        }
    }

    /// `$ans` in at most `ans_width` columns, and the numbers of variables and functions.
    fn summary(&self, ans_width: usize) -> Summary {
        let ans = self
            .env
            .vars
            .get("ans")
            .and_then(|q| display::show_within(q, &self.unit_ctx(), ans_width).ok());
        Summary {
            ans,
            variables: self.env.vars.keys().filter(|name| *name != "ans").count(),
            functions: self.env.funcs.len(),
        }
    }

    fn unit_ctx(&self) -> UnitCtx {
        UnitCtx {
            ctx: self.ctx(),
            style: self.style(),
            mode: self.config.units,
            base: u32::from(self.config.base),
        }
    }

    /// The value in the result format with its units, and the note for an approximately
    /// decided value (spec §3.2.1, §6.4, §7.5.3).
    fn show(
        &self,
        value: &Quantity,
        span: Span,
    ) -> Result<(display::ShownValue, Option<String>), Diagnostic> {
        let uc = self.unit_ctx();
        let shown = display::show(value, &uc).map_err(|e| vm::number_diagnostic(e, span))?;
        let note = (value.value.is_marked() || shown.marked)
            .then(|| format!("decided by comparing {} digits", uc.ctx.compare_digits));
        Ok((shown, note))
    }

    /// Runs a statement. Every statement but an empty one gets the next number, whether it
    /// succeeds or not (spec §3.5).
    pub(crate) fn execute(&mut self, statement: &str) -> Result<Outcome, Diagnostic> {
        let result = self
            .execute_numbered(statement)
            .map_err(|d| raise_hint(d, statement));
        if !matches!(result, Ok(Outcome::Empty)) {
            self.next_statement += 1;
        }
        result
    }

    fn execute_numbered(&mut self, statement: &str) -> Result<Outcome, Diagnostic> {
        let number = self.next_statement;
        let stmt = parser::parse_with(statement, self.front)?;
        let echo = render::statement(&stmt);
        self.statement(stmt, echo, statement, number)
    }

    /// Runs a parsed statement, number `number`, whose source is `statement`.
    fn statement(
        &mut self,
        stmt: Stmt,
        echo: Option<Rendered>,
        statement: &str,
        number: u64,
    ) -> Result<Outcome, Diagnostic> {
        let whole = Span::new(0, statement.chars().count());
        match stmt {
            Stmt::Empty => Ok(Outcome::Empty),
            // The settings hold for this statement alone, even if it fails (spec §2.5.3).
            Stmt::With { stmt, settings } => {
                let saved = self.config.clone();
                // If a name is given twice, the last value holds.
                let mut last: Vec<Setting> = Vec::new();
                for setting in settings {
                    last.retain(|s| s.parts().0 != setting.parts().0);
                    last.push(setting);
                }
                for &setting in &last {
                    self.apply(setting);
                }
                // Only settings that differ from the session's can make a difference.
                let changed: Vec<Setting> = last
                    .into_iter()
                    .filter(|s| {
                        let name = s.parts().0;
                        settings::value(&self.config, name) != settings::value(&saved, name)
                    })
                    .collect();
                let recording = usage::Recording::start(watch(&changed, &saved));
                let mut result = self.statement(*stmt, echo, statement, number);
                let used = recording.finish();
                if let Ok(Outcome::Value {
                    value,
                    note,
                    settings,
                    ..
                }) = &mut result
                {
                    let kept = self.effective(&changed, &saved, used, (value, note.as_ref()));
                    *settings = render::settings(&kept);
                }
                self.config = saved;
                result
            }
            Stmt::Command(command) => self.command(command),
            Stmt::ListVars => self.list_vars(),
            Stmt::ListFuncs => Ok(self.list_funcs()),
            Stmt::Expr(body) => {
                let code = compile::body(&body, &[], 0);
                let (value, mut inputs) = self.run(&code, statement)?;
                if is_one_name(&body) {
                    inputs.clear();
                }
                let (shown, note) = self.show(&value, whole)?;
                self.env.set_ans(number, value);
                Ok(Outcome::Value {
                    echo: echo.unwrap_or_default(),
                    value: shown.text,
                    plain: shown.plain,
                    note,
                    settings: Rendered::default(),
                    inputs,
                })
            }
            Stmt::Assign { name, body, .. } => {
                let code = compile::body(&body, &[], 0);
                let (value, mut inputs) = self.run(&code, statement)?;
                if is_one_name(&body) {
                    inputs.clear();
                }
                let (shown, note) = self.show(&value, whole)?;
                self.env.vars.insert(name, value.clone());
                self.env.set_ans(number, value);
                Ok(Outcome::Value {
                    echo: echo.unwrap_or_default(),
                    value: shown.text,
                    plain: shown.plain,
                    note,
                    settings: Rendered::default(),
                    inputs,
                })
            }
            Stmt::Define {
                name, params, body, ..
            } => {
                let params: Vec<String> = params.into_iter().map(|(p, _)| p).collect();
                let source: String = statement
                    .chars()
                    .skip(body.span.start)
                    .take(body.span.end - body.span.start)
                    .collect();
                let code = compile::body(&body, &params, body.span.start);
                let echo = echo.unwrap_or_default();
                self.env.funcs.insert(
                    name.clone(),
                    Rc::new(Function {
                        name,
                        params,
                        code,
                        source,
                        echo: echo.clone(),
                    }),
                );
                Ok(Outcome::Defined { echo })
            }
        }
    }

    /// Runs a statement's code. With `show_inputs`, also returns the values it read from the
    /// session (spec §5.6), shown in brief; otherwise none.
    fn run(&mut self, code: &Code, source: &str) -> Result<(Quantity, Inputs), Diagnostic> {
        let mut machine = vm::Machine {
            env: &self.env,
            uc: self.unit_ctx(),
            max_depth: self.config.limits.get(settings::Limit::CallDepth),
            rng: &mut self.rng,
            input: code,
            input_source: source,
            statement: self.next_statement,
            cleared: self.cleared,
            inputs: self.config.show_inputs.then(Vec::new),
        };
        let value = machine.run()?;
        let inputs = machine.inputs.take().unwrap_or_default();
        let uc = self.unit_ctx();
        let inputs = inputs
            .into_iter()
            .map(|(name, q)| (name, brief(&q, &uc)))
            .collect();
        Ok((value, inputs))
    }

    fn list_vars(&self) -> Result<Outcome, Diagnostic> {
        let mut list = Vec::new();
        for (name, value) in &self.env.vars {
            let text = self.show(value, Span::new(0, 0))?.0.text;
            list.push((name.clone(), text));
        }
        Ok(Outcome::Variables(list))
    }

    fn list_funcs(&self) -> Outcome {
        Outcome::Functions(self.env.funcs.values().map(|f| f.echo.clone()).collect())
    }

    fn command(&mut self, command: Command) -> Result<Outcome, Diagnostic> {
        Ok(match command {
            Command::Other {
                name,
                name_span,
                argument,
                argument_span,
            } => Outcome::Command {
                name,
                name_span,
                argument,
                argument_span,
            },
            Command::Vars => self.list_vars()?,
            Command::Funcs => self.list_funcs(),
            Command::Reset => {
                self.env = Env::default();
                self.cleared = self.next_statement;
                Outcome::Message("Reset".to_owned())
            }
            Command::Unset(names) => {
                // Every name must exist; otherwise nothing is removed (spec §3.9).
                for (name, span) in &names {
                    let missing = match name {
                        NameArg::Variable(n) if !self.env.vars.contains_key(n) => {
                            Some((Kind::UnknownVariable, format!("unknown variable `${n}`")))
                        }
                        NameArg::Function(n) if !self.env.funcs.contains_key(n) => {
                            Some((Kind::UnknownFunction, format!("unknown function `#{n}`")))
                        }
                        _ => None,
                    };
                    if let Some((kind, message)) = missing {
                        return Err(Diagnostic::new(kind, message, *span));
                    }
                }
                let mut removed = Vec::new();
                for (name, _) in names {
                    match name {
                        NameArg::Variable(n) => {
                            self.env.vars.remove(&n);
                            removed.push(format!("${n}"));
                        }
                        NameArg::Function(n) => {
                            self.env.funcs.remove(&n);
                            removed.push(format!("#{n}"));
                        }
                    }
                }
                Outcome::Message(format!("Removed {}", removed.join(", ")))
            }
            Command::ShowSettings { names, brief, all } => Outcome::Settings {
                entries: names.iter().map(|name| self.entry(name)).collect(),
                brief,
                all,
            },
            Command::FrontEnd(request) => Outcome::FrontEnd(request),
            Command::Set(setting) => {
                let name = self.apply(setting);
                self.sources.insert(name, self.source.clone());
                Outcome::Message(self.setting_line(name))
            }
            Command::ResetSettings { names, front, span } => {
                let defaults = self.defaults.clone();
                for name in &names {
                    settings::copy(&mut self.config, &defaults, name);
                    self.sources.remove(name);
                    if *name == "session.seed" {
                        self.rng = Rng::new(self.config.seed);
                    }
                }
                // The front end resets its own and says so.
                if !front.is_empty() {
                    return Ok(Outcome::FrontEnd(settings::FrontEndRequest {
                        names: front,
                        action: settings::FrontEndAction::Reset { all: true },
                        span,
                    }));
                }
                Outcome::Message(match names.as_slice() {
                    [name] => self.setting_line(name),
                    _ if names.len() == settings::SETTINGS.len() => {
                        "Every setting is back to its default".to_owned()
                    }
                    _ => names
                        .iter()
                        .map(|name| self.setting_line(name))
                        .collect::<Vec<_>>()
                        .join("\n"),
                })
            }
        })
    }

    /// Applies a setting and returns its name.
    fn apply(&mut self, setting: Setting) -> &'static str {
        let c = &mut self.config;
        match setting {
            Setting::Precision(p) => {
                c.precision = p;
                "display.precision"
            }
            Setting::Format(d) => {
                c.display = d;
                "display.format"
            }
            Setting::Exponent(e) => {
                c.exponent = e;
                "display.exponent"
            }
            Setting::Polar(p) => {
                c.polar = p;
                "display.polar"
            }
            Setting::Complex(on) => {
                c.complex = on;
                "compute.complex"
            }
            Setting::Base(b) => {
                c.base = b;
                "display.base"
            }
            Setting::Units(u) => {
                c.units = u;
                "display.units"
            }
            Setting::Compare(m) => {
                c.compare = m;
                "compute.compare"
            }
            Setting::CompareDigits(n) => {
                c.compare_digits = n;
                "compute.compare_digits"
            }
            Setting::Limit(limit, n) => {
                c.limits.set(limit, n);
                limit.name()
            }
            Setting::Seed(s) => {
                c.seed = Some(s);
                self.rng = Rng::new(Some(s));
                "session.seed"
            }
            Setting::ShowInputs(on) => {
                c.show_inputs = on;
                "session.show_inputs"
            }
            Setting::Timing(on) => {
                c.timing = on;
                "session.timing"
            }
        }
    }

    /// The settings of a `with` clause that made a difference to its result (spec §2.5.3).
    /// `changed` are those whose value differs from the session's, `saved` holds the session's
    /// settings, `used` says which computation settings decided something, and `shown` is the
    /// result text and note. The clause's settings are in effect.
    fn effective(
        &mut self,
        changed: &[Setting],
        saved: &Config,
        used: usage::Used,
        shown: (&String, Option<&String>),
    ) -> Vec<Setting> {
        let with = self.config.clone();
        let ans = self.env.vars.get("ans").cloned();
        let mut kept = Vec::new();
        for &setting in changed {
            let effective = match setting {
                Setting::Complex(_) => used.complex,
                Setting::Compare(_) => used.compare,
                Setting::CompareDigits(_) => used.compare_digits,
                Setting::Limit(limit, _) => used.limits[limit as usize],
                // A display setting: show the result with the session's value instead.
                _ => ans.as_ref().is_none_or(|value| {
                    settings::copy(&mut self.config, saved, setting.parts().0);
                    let again = self.show(value, Span::new(0, 0));
                    self.config = with.clone();
                    again.is_ok_and(|(text, note)| (&text.text, note.as_ref()) != shown)
                }),
            };
            if effective {
                kept.push(setting);
            }
        }
        kept
    }

    /// `name = value` for `:set` (spec §3.9).
    fn setting_line(&self, name: &str) -> String {
        format!("{name} = {}", settings::value(&self.config, name))
    }

    /// The setting with full name `name`, as `:config` shows it.
    fn entry(&self, name: &str) -> settings::SettingEntry {
        let info = *settings::find(name).unwrap_or(&settings::SETTINGS[0]);
        settings::SettingEntry {
            info,
            value: settings::value(&self.config, name),
            default: settings::value(&self.defaults, name),
            source: self.sources.get(name).cloned().unwrap_or_default(),
        }
    }
}

/// For an error from a work limit, the hint that says how to raise it (spec §3.1): for a short
/// statement, the statement with `with`, then `:set`. Short names, as people type them.
fn raise_hint(mut d: Diagnostic, statement: &str) -> Diagnostic {
    let Some((limit, value)) = d.raise.take() else {
        return d;
    };
    let short = limit.name().trim_start_matches("limits.");
    let set = format!(":set {short} {value}");
    let code = statement.split("//").next().unwrap_or("").trim();
    let hint = if code.chars().count() <= 40
        && !code.starts_with(':')
        && !code.contains(" with ")
        && !code.contains('\n')
    {
        format!("{code} with {short} {value}, or {set}")
    } else {
        format!("{set}, or `with {short} {value}` for one statement")
    };
    d.with_hint(hint)
}

/// The computation settings of a `with` clause to watch (spec §2.5.3): those in `changed`, with
/// the session's values from `saved`.
fn watch(changed: &[Setting], saved: &Config) -> usage::Watch {
    let mut w = usage::Watch::default();
    for setting in changed {
        match setting {
            Setting::Complex(_) => w.complex = true,
            Setting::Compare(_) => w.compare = true,
            Setting::CompareDigits(_) => w.compare_digits = Some(saved.compare_digits),
            Setting::Limit(limit, _) => {
                let l = &saved.limits;
                let real = l.real();
                w.limits[*limit as usize] = Some(match limit {
                    settings::Limit::ExactDigits => l.exact_bits(),
                    settings::Limit::CallDepth => u64::from(l.get(*limit)),
                    settings::Limit::RealSize => u64::from(real.nodes),
                    settings::Limit::RealDepth => u64::from(real.depth),
                    settings::Limit::WorkDigits => real.step_bits.unsigned_abs(),
                    settings::Limit::WrittenDigits => real.number_bits,
                });
            }
            _ => {}
        }
    }
    w
}
