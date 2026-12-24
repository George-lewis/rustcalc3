//! Timing statements (spec §5.12): the `timing` setting, `:time STATEMENT`, `--time` and the
//! `{elapsed}` prompt group. The session only keeps the setting; the time is measured here,
//! around the statement, and shown on stderr so that stdout never depends on it.

use rustcalc3_core::{Diagnostic, Kind, Outcome, Span};
use std::time::Duration;

/// The statement after `:time`, and the span of `:time` in `statement`, or `None` if
/// `statement` is not a `:time` command. The name is matched without regard to case, as every
/// command name is (spec §2.5.1).
pub(crate) fn split(statement: &str) -> Option<(&str, Span)> {
    let trimmed = statement.trim_start();
    let rest = trimmed.strip_prefix(':')?;
    let name_len = rest
        .find(|c: char| !c.is_ascii_alphabetic())
        .unwrap_or(rest.len());
    if !rest[..name_len].eq_ignore_ascii_case("time") {
        return None;
    }
    let colon = statement.chars().count() - trimmed.chars().count();
    Some((&rest[name_len..], Span::new(colon, colon + 1 + name_len)))
}

/// The error for `:time` without a statement after it.
pub(crate) fn needs_statement(span: Span) -> Diagnostic {
    Diagnostic::new(Kind::InvalidArgument, "`:time` needs a statement", span)
        .with_hint("write the statement after it, such as `:time 2000!`")
}

/// Whether the `timing` setting shows the time of a statement that gave `result`: an
/// expression or an assignment, whether it worked or not. Definitions, lists and commands are
/// not timed; `:time` times them. `:load` is not timed itself: the statements of its file are,
/// and its summary line gives the total.
pub(crate) fn counts(statement: &str, result: &Result<Outcome, Diagnostic>) -> bool {
    match result {
        Ok(Outcome::Value { .. }) => true,
        Ok(_) => false,
        Err(_) => !statement.trim_start().starts_with(':'),
    }
}

/// The units below a minute, and their sizes in nanoseconds.
const UNITS: [(&str, f64); 4] = [("ns", 1.0), ("µs", 1e3), ("ms", 1e6), ("s", 1e9)];

/// A duration in at most 3 significant digits, in the largest unit that keeps it at least 1:
/// `850 ns`, `12.3 µs`, `4.56 ms`, `1.2 s`; from a minute, in whole minutes and seconds:
/// `2 min 5 s`, and from an hour, `1 h 3 min`.
pub(crate) fn format(d: Duration) -> String {
    let nanos = d.as_nanos();
    let seconds = (nanos + 500_000_000) / 1_000_000_000;
    if seconds >= 3600 {
        let minutes = (nanos + 30_000_000_000) / 60_000_000_000;
        return match minutes % 60 {
            0 => format!("{} h", minutes / 60),
            m => format!("{} h {m} min", minutes / 60),
        };
    }
    // From 59.95 s, which would round to 60 s.
    if nanos >= 59_950_000_000 {
        return match seconds % 60 {
            0 => format!("{} min", seconds / 60),
            s => format!("{} min {s} s", seconds / 60),
        };
    }
    #[expect(clippy::cast_precision_loss, reason = "a duration under a minute")]
    let nanos = nanos as f64;
    // The largest unit in which the value, rounded to 3 digits, is at least 1.
    let (unit, scale) = UNITS
        .iter()
        .rev()
        .find(|(_, scale)| round3(nanos / scale) >= 1.0)
        .copied()
        .unwrap_or(UNITS[0]);
    let value = round3(nanos / scale);
    // A value that rounds up to 1000 belongs to the next unit, which the search above
    // already chose: 999.7 µs is 1 ms.
    let decimals = match value {
        v if v >= 100.0 => 0,
        v if v >= 10.0 => 1,
        _ => 2,
    };
    let text = format!("{value:.decimals$}");
    let text = if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.')
    } else {
        &text
    };
    format!("{text} {unit}")
}

/// `x` rounded to 3 significant digits.
fn round3(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    #[expect(clippy::cast_possible_truncation, reason = "a small power of ten")]
    let digits = 2 - x.log10().floor() as i32;
    let factor = 10f64.powi(digits);
    (x * factor).round() / factor
}

/// A minimum for `{elapsed:MIN}` (spec §5.10.1): a number and a unit, such as `500ms`, `2s`,
/// `1.5s`, `100us` or `100µs`, `1min`. Spaces between them are allowed.
pub(crate) fn parse_duration(text: &str) -> Option<Duration> {
    let text = text.trim();
    let split = text
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(text.len());
    let (number, unit) = text.split_at(split);
    let number: f64 = number.parse().ok()?;
    let scale = match unit.trim() {
        "ns" => 1e-9,
        "us" | "µs" => 1e-6,
        "ms" => 1e-3,
        "s" => 1.0,
        "min" => 60.0,
        "h" => 3600.0,
        _ => return None,
    };
    Duration::try_from_secs_f64(number * scale).ok()
}

/// `text` with each measured time replaced by `T`, for tests: `time: T`, and `in T` at the
/// end of a `loaded` line.
#[cfg(test)]
pub(crate) fn mask(text: &str) -> String {
    let mut out = String::new();
    for line in text.split_inclusive('\n') {
        let (body, end) = match line.strip_suffix('\n') {
            Some(body) => (body, "\n"),
            None => (line, ""),
        };
        let masked = if let Some(i) = body.find("time: ") {
            format!("{}time: T", &body[..i])
        } else if body.starts_with("loaded ")
            && let Some(i) = body.rfind(" in ")
        {
            format!("{} in T", &body[..i])
        } else {
            body.to_owned()
        };
        out.push_str(&masked);
        out.push_str(end);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_have_3_digits_and_a_unit() {
        let f = |nanos: u64| format(Duration::from_nanos(nanos));
        assert_eq!(f(0), "0 ns");
        assert_eq!(f(850), "850 ns");
        assert_eq!(f(1_000), "1 µs");
        assert_eq!(f(12_340), "12.3 µs");
        assert_eq!(f(999_700), "1 ms");
        assert_eq!(f(4_560_000), "4.56 ms");
        assert_eq!(f(4_500_000), "4.5 ms");
        assert_eq!(f(123_456_789), "123 ms");
        assert_eq!(f(1_200_000_000), "1.2 s");
        assert_eq!(f(59_940_000_000), "59.9 s");
        assert_eq!(f(59_960_000_000), "1 min");
        assert_eq!(f(3_599_600_000_000), "1 h");
        assert_eq!(f(125_000_000_000), "2 min 5 s");
        assert_eq!(f(3_780_000_000_000), "1 h 3 min");
    }

    #[test]
    fn time_commands_are_found() {
        assert_eq!(split(":time 2000!"), Some((" 2000!", Span::new(0, 5))));
        assert_eq!(split("  :TIME $a = 1"), Some((" $a = 1", Span::new(2, 7))));
        assert_eq!(split(":time"), Some(("", Span::new(0, 5))));
        assert_eq!(split(":time2+3"), Some(("2+3", Span::new(0, 5))));
        assert_eq!(split(":timing"), None);
        assert_eq!(split(":set timing on"), None);
        assert_eq!(split("time"), None);
    }

    #[test]
    fn minimums() {
        assert_eq!(parse_duration("500ms"), Some(Duration::from_millis(500)));
        assert_eq!(parse_duration("2s"), Some(Duration::from_secs(2)));
        assert_eq!(parse_duration("1.5 s"), Some(Duration::from_millis(1500)));
        assert_eq!(parse_duration("100us"), Some(Duration::from_micros(100)));
        assert_eq!(parse_duration("100µs"), Some(Duration::from_micros(100)));
        assert_eq!(parse_duration("1min"), Some(Duration::from_secs(60)));
        assert_eq!(parse_duration("0s"), Some(Duration::ZERO));
        assert_eq!(parse_duration("5"), None);
        assert_eq!(parse_duration("ms"), None);
        assert_eq!(parse_duration("2 days"), None);
    }
}
