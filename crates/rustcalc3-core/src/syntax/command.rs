//! Command lines (spec §2.5.1, §3.9). Commands do not use the expression lexer.

use super::ast::{Command, NameArg};
use super::suggest::closest;
use crate::diag::{Diagnostic, Kind, Span};
use crate::settings::{self, FrontEndAction, FrontEndRequest, Setting, SettingInfo};
use crate::{Compare, Display, Exponent, Polar, UnitDisplay};

/// The commands the session carries out (spec §3.9). Others are passed to the caller.
pub(crate) const COMMANDS: &[&str] = &["vars", "funcs", "unset", "reset", "config", "set", "get"];

/// Names kept for later session commands: an *unknown command* error, never passed on.
const RESERVED: &[&str] = &["unit", "units"];

/// The *unknown command* error for `:name` at `span`, with a hint for a close name among the
/// session's commands and `others` (spec §6.1).
pub(crate) fn unknown(name: &str, span: Span, others: &[&str]) -> Diagnostic {
    let mut diag = Diagnostic::new(
        Kind::UnknownCommand,
        format!("unknown command `:{name}`"),
        span,
    );
    let folded = name.to_ascii_lowercase();
    if let Some(s) = closest(&folded, COMMANDS.iter().chain(others).copied()) {
        diag = diag.with_hint(format!("did you mean `:{s}`?"));
    }
    diag
}

/// The settings after `with`, which starts at `start` in `chars` (spec §2.5.3): `name value`
/// pairs separated by commas, up to a `//` comment or the end.
/// `front` are the settings a front end registered: they belong to the session's surroundings,
/// so `with` cannot change them either.
pub(crate) fn with_settings(
    chars: &[char],
    start: usize,
    front: &'static [SettingInfo],
) -> Result<Vec<Setting>, Diagnostic> {
    let line_end = (start..chars.len())
        .find(|&i| chars[i] == '/' && chars.get(i + 1) == Some(&'/'))
        .unwrap_or(chars.len());
    let mut settings = Vec::new();
    let mut group_start = start;
    loop {
        let group_end = (group_start..line_end)
            .find(|&i| chars[i] == ',')
            .unwrap_or(line_end);
        let mut args = Vec::new();
        let mut i = group_start;
        while i < group_end {
            if chars[i].is_whitespace() {
                i += 1;
                continue;
            }
            let s = i;
            while i < group_end && !chars[i].is_whitespace() {
                i += 1;
            }
            args.push(Arg {
                text: chars[s..i].iter().collect(),
                span: Span::new(s, i),
            });
        }
        let end = Span::new(group_end, group_end);
        let Some(name) = args.first() else {
            return Err(Diagnostic::new(
                Kind::InvalidArgument,
                "expected a setting, such as `precision 5`",
                end,
            ));
        };
        let session_only = settings::find(&name.text).filter(|info| info.session_only());
        if let Some(info) = session_only.or_else(|| settings::find_in(front, &name.text)) {
            return Err(Diagnostic::new(
                Kind::InvalidArgument,
                format!("`with` cannot change `{}`", info.name),
                name.span,
            )
            .with_hint(format!("`:set {}` changes it for the session", info.name)));
        }
        if let Command::Set(setting) = set(&args, end, "with", front, None)? {
            settings.push(setting);
        }
        if group_end == line_end {
            return Ok(settings);
        }
        group_start = group_end + 1;
    }
}

/// A whitespace-separated word of the command line, with its char span.
struct Arg {
    text: String,
    span: Span,
}

/// Parses a line whose first non-whitespace character is `:`. `front` are the settings that the
/// front end registered (spec §3.9).
pub(crate) fn parse(source: &str, front: &'static [SettingInfo]) -> Result<Command, Diagnostic> {
    let chars: Vec<char> = source.chars().collect();
    let colon = chars.iter().position(|&c| c == ':').unwrap_or(0);
    let name_end = chars[colon + 1..]
        .iter()
        .position(|c| !c.is_ascii_alphabetic())
        .map_or(chars.len(), |n| colon + 1 + n);
    let name: String = chars[colon + 1..name_end].iter().collect();
    let name_span = Span::new(colon, name_end);

    // The arguments run up to a `//` comment or the end of the line.
    let line_end = (name_end..chars.len())
        .find(|&i| chars[i] == '/' && chars.get(i + 1) == Some(&'/'))
        .unwrap_or(chars.len());
    let mut args = Vec::new();
    let mut i = name_end;
    while i < line_end {
        if chars[i].is_whitespace() {
            i += 1;
            continue;
        }
        let start = i;
        while i < line_end && !chars[i].is_whitespace() {
            i += 1;
        }
        args.push(Arg {
            text: chars[start..i].iter().collect(),
            span: Span::new(start, i),
        });
    }
    let end = Span::new(line_end, line_end);

    let folded = name.to_ascii_lowercase();
    let command = match folded.as_str() {
        "vars" => Command::Vars,
        "funcs" => Command::Funcs,
        "reset" => Command::Reset,
        "unset" => return unset(&args, end),
        "set" => return set(&args, end, ":set", front, Some((&chars, line_end))),
        "get" => return get(&args, front),
        "config" => return config(&args, end, front, (&chars, line_end)),
        _ if name.is_empty() || RESERVED.contains(&folded.as_str()) => {
            return Err(unknown(&name, name_span, &[]));
        }
        // Another command is for the program around the session (spec §3.9). Its argument is
        // the rest of the line, so it may hold spaces (spec §2.5.1).
        _ => {
            let start = (name_end..line_end)
                .find(|&i| !chars[i].is_whitespace())
                .unwrap_or(line_end);
            let stop = (start..line_end)
                .rev()
                .find(|&i| !chars[i].is_whitespace())
                .map_or(start, |i| i + 1);
            return Ok(Command::Other {
                name,
                name_span,
                argument: chars[start..stop].iter().collect(),
                argument_span: Span::new(start, stop),
            });
        }
    };
    no_more(&args, 0)?;
    Ok(command)
}

fn no_more(args: &[Arg], used: usize) -> Result<(), Diagnostic> {
    match args.get(used) {
        Some(extra) => Err(Diagnostic::new(
            Kind::InvalidArgument,
            format!("unexpected argument `{}`", extra.text),
            extra.span,
        )),
        None => Ok(()),
    }
}

fn is_ident(s: &str) -> bool {
    let mut chars = s.chars();
    chars
        .next()
        .is_some_and(|c| c == '_' || unicode_ident::is_xid_start(c))
        && chars.all(|c| c != '·' && unicode_ident::is_xid_continue(c))
}

fn unset(args: &[Arg], end: Span) -> Result<Command, Diagnostic> {
    if args.is_empty() {
        return Err(Diagnostic::new(
            Kind::InvalidArgument,
            "`:unset` needs at least one variable or function",
            end,
        ));
    }
    let mut names = Vec::new();
    for arg in args {
        let name = if let Some(n) = arg.text.strip_prefix('$').filter(|n| is_ident(n)) {
            NameArg::Variable(n.to_owned())
        } else if let Some(n) = arg.text.strip_prefix('#').filter(|n| is_ident(n)) {
            NameArg::Function(n.to_owned())
        } else {
            return Err(Diagnostic::new(
                Kind::InvalidArgument,
                format!("`{}` is not a variable or a function", arg.text),
                arg.span,
            ));
        };
        names.push((name, arg.span));
    }
    Ok(Command::Unset(names))
}

/// A setting whose value is one of a few words, or the words it takes. `short` is the
/// setting's short name.
fn word_setting(short: &str, word: &str) -> Result<Setting, &'static [&'static str]> {
    Ok(match (short, word) {
        ("format", "decimal") => Setting::Format(Display::Decimal),
        ("format", "fraction") => Setting::Format(Display::Fraction),
        ("format", _) => return Err(&["decimal", "fraction"]),
        ("exponent", "e") => Setting::Exponent(Exponent::E),
        ("exponent", "power") => Setting::Exponent(Exponent::Power),
        ("exponent", _) => return Err(&["e", "power"]),
        ("units", "written") => Setting::Units(UnitDisplay::Written),
        ("units", "best") => Setting::Units(UnitDisplay::Best),
        ("units", "base") => Setting::Units(UnitDisplay::Base),
        ("units", _) => return Err(&["written", "best", "base"]),
        ("compare", "tolerant") => Setting::Compare(Compare::Tolerant),
        ("compare", "strict") => Setting::Compare(Compare::Strict),
        ("compare", _) => return Err(&["tolerant", "strict"]),
        ("polar", "off") => Setting::Polar(Polar::Off),
        ("polar", "angle") => Setting::Polar(Polar::Angle),
        ("polar", "exp") => Setting::Polar(Polar::Exp),
        ("polar", _) => return Err(&["off", "angle", "exp"]),
        (_, "on" | "off") => {
            let on = word == "on";
            match short {
                "complex" => Setting::Complex(on),
                "timing" => Setting::Timing(on),
                _ => Setting::ShowInputs(on),
            }
        }
        _ => return Err(&["on", "off"]),
    })
}

/// A setting, of the session or of the front end.
enum Named {
    Session(&'static SettingInfo),
    Front(&'static SettingInfo),
}

/// The setting that `arg` names, full or short. A namespace or an unknown name is an error,
/// with a hint for a close name.
fn setting_named(arg: &Arg, front: &'static [SettingInfo]) -> Result<Named, Diagnostic> {
    if let Some(info) = settings::find(&arg.text) {
        return Ok(Named::Session(info));
    }
    if let Some(info) = settings::find_in(front, &arg.text) {
        return Ok(Named::Front(info));
    }
    let folded = arg.text.to_ascii_lowercase();
    if let Some(example) = settings::SETTINGS
        .iter()
        .chain(front)
        .find(|s| s.namespace() == folded)
    {
        return Err(Diagnostic::new(
            Kind::InvalidArgument,
            format!("`{folded}` is a group of settings, not one setting"),
            arg.span,
        )
        .with_hint(format!(
            "name one of them, such as `{}`; `:get {folded}` lists them",
            example.name
        )));
    }
    Err(unknown_setting(arg, front))
}

/// The *invalid argument* error for a name that is not a setting, with a hint for a close one.
fn unknown_setting(arg: &Arg, front: &'static [SettingInfo]) -> Diagnostic {
    let mut diag = Diagnostic::new(
        Kind::InvalidArgument,
        format!("unknown setting `{}`", arg.text),
        arg.span,
    );
    let folded = arg.text.to_ascii_lowercase();
    let all = || settings::SETTINGS.iter().chain(front);
    if let Some(close) = closest(&folded, all().flat_map(|s| [s.name, s.short()])) {
        let full = all()
            .find(|s| s.name == close || s.short() == close)
            .map_or(close, |s| s.name);
        diag = diag.with_hint(format!("did you mean `{full}`?"));
    }
    diag
}

/// The settings that `arg` names: one setting, or every setting of a namespace, by full name,
/// with whether they are the front end's.
fn names_of(
    arg: &Arg,
    front: &'static [SettingInfo],
) -> Result<(Vec<&'static str>, bool), Diagnostic> {
    match setting_named(arg, front) {
        Ok(Named::Session(info)) => return Ok((vec![info.name], false)),
        Ok(Named::Front(info)) => return Ok((vec![info.name], true)),
        Err(_) => {}
    }
    let folded = arg.text.to_ascii_lowercase();
    let group = |list: &'static [SettingInfo]| -> Vec<&'static str> {
        list.iter()
            .filter(|s| s.namespace() == folded)
            .map(|s| s.name)
            .collect()
    };
    let session = group(settings::SETTINGS);
    if !session.is_empty() {
        return Ok((session, false));
    }
    let own = group(front);
    if own.is_empty() {
        Err(unknown_setting(arg, front))
    } else {
        Ok((own, true))
    }
}

/// Every full name of the session's settings, in the order of `:config`.
fn all_names() -> Vec<&'static str> {
    settings::SETTINGS.iter().map(|s| s.name).collect()
}

/// The whole list: `:config`, and `:set` or `:get` alone.
fn whole_list() -> Command {
    Command::ShowSettings {
        names: all_names(),
        brief: true,
        all: true,
    }
}

/// `:get` and `:config get`: the whole list without a name; one setting, or a namespace.
fn get(args: &[Arg], front: &'static [SettingInfo]) -> Result<Command, Diagnostic> {
    let Some(name) = args.first() else {
        return Ok(whole_list());
    };
    let (names, own) = names_of(name, front)?;
    no_more(args, 1)?;
    if own {
        return Ok(Command::FrontEnd(FrontEndRequest {
            names,
            action: FrontEndAction::Get,
            span: name.span,
        }));
    }
    Ok(Command::ShowSettings {
        brief: names.len() > 1,
        names,
        all: false,
    })
}

/// `:config`, `:config get`, `:config set` and `:config reset` (spec §3.9). `line` is the
/// command line and where its arguments end, for the value of a front-end setting.
fn config(
    args: &[Arg],
    end: Span,
    front: &'static [SettingInfo],
    line: (&[char], usize),
) -> Result<Command, Diagnostic> {
    let Some(sub) = args.first() else {
        return Ok(whole_list());
    };
    match sub.text.to_ascii_lowercase().as_str() {
        "get" => get(&args[1..], front),
        "set" => set(&args[1..], end, ":config set", front, Some(line)),
        "reset" => match args.get(1) {
            None => {
                no_more(args, 1)?;
                Ok(Command::ResetSettings {
                    names: all_names(),
                    front: front.iter().map(|s| s.name).collect(),
                    span: sub.span,
                })
            }
            Some(name) => {
                let (names, own) = names_of(name, front)?;
                no_more(args, 2)?;
                if own {
                    return Ok(Command::FrontEnd(FrontEndRequest {
                        names,
                        action: FrontEndAction::Reset { all: false },
                        span: name.span,
                    }));
                }
                Ok(Command::ResetSettings {
                    names,
                    front: Vec::new(),
                    span: name.span,
                })
            }
        },
        other => {
            let mut diag = Diagnostic::new(
                Kind::InvalidArgument,
                format!("`:config` takes get, set or reset, got `{}`", sub.text),
                sub.span,
            );
            if let Some(close) = closest(other, ["get", "set", "reset"]) {
                diag = diag.with_hint(format!("did you mean `:config {close}`?"));
            }
            Err(diag)
        }
    }
}

/// The value of a front-end setting: the rest of the line from `start`, without surrounding
/// spaces, and without a pair of `"` around it, so that a value can keep spaces at its ends.
fn rest_of_line(chars: &[char], start: usize, line_end: usize) -> (String, Span) {
    let stop = (start..line_end)
        .rev()
        .find(|&i| !chars[i].is_whitespace())
        .map_or(start, |i| i + 1);
    let text: String = chars[start..stop].iter().collect();
    let text = match text.strip_prefix('"').and_then(|t| t.strip_suffix('"')) {
        Some(inner) => inner.to_owned(),
        None => text,
    };
    (text, Span::new(start, stop))
}

/// `text` without one pair of quotes around it: a word may be in quotes, as `:config` shows it
/// (`:set complex "on"`).
fn unquoted(text: &str) -> &str {
    text.strip_prefix('"')
        .and_then(|w| w.strip_suffix('"'))
        .unwrap_or(text)
}

/// The error for a value of `display.base` that is no base.
fn not_a_base(name: &str, value: &Arg) -> Diagnostic {
    Diagnostic::new(
        Kind::InvalidArgument,
        format!(
            "{name} must be `dec`, `hex`, `oct`, `bin` or a base in [2, 36], got `{}`",
            value.text
        ),
        value.span,
    )
}

/// `:set` and its arguments, `:config set`, or one setting after `with` (`by` names which, for
/// messages).
/// `line` is the command line and where its arguments end, for the value of a front-end
/// setting; `None` after `with`.
fn set(
    args: &[Arg],
    end: Span,
    by: &str,
    front: &'static [SettingInfo],
    line: Option<(&[char], usize)>,
) -> Result<Command, Diagnostic> {
    let Some(name_arg) = args.first() else {
        return Ok(whole_list());
    };
    let info = match setting_named(name_arg, front)? {
        Named::Session(info) => info,
        Named::Front(info) => {
            let Some(value) = args.get(1) else {
                return Err(Diagnostic::new(
                    Kind::InvalidArgument,
                    format!("`{by} {}` needs a value", info.name),
                    end,
                )
                .with_hint(format!(
                    "it takes {}; `:get {}` shows it",
                    info.values, info.name
                )));
            };
            let (chars, line_end) = line.unwrap_or((&[], 0));
            let (value, span) = rest_of_line(chars, value.span.start, line_end);
            return Ok(Command::FrontEnd(FrontEndRequest {
                names: vec![info.name],
                action: FrontEndAction::Set { value, span },
                span: name_arg.span,
            }));
        }
    };
    let name = info.name;
    let Some(value) = args.get(1) else {
        return Err(Diagnostic::new(
            Kind::InvalidArgument,
            format!("`{by} {name}` needs a value"),
            end,
        )
        .with_hint(format!("it takes {}; `:get {name}` shows it", info.values)));
    };
    let word = unquoted(&value.text).to_ascii_lowercase();
    let choice = |options: &[&str]| {
        let list = options
            .iter()
            .map(|o| format!("`{o}`"))
            .collect::<Vec<_>>()
            .join(", ");
        Diagnostic::new(
            Kind::InvalidArgument,
            format!("{name} must be one of {list}, got `{}`", value.text),
            value.span,
        )
    };
    let number = |(lo, hi): (u64, u64)| -> Result<u64, Diagnostic> {
        let out_of_range = || {
            Diagnostic::new(
                Kind::InvalidArgument,
                format!("{name} must be between {lo} and {hi}, got {}", value.text),
                value.span,
            )
        };
        // `_` separates digits, as in a number (spec §2.2): `1_000_000`.
        let Some(digits) = crate::text::without_separators(&value.text) else {
            return Err(Diagnostic::new(
                Kind::InvalidArgument,
                format!("{name} must be a whole number, got `{}`", value.text),
                value.span,
            ));
        };
        let n: u64 = digits.parse().map_err(|_| out_of_range())?;
        if (lo..=hi).contains(&n) {
            Ok(n)
        } else {
            Err(out_of_range())
        }
    };
    // The ranges fit the target types, so the conversions cannot fail.
    let narrow = |n: u64| u32::try_from(n).unwrap_or(u32::MAX);
    let setting = match info.short() {
        "format" | "exponent" | "polar" | "units" | "complex" | "compare" | "show_inputs"
        | "timing" => word_setting(info.short(), &word).map_err(choice)?,
        "precision" => {
            Setting::Precision(u16::try_from(number(settings::PRECISION)?).unwrap_or(u16::MAX))
        }
        "base" => match word.as_str() {
            "dec" => Setting::Base(10),
            "hex" => Setting::Base(16),
            "oct" => Setting::Base(8),
            "bin" => Setting::Base(2),
            w if w.starts_with(|c: char| c.is_ascii_digit()) => {
                Setting::Base(u8::try_from(number(settings::BASE)?).unwrap_or(10))
            }
            _ => return Err(not_a_base(name, value)),
        },
        "compare_digits" => Setting::CompareDigits(narrow(number(settings::COMPARE_DIGITS)?)),
        "seed" if word == "random" => Setting::Seed(None),
        "seed" => Setting::Seed(Some(number(settings::SEED)?)),
        _ => {
            let limit = settings::Limit::named(info.name)
                .unwrap_or_else(|| unreachable!("every other setting is a limit"));
            Setting::Limit(limit, narrow(number(limit.range())?))
        }
    };
    no_more(args, 2)?;
    Ok(Command::Set(setting))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(source: &str) -> Result<Command, Diagnostic> {
        super::parse(source, &[])
    }

    fn err(source: &str) -> (Kind, String, (usize, usize), Vec<String>) {
        let d = parse(source).unwrap_err();
        (d.kind, d.message, (d.span.start, d.span.end), d.hints)
    }

    #[test]
    fn simple_commands() {
        // Commands of the program are passed on, with the rest of the line.
        assert_eq!(
            parse("  :Load  my lib.calc  // functions"),
            Ok(Command::Other {
                name: "Load".into(),
                name_span: Span::new(2, 7),
                argument: "my lib.calc".into(),
                argument_span: Span::new(9, 20),
            })
        );
        assert_eq!(
            parse(":q"),
            Ok(Command::Other {
                name: "q".into(),
                name_span: Span::new(0, 2),
                argument: String::new(),
                argument_span: Span::new(2, 2),
            })
        );
        assert_eq!(parse(":VARS"), Ok(Command::Vars));
        assert_eq!(parse(":funcs"), Ok(Command::Funcs));
        assert_eq!(parse(":reset"), Ok(Command::Reset));
        let all = Command::ShowSettings {
            names: all_names(),
            brief: true,
            all: true,
        };
        assert_eq!(parse(":set"), Ok(all.clone()));
        assert_eq!(parse(":config"), Ok(all.clone()));
        assert_eq!(parse(":get"), Ok(all.clone()));
        assert_eq!(parse(":config get"), Ok(all));
    }

    #[test]
    fn unknown_commands() {
        let d = unknown("frobnicate", Span::new(0, 11), &[]);
        assert_eq!(
            (d.kind, d.message, d.hints),
            (
                Kind::UnknownCommand,
                "unknown command `:frobnicate`".into(),
                vec![]
            )
        );
        assert_eq!(
            unknown("sett", Span::new(0, 5), &[]).hints,
            ["did you mean `:set`?"]
        );
        assert_eq!(
            unknown("lod", Span::new(0, 4), &["load"]).hints,
            ["did you mean `:load`?"]
        );
        // reserved for user-defined units (spec §3.9)
        assert_eq!(err(":units").0, Kind::UnknownCommand);
        assert_eq!(err(":unit").0, Kind::UnknownCommand);
        assert_eq!(err(":").1, "unknown command `:`");
    }

    #[test]
    fn set_commands() {
        assert_eq!(
            parse(":set precision 4"),
            Ok(Command::Set(Setting::Precision(4)))
        );
        assert_eq!(
            parse(":set format FRACTION"),
            Ok(Command::Set(Setting::Format(Display::Fraction)))
        );
        assert_eq!(parse(":set base hex"), Ok(Command::Set(Setting::Base(16))));
        assert_eq!(parse(":set base 36"), Ok(Command::Set(Setting::Base(36))));
        assert_eq!(
            parse(":set units best"),
            Ok(Command::Set(Setting::Units(UnitDisplay::Best)))
        );
        assert_eq!(
            parse(":set compare strict"),
            Ok(Command::Set(Setting::Compare(Compare::Strict)))
        );
        assert_eq!(
            parse(":set exact_digits 100_000_000"),
            Ok(Command::Set(Setting::Limit(
                settings::Limit::ExactDigits,
                100_000_000
            )))
        );
        assert_eq!(
            parse(":set seed 0"),
            Ok(Command::Set(Setting::Seed(Some(0))))
        );
        assert_eq!(
            parse(":set seed random"),
            Ok(Command::Set(Setting::Seed(None)))
        );
        assert_eq!(
            parse(":set seed \"random\""),
            Ok(Command::Set(Setting::Seed(None)))
        );
        // A word may be in quotes, as `:config` shows it.
        assert_eq!(
            parse(":set complex \"on\""),
            Ok(Command::Set(Setting::Complex(true)))
        );
        assert_eq!(
            parse(":set base \"hex\""),
            Ok(Command::Set(Setting::Base(16)))
        );
        assert_eq!(
            parse(":set base x").map_err(|d| d.message),
            Err(
                "display.base must be `dec`, `hex`, `oct`, `bin` or a base in [2, 36], got `x`"
                    .to_owned()
            )
        );
        // Full names, and `:config set`.
        assert_eq!(
            parse(":set display.precision 4"),
            Ok(Command::Set(Setting::Precision(4)))
        );
        assert_eq!(
            parse(":config set Limits.Call_Depth 9"),
            Ok(Command::Set(Setting::Limit(settings::Limit::CallDepth, 9)))
        );
    }

    #[test]
    fn get_and_reset() {
        let one = |name: &'static str| Command::ShowSettings {
            names: vec![name],
            brief: false,
            all: false,
        };
        assert_eq!(parse(":get precision"), Ok(one("display.precision")));
        assert_eq!(parse(":config get session.seed"), Ok(one("session.seed")));
        // A namespace lists its settings.
        assert_eq!(
            parse(":get limits"),
            Ok(Command::ShowSettings {
                names: settings::Limit::ALL.map(settings::Limit::name).to_vec(),
                brief: true,
                all: false,
            })
        );
        assert_eq!(
            parse(":config reset precision"),
            Ok(Command::ResetSettings {
                names: vec!["display.precision"],
                front: Vec::new(),
                span: Span::new(14, 23),
            })
        );
        assert_eq!(
            parse(":config reset"),
            Ok(Command::ResetSettings {
                names: all_names(),
                front: Vec::new(),
                span: Span::new(8, 13),
            })
        );
        assert_eq!(err(":get nope").1, "unknown setting `nope`");
        assert_eq!(
            err(":get precison").3,
            ["did you mean `display.precision`?"]
        );
        assert_eq!(err(":config sett").3, ["did you mean `:config set`?"]);
        assert_eq!(err(":get precision 4").1, "unexpected argument `4`");
    }

    #[test]
    fn set_errors() {
        assert_eq!(
            err(":set precision 0"),
            (
                Kind::InvalidArgument,
                "display.precision must be between 1 and 1000, got 0".into(),
                (15, 16),
                vec![]
            )
        );
        assert_eq!(err(":set precision").2, (14, 14));
        assert_eq!(
            err(":set precison 4").3,
            ["did you mean `display.precision`?"]
        );
        // Old names are unknown, without a pointer to the new ones.
        assert_eq!(
            err(":set display fraction").1,
            "`display` is a group of settings, not one setting"
        );
        assert_eq!(err(":set max_depth 5").1, "unknown setting `max_depth`");
        assert_eq!(
            err(":set base 37").1,
            "display.base must be between 2 and 36, got 37"
        );
        assert_eq!(err(":set precision 4 5").1, "unexpected argument `5`");
        assert_eq!(
            err(":set call_depth 99999999999999999999999").0,
            Kind::InvalidArgument
        );
        assert_eq!(
            err(":set precision -1").1,
            "display.precision must be a whole number, got `-1`"
        );
        assert_eq!(
            err(":set format sometimes").1,
            "display.format must be one of `decimal`, `fraction`, got `sometimes`"
        );
        assert_eq!(err(":vars me").1, "unexpected argument `me`");
    }

    #[test]
    fn unset() {
        assert_eq!(
            parse(":unset $a #f"),
            Ok(Command::Unset(vec![
                (NameArg::Variable("a".into()), Span::new(7, 9)),
                (NameArg::Function("f".into()), Span::new(10, 12)),
            ]))
        );
        assert_eq!(err(":unset").0, Kind::InvalidArgument);
        assert_eq!(err(":unset a").1, "`a` is not a variable or a function");
    }
}
