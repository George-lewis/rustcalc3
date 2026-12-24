//! Evaluator and session tests for what the spec transcripts do not show.

use crate::text::{format_diagnostic, format_outcome};
use crate::{Config, Kind, Session, Summary};

fn session() -> Session {
    Session::new(Config {
        seed: Some(0),
        ..Config::default()
    })
}

/// Runs each statement; all but the last must succeed. Returns the last one's output.
fn run(s: &mut Session, statements: &[&str]) -> String {
    let (last, setup) = statements.split_last().unwrap();
    for statement in setup {
        s.execute(statement)
            .unwrap_or_else(|d| panic!("{statement}: {}", format_diagnostic(&d, statement)));
    }
    match s.execute(last) {
        Ok(outcome) => format_outcome(&outcome),
        Err(d) => format_diagnostic(&d, last),
    }
}

fn eval(statements: &[&str]) -> String {
    run(&mut session(), statements)
}

/// The value of the last statement, without the echo.
fn value(statements: &[&str]) -> String {
    let out = eval(statements);
    // The result line alone, without a `with:` line.
    out.split_once(" => ")
        .unwrap_or_else(|| panic!("no value: {out}"))
        .1
        .lines()
        .next()
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn ans_before_any_result() {
    let d = session().execute("$ans").unwrap_err();
    assert_eq!(d.kind, Kind::UnknownVariable);
    assert_eq!(d.hints, ["no result yet"]);
}

#[test]
fn ans_follows_expressions_and_assignments_only() {
    assert_eq!(value(&["5", "#f = 2", "$ans"]), "5");
    assert_eq!(value(&["5", "$x = 7", "$ans"]), "7");
    assert_eq!(value(&["5", "$", ":set precision 4", "$ans"]), "5");
    // A failed statement does not change it either.
    let mut s = session();
    assert!(run(&mut s, &["5", "1/0"]).starts_with("error: division by zero"));
    assert_eq!(run(&mut s, &["$ans"]), "[ $ans ] => 5");
}

#[test]
fn failed_statement_changes_nothing() {
    let mut s = session();
    run(&mut s, &["$x = 1", "$x = $x + 1/0"]);
    assert_eq!(run(&mut s, &["$"]), "[ $ans => 1 ]\n[ $x => 1 ]");
}

#[test]
fn if_and_or_are_lazy() {
    assert_eq!(value(&["if(1, 2, 1/0)"]), "2");
    assert_eq!(value(&["if(0, 1/0, 3)"]), "3");
    assert_eq!(value(&["and(0, 1/0)"]), "0");
    assert_eq!(value(&["or(1, 1/0)"]), "1");
    assert_eq!(value(&["and(2, 3)"]), "1");
    assert_eq!(value(&["or(0, 0)"]), "0");
    assert_eq!(value(&["not 0"]), "1");
    // A recursive function stops because the untaken branch is never evaluated.
    assert_eq!(
        value(&[
            "#fact $n = if($n <= 1, 1, $n × #fact($n - 1))",
            "#fact(20) == 2432902008176640000"
        ]),
        "1"
    );
}

#[test]
fn branch_decided_approximately_is_marked() {
    let out = session()
        .execute("if(sin(1)^2 + cos(1)^2 == 1, 1, 2)")
        .unwrap();
    match out {
        crate::Outcome::Value { value, note, .. } => {
            assert_eq!(value, "≈ 1");
            assert_eq!(note.as_deref(), Some("decided by comparing 100 digits"));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn user_function_arity() {
    let out = eval(&["#hyp $a $b = $a + $b", "#hyp 3"]);
    assert_eq!(
        out,
        "error: #hyp takes 2 arguments, got 1\n  #hyp 3\n  ^^^^^^\n  hint: write `#hyp(a, b)`"
    );
    let out = eval(&["#hyp $a $b = $a + $b", "#hyp(3)"]);
    assert_eq!(
        out,
        "error: #hyp takes 2 arguments, got 1\n  #hyp(3)\n  ^^^^^^^"
    );
    let out = eval(&["#two = 2", "#two 5"]);
    assert!(out.ends_with("hint: write `#two()`"), "{out}");
}

#[test]
fn unknown_names_suggest_close_ones() {
    let out = eval(&["$radius = 2", "$radus"]);
    assert!(out.ends_with("hint: did you mean `$radius`?"), "{out}");
    let out = eval(&["#area $r = $r", "#aera(1)"]);
    assert!(out.starts_with("error: unknown function `#aera`"), "{out}");
    assert!(out.ends_with("hint: did you mean `#area`?"), "{out}");
    // A builtin written as a user function.
    let out = eval(&["#foo = { $x = #randint(1, 10); $x }", "#foo"]);
    assert!(
        out.contains(
            "hint: `randint` is a builtin function: write it without `#`, as `randint(…)`"
        ),
        "{out}"
    );
    let out = eval(&["#pi"]);
    assert!(
        out.contains("hint: `pi` is a builtin constant: write it without `#`, as `pi`"),
        "{out}"
    );
}

#[test]
fn functions_are_late_bound() {
    assert_eq!(value(&["#g = $k × 2", "$k = 3", "#g"]), "6");
    assert_eq!(value(&["#g = #h + 1", "#h = 10", "#g"]), "11");
    // Redefining a function changes its callers.
    assert_eq!(value(&["#h = 1", "#g = #h + 1", "#h = 5", "#g"]), "6");
}

#[test]
fn parameters_hide_session_variables() {
    assert_eq!(value(&["$a = 100", "#p $a = $a + 1", "#p(1)"]), "2");
    assert_eq!(value(&["$a = 100", "#p $b = $a + $b", "#p(1)"]), "101");
}

#[test]
fn locals_are_not_kept() {
    let mut s = session();
    assert_eq!(
        run(&mut s, &["{ $s = 2; $s^2 }"]),
        "[ { $s = 2; $s² } ] => 4"
    );
    assert_eq!(run(&mut s, &["$"]), "[ $ans => 4 ]");
    assert_eq!(value(&["$t^2 where $t = 3"]), "9");
    // A later local sees an earlier one.
    assert_eq!(value(&["{ $a = 2; $b = $a + 1; $a × $b }"]), "6");
}

#[test]
fn recursion_limit_and_shortened_trace() {
    let out = eval(&["#f $n = #f($n + 1)", "#f(0)"]);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(
        lines[0],
        "error: recursion limit reached (256 calls deep, limits.call_depth)"
    );
    assert_eq!(lines[1], "  in #f: #f($n + 1)");
    assert_eq!(lines[3], "  called from #f: #f($n + 1)");
    // 256 calls and the input: the first 3 frames, a count, the last 3.
    assert_eq!(lines[7], "  … 251 more calls …");
    assert_eq!(lines[12], "  called from input: #f(0)");
    assert_eq!(lines[13], format!("{}^^^^^", " ".repeat(21)));
    assert_eq!(lines[14], "  hint: check that the recursion stops");
    assert_eq!(
        lines[15],
        "  hint: #f(0) with call_depth 520, or :set call_depth 520"
    );
    assert_eq!(lines.len(), 16);
}

#[test]
fn trace_points_at_each_call() {
    let out = eval(&[
        "#inner $x = 1/$x",
        "#outer $y = 2 + #inner($y - 1)",
        "#outer(1)",
    ]);
    assert_eq!(
        out,
        "error: division by zero
  in #inner: 1/$x
             ^^^^
  called from #outer: 2 + #inner($y - 1)
                          ^^^^^^^^^^^^^^
  called from input: #outer(1)
                     ^^^^^^^^^"
    );
}

#[test]
fn deep_recursion_does_not_use_the_native_stack() {
    let mut s = session();
    let out = run(
        &mut s,
        &[
            ":set call_depth 1_000_000",
            "#count $n = if($n == 0, 0, 1 + #count($n - 1))",
            "#count(999_999)",
        ],
    );
    assert_eq!(out, "[ #count(999999) ] => 999999");
    let out = run(&mut s, &["#count(1_000_000)"]);
    assert!(out.starts_with("error: recursion limit reached (1000000 calls deep"));
    // At the highest limit, raising it is not suggested.
    assert!(
        out.ends_with(
            "hint: check that the recursion stops\n  hint: limits.call_depth is at its highest (1000000)"
        ),
        "{out}"
    );
}

#[test]
fn deep_expression_does_not_use_the_native_stack() {
    // 256 levels of nesting (spec §2.6), each a call to a function.
    let source = format!("{}0{}", "#id(".repeat(255), ")".repeat(255));
    assert_eq!(value(&["#id $x = $x", &source]), "0");
}

#[test]
fn random_numbers_follow_the_seed() {
    let a = value(&["randi(1, 1000000)"]);
    let b = value(&["randi(1, 1000000)"]);
    assert_eq!(a, b);
    let mut s = session();
    let first = run(&mut s, &["randi(1, 1000000)"]);
    let second = run(&mut s, &["randi(1, 1000000)"]);
    assert_ne!(first, second);
    // `:set seed` restarts the sequence.
    assert_eq!(run(&mut s, &[":set seed 0", "randi(1, 1000000)"]), first);

    assert_eq!(value(&["randi(2.5, 3.5)"]), "3");
    assert_eq!(value(&["randf(2, 2)"]), "2");
    for _ in 0..20 {
        let x = value(&["randf(-1, 1)"]);
        let x: f64 = x.trim_start_matches("≈ ").parse().unwrap();
        assert!((-1.0..=1.0).contains(&x));
    }
    assert!(eval(&["randi(5, 1)"]).starts_with("error: randi needs a non-empty range, got [5, 1]"));
    assert!(eval(&["randi(1.2, 1.8)"]).starts_with("error: randi needs a non-empty range"));
    assert!(eval(&["randf(1, 0)"]).starts_with("error: randf needs a non-empty range"));
}

#[test]
fn bitwise_functions() {
    assert_eq!(value(&["band(12, 10)"]), "8");
    assert_eq!(value(&["bor(12, 10)"]), "14");
    assert_eq!(value(&["bxor(12, 10)"]), "6");
    assert_eq!(value(&["bnot 0"]), "-1");
    assert_eq!(value(&["band(-1, 255)"]), "255");
    assert_eq!(value(&["shl(1, 100) == 2^100"]), "1");
    assert_eq!(value(&["shr(-1, 5)"]), "-1");
    assert_eq!(value(&["shr(-16, 2)"]), "-4");
    assert_eq!(value(&["shr(5, 1000)"]), "0");
    assert_eq!(value(&["band(sqrt(4), 3)"]), "2");
    assert!(eval(&["band(1.5, 1)"]).starts_with("error: band needs integers, got 1.5"));
    assert!(eval(&["shl(1, -1)"]).starts_with("error: shl needs a non-negative shift"));
    assert!(eval(&["shl(1, 10^9)"]).starts_with(
        "error: the result would have about 301029996 digits, more than limits.exact_digits \
         allows (19728)"
    ));
}

#[test]
fn unset_is_all_or_nothing() {
    let mut s = session();
    let out = run(&mut s, &["$a = 1", "#f = 2", ":unset $a $nope"]);
    assert!(out.starts_with("error: unknown variable `$nope`"), "{out}");
    assert_eq!(run(&mut s, &["$a"]), "[ $a ] => 1");
    assert_eq!(run(&mut s, &[":unset $a #f"]), "Removed $a, #f");
    assert_eq!(run(&mut s, &["#"]), "No functions");
    assert_eq!(run(&mut s, &[":reset"]), "Reset");
    assert_eq!(run(&mut s, &["$"]), "No variables");
}

#[test]
fn settings_change_results() {
    let mut s = session();
    assert_eq!(run(&mut s, &[":set precision 4"]), "display.precision = 4");
    assert_eq!(run(&mut s, &["pi"]), "[ π ] => π ≈ 3.142");
    assert_eq!(
        run(&mut s, &[":set format fraction", "0.75"]),
        "[ 0.75 ] => 3/4"
    );
    // `_` separates digits, as in a number (spec §2.5.1).
    assert_eq!(
        run(&mut s, &[":set exact_digits 1_000_000"]),
        "limits.exact_digits = 1000000"
    );
    assert_eq!(
        run(&mut s, &[":set exact_digits 1_000_"])
            .lines()
            .next()
            .unwrap(),
        "error: limits.exact_digits must be a whole number, got `1_000_`"
    );
    assert_eq!(
        run(&mut s, &[":set exact_digits 300"]),
        "limits.exact_digits = 300"
    );
    // The error names the limit, and how far to raise it for this statement.
    assert!(run(&mut s, &["2^1024"]).starts_with(
        "error: the result would have about 309 digits, more than limits.exact_digits allows \
         (300)"
    ));
    let d = s.execute("2^1024 // big").unwrap_err();
    assert_eq!(
        d.hints,
        ["2^1024 with exact_digits 310, or :set exact_digits 310"]
    );
    // A statement with `with` already, or a long one, gets the setting alone.
    let d = s.execute("2^1024 with precision 5").unwrap_err();
    assert_eq!(
        d.hints,
        [":set exact_digits 310, or `with exact_digits 310` for one statement"]
    );
    // Past the top of the range, raising it is no help.
    let d = s.execute("10^10^9").unwrap_err();
    assert_eq!(
        d.hints,
        ["that is more than limits.exact_digits can be set to (100000000)"]
    );
}

#[test]
fn strict_mode_refuses_close_decisions() {
    let mut s = session();
    let d = run(&mut s, &[":set compare strict", "sin(1)^2 + cos(1)^2 == 1"]);
    assert!(d.starts_with("error: cannot decide"), "{d}");
    assert!(d.ends_with(
        "hint: :set compare tolerant, or with compare tolerant, to accept an approximate decision"
    ));
}

#[test]
fn interrupt_cancels_the_running_statement() {
    let mut s = session();
    run(
        &mut s,
        &["$x = 1", "#f $n = if($n == 0, 0, #f($n - 1) + #f($n - 1))"],
    );
    let interrupter = s.interrupter();
    let started = std::time::Instant::now();
    let timer = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(100));
        interrupter.interrupt();
    });
    let d = s.execute("$x = #f(22)").unwrap_err();
    timer.join().unwrap();
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
    assert_eq!(d.kind, Kind::Interrupted);
    assert_eq!(
        format_diagnostic(&d, "$x = #f(22)"),
        "error: interrupted\n  $x = #f(22)\n  ^^^^^^^^^^^"
    );
    // The session is unchanged, and the next statement runs normally.
    assert_eq!(run(&mut s, &["$x"]), "[ $x ] => 1");
    assert_eq!(run(&mut s, &["#f(3)"]), "[ #f(3) ] => 0");
}

/// `exponent`: how decimal scientific notation is written (spec §3.2.1, §3.9).
#[test]
fn exponent_setting() {
    let mut s = session();
    assert_eq!(run(&mut s, &["1.5e-7"]), "[ 1.5e-7 ] => 1.5e-7");
    assert_eq!(
        run(&mut s, &[":set exponent power"]),
        "display.exponent = \"power\""
    );
    // The echo shows the input as written; the result follows the setting.
    assert_eq!(run(&mut s, &["1.5e-7"]), "[ 1.5e-7 ] => 1.5×10⁻⁷");
    assert_eq!(run(&mut s, &["2^100"]), "[ 2¹⁰⁰ ] => ≈ 1.2676506×10³⁰");
    assert_eq!(run(&mut s, &["2e20 m"]), "[ 2e20 m ] => 2×10²⁰ m");
    // Fixed notation is not changed.
    assert_eq!(run(&mut s, &["1/8"]), "[ 1 ÷ 8 ] => 0.125");
    assert_eq!(
        run(&mut s, &["2^100 with exponent e"]),
        "[ 2¹⁰⁰ ] => ≈ 1.2676506e30\n  with: display.exponent e"
    );
    // `{ans}` follows it too.
    s.execute("2^1000").unwrap();
    assert_eq!(s.summary(10).ans.unwrap(), "1.07×10³⁰¹");
    assert_eq!(
        run(&mut s, &[":set exponent x"]).lines().next().unwrap(),
        "error: display.exponent must be one of `e`, `power`, got `x`"
    );
}

/// `$ans` in a limited width, for `{ans}` in a prompt (spec §5.10).
#[test]
fn summary_for_a_prompt() {
    let mut s = Session::new(Config::default());
    assert_eq!(
        s.summary(5),
        Summary {
            ans: None,
            variables: 0,
            functions: 0
        }
    );
    let within = |s: &mut Session, statement: &str, width: usize| {
        s.execute(statement).unwrap();
        s.summary(width).ans.unwrap()
    };
    // Rounded to fewer digits until it fits; never cut while a digit fits.
    assert_eq!(within(&mut s, "2/3", 12), "0.6666666667");
    assert_eq!(within(&mut s, "2/3", 8), "0.666667");
    assert_eq!(within(&mut s, "2/3", 5), "0.667");
    assert_eq!(within(&mut s, "-2/3", 5), "-0.67");
    assert_eq!(within(&mut s, "14", 5), "14");
    assert_eq!(within(&mut s, "2^1000", 12), "1.071509e301");
    assert_eq!(within(&mut s, "2^1000", 5), "1e301");
    // Scientific notation when the usual notation cannot get short enough.
    assert_eq!(within(&mut s, "123456", 5), "1.2e5");
    assert_eq!(within(&mut s, "0.000123456", 5), "1e-4");
    // The width limits the number; the units are always shown in full.
    assert_eq!(within(&mut s, "3 pi cm^2", 12), "9.424777961 cm²");
    assert_eq!(within(&mut s, "3 pi cm^2", 5), "9.425 cm²");
    assert_eq!(within(&mut s, "3 pi cm^2", 1), "9 cm²");
    assert_eq!(within(&mut s, "3.6 km/h", 5), "3.6 km/h");
    assert_eq!(within(&mut s, "9.81 m/s^2", 3), "9.8 m/s²");
    assert_eq!(within(&mut s, "100 degC", 5), "100 °C");
    assert_eq!(within(&mut s, "0.000123456 m", 8), "1.235e-4 m");
    assert_eq!(within(&mut s, "(2^1000) km/h", 5), "1e301 km/h");
    // The exponent is never dropped: one digit and the exponent, even if wider.
    assert_eq!(within(&mut s, "(2^1000) m", 4), "1e301 m");
    assert_eq!(within(&mut s, "2^1000", 4), "1e301");
    // The examples of spec §5.10.1, at width 8.
    assert_eq!(within(&mut s, "2^1000", 8), "1.07e301");
    assert_eq!(within(&mut s, "123456", 8), "123456");
    assert_eq!(within(&mut s, "3 * pi cm^2", 8), "9.424778 cm²");
    assert_eq!(within(&mut s, "(2^1000) km/h", 8), "1.07e301 km/h");
    assert_eq!(within(&mut s, "2/3", 4), "0.67");
    assert_eq!(within(&mut s, "123456", 4), "1e5");
    assert_eq!(within(&mut s, "3 * pi cm^2", 4), "9.42 cm²");
    assert_eq!(within(&mut s, "(2^1000) km/h", 4), "1e301 km/h");
    // 0 means no limit.
    assert_eq!(within(&mut s, "2/3", 0), "0.6666666667");
    // A fraction that fits is kept; one that does not is rounded.
    s.execute(":set format fraction").unwrap();
    assert_eq!(within(&mut s, "2/3", 5), "2/3");
    assert_eq!(within(&mut s, "1/7 + 1/11", 5), "18/77");
    assert_eq!(within(&mut s, "1/7 + 1/111", 5), "0.152");
    // Another base: cut, since rounding would change the base.
    s.execute(":set format decimal").unwrap();
    s.execute(":set base hex").unwrap();
    // The base prefix is always shown, and does not count.
    assert_eq!(within(&mut s, "255", 2), "0xff");
    // Rounded in that base, then in scientific notation with a power of the base.
    assert_eq!(within(&mut s, "2^64", 8), "0x1×16¹⁶");
    assert_eq!(within(&mut s, "3 * 2^64", 8), "0x3×16¹⁶");
    assert_eq!(within(&mut s, "2^64 + 2^60", 8), "16'1.1×16¹⁶");
    assert_eq!(within(&mut s, "2^64", 17), "0x10000000000000000");
    assert_eq!(within(&mut s, "1/3", 4), "16'0.55");
    assert_eq!(within(&mut s, "2^64 + 2^60", 4), "0x1×16¹⁶");
    assert_eq!(within(&mut s, "1/3", 8), "16'0.555555");
    assert_eq!(within(&mut s, "-1/3", 5), "-16'0.55");
    assert_eq!(within(&mut s, "1/4096", 3), "0x1×16⁻³");
    assert_eq!(within(&mut s, "2^64", 1), "0x1×16¹⁶");
    // Counts leave out $ans.
    s.execute("$x = 1").unwrap();
    s.execute("#f $y = $y").unwrap();
    let summary = s.summary(5);
    assert_eq!((summary.variables, summary.functions), (1, 1));
}

/// `_` and `_N`: earlier results, counted back from the last (spec §3.5).
#[test]
fn earlier_results() {
    assert_eq!(value(&["6 * 7", "_"]), "42");
    assert_eq!(value(&["6 * 7", "_1 + 1"]), "43");
    assert_eq!(value(&["1", "2", "3", "_3 * 10 + _2"]), "12");
    // Assignments are results; definitions, commands and failed statements are not.
    let mut s = session();
    for statement in ["$a = 5", "#f $x = $x", ":vars", "1/0", "7"] {
        let _ = s.execute(statement);
    }
    assert_eq!(run(&mut s, &["_2"]), "[ _2 ] => 5");
    // The value is kept, not its text: more digits are there later.
    let mut s = session();
    run(&mut s, &["sin 1", "1"]);
    let out = run(&mut s, &[":set precision 30", "_2"]);
    assert!(
        out.ends_with("[ _2 ] => ≈ 0.84147098480789650665250232163"),
        "{out}"
    );
    // Errors say how far back results go.
    let out = eval(&["_"]);
    assert!(out.starts_with("error: no result `_`"), "{out}");
    assert!(out.contains("hint: no result yet"), "{out}");
    let out = eval(&["1", "2", "_5"]);
    assert!(
        out.contains("hint: there are only 2 results so far"),
        "{out}"
    );
    let out = eval(&["1", "_0"]);
    assert!(
        out.contains("hint: `_1`, or `_`, is the last result"),
        "{out}"
    );
    // :reset forgets them; `_foo` is still an ordinary word.
    assert!(eval(&["1", ":reset", "_"]).contains("no result yet"));
    assert!(eval(&["_foo"]).starts_with("error: unknown name `_foo`"));
}

/// Only the last `MAX_RESULTS` results are kept.
#[test]
fn earlier_results_are_capped() {
    let mut s = session();
    for i in 1..=super::MAX_RESULTS + 5 {
        s.execute(&i.to_string()).unwrap();
    }
    let n = super::MAX_RESULTS;
    assert_eq!(run(&mut s, &[&format!("_{n}")]), format!("[ _{n} ] => 6"));
    let out = run(&mut s, &[&format!("_{}", n + 2)]);
    assert!(out.contains("only the last 1000 results are kept"), "{out}");
}

/// `@N`: the result of statement N. Every statement but an empty one takes a number (spec §3.5).
#[test]
fn statement_results() {
    let mut s = session();
    assert_eq!(s.next_statement(), 1);
    for statement in [
        "6 * 7",
        "",
        "// a comment",
        "1/0",
        "$r = 2",
        "#f $x = $x",
        ":vars",
    ] {
        let _ = s.execute(statement);
    }
    assert_eq!(s.next_statement(), 6);
    assert_eq!(run(&mut s, &["@1 + @3"]), "[ @1 + @3 ] => 44");
    assert_eq!(run(&mut s, &["@6 * 2"]), "[ @6 × 2 ] => 88");
    let hint = |s: &mut Session, input: &str| {
        let out = run(s, &[input]);
        out.lines()
            .find_map(|l| l.trim().strip_prefix("hint: "))
            .unwrap_or_else(|| panic!("no hint: {out}"))
            .to_owned()
    };
    assert_eq!(hint(&mut s, "@2"), "statement 2 has no result");
    assert_eq!(hint(&mut s, "@4"), "statement 4 has no result");
    assert_eq!(hint(&mut s, "@0"), "statements are numbered from 1");
    assert_eq!(hint(&mut s, "@11"), "this is statement 11");
    assert_eq!(hint(&mut s, "@99"), "this is statement 12");
    // The value is kept, not its text.
    run(&mut s, &["sin 1"]);
    let out = run(&mut s, &[":set precision 30", "@13"]);
    assert!(
        out.ends_with("[ @13 ] => ≈ 0.84147098480789650665250232163"),
        "{out}"
    );
    run(&mut s, &[":reset"]);
    assert_eq!(hint(&mut s, "@1"), "`:reset` at statement 16 forgot it");
    assert!(eval(&["@x"]).contains("`@x` is not a statement number"));
}

/// `timing` (spec §5.12): a session setting that the program reads; `with` cannot change it.
/// `:config`, `:get` and `:config reset` (spec §3.9): values, defaults and where each value
/// came from.
#[test]
fn config_command() {
    let mut s = Session::new(Config::default());
    s.set_source(crate::Source::File {
        name: "rc".into(),
        line: 3,
    });
    s.execute(":set precision 4").unwrap();
    s.set_source(crate::Source::Option);
    s.execute(":config set display.base hex").unwrap();
    s.set_source(crate::Source::Session);
    s.execute(":set units written").unwrap();
    let listing = run(&mut s, &[":config"]);
    let lines: Vec<&str> = listing.lines().collect();
    assert_eq!(
        lines[0],
        "display.precision      = 4           (default 10, from rc:3)"
    );
    assert_eq!(lines[1], "display.format         = \"decimal\"");
    assert_eq!(
        lines[4],
        "display.base           = \"hex\"       (default \"dec\", from option)"
    );
    // Set to the value it had: where, but no default.
    assert_eq!(
        lines[5],
        "display.units          = \"written\"   (from session)"
    );
    assert_eq!(lines.len(), crate::SETTINGS.len());
    // One setting: what it does, and the default even when unchanged.
    assert_eq!(
        run(&mut s, &[":get precision"]),
        "display.precision = 4 (default 10, from rc:3)\n  significant digits in results; [1, 1000]"
    );
    assert_eq!(
        run(&mut s, &[":config get compare"]),
        "compute.compare = \"tolerant\" (the default)\n  \
         what happens when a comparison cannot be decided; \"tolerant\" or \"strict\""
    );
    // A namespace lists its settings.
    assert_eq!(
        run(&mut s, &[":get limits"]),
        "limits.exact_digits   = 19728\n\
         limits.call_depth     = 256\n\
         limits.real_size      = 100000\n\
         limits.real_depth     = 10000\n\
         limits.work_digits    = 78913\n\
         limits.written_digits = 5050446"
    );
    // Reset one, then all; the source goes with the value.
    assert_eq!(
        run(&mut s, &[":config reset precision"]),
        "display.precision = 10"
    );
    assert_eq!(
        run(&mut s, &[":get precision"]).lines().next().unwrap(),
        "display.precision = 10 (the default)"
    );
    assert_eq!(
        run(&mut s, &[":config reset"]),
        "Every setting is back to its default"
    );
    assert!(!run(&mut s, &[":config"]).contains("from"));
    // A seed set and reset: random again.
    s.execute(":set seed 5").unwrap();
    let a = run(&mut s, &["randi(1, 1000000)"]);
    s.execute(":set seed 5").unwrap();
    assert_eq!(run(&mut s, &["randi(1, 1000000)"]), a);
    assert_eq!(
        run(&mut s, &[":config reset seed"]),
        "session.seed = \"random\""
    );
    // `with` changes no source.
    run(&mut s, &["pi with precision 3"]);
    assert!(!run(&mut s, &[":config"]).contains("from"));
    // `random` is a value that can be set.
    s.execute(":set seed 5").unwrap();
    assert_eq!(
        run(&mut s, &[":set seed random"]),
        "session.seed = \"random\""
    );
    assert_eq!(
        run(&mut s, &[":get seed"]).lines().next(),
        Some("session.seed = \"random\" (the default, from session)")
    );
}

#[test]
fn timing_setting() {
    let mut s = Session::new(Config::default());
    assert!(!s.config().timing);
    assert_eq!(run(&mut s, &[":set timing on"]), "session.timing = \"on\"");
    assert!(s.config().timing);
    assert_eq!(
        run(&mut s, &[":set TIMING off"]),
        "session.timing = \"off\""
    );
    assert!(!s.config().timing);
    // Set back to its default, it still says where it was set.
    let listing = run(&mut s, &[":set"]);
    let last = listing.lines().last().unwrap();
    assert!(
        last.starts_with("session.timing         = \"off\" "),
        "{last}"
    );
    assert!(last.ends_with("(from session)"), "{last}");
    assert_eq!(
        run(&mut s, &[":set timing maybe"]).lines().next().unwrap(),
        "error: session.timing must be one of `on`, `off`, got `maybe`"
    );
    assert_eq!(
        run(&mut s, &["1 with timing on"]).lines().next().unwrap(),
        "error: `with` cannot change `session.timing`"
    );
}

/// `show_inputs`: the values a result read from the session, in brief (spec §5.6).
#[test]
fn show_inputs() {
    // Off by default.
    assert_eq!(eval(&["$r = 2", "$r + 1"]), "[ $r + 1 ] => 3");
    let mut s = session();
    let out = run(
        &mut s,
        &[":set show_inputs on", "$r = 2", "pi * $r^2 + $r + _"],
    );
    assert_eq!(
        out,
        "[ π × $r² + $r + _ ] => ≈ 16.56637061\n  inputs: $r = 2, _ = 2"
    );
    // Exact forms when short; `≈` for approximate values; @N too.
    let out = run(&mut s, &["sqrt 8", "1/3", "$p = pi", "_ + _2 + $p + @4"]);
    assert!(
        out.ends_with("inputs: _ = π, _2 ≈ 0.3333333333, $p = π, @4 = 2√2"),
        "{out}"
    );
    // One name alone, its own value: no inputs. Nor for block locals and reads in functions.
    assert_eq!(run(&mut s, &["$r"]), "[ $r ] => 2");
    assert_eq!(run(&mut s, &["$y = ($r)"]), "[ $y = ($r) ] => 2");
    let out = run(&mut s, &["#f $x = $x + $r", "{ $a = 3; #f($a) }"]);
    assert_eq!(out, "[ { $a = 3; #f($a) } ] => 5");
    // Long values are cut.
    let out = run(&mut s, &["$big = 2^100", "$big + 0"]);
    assert!(out.ends_with("inputs: $big ≈ 1.2676506e30"), "{out}");
    assert_eq!(
        run(&mut s, &[":set show_inputs off", "$r + 1"]),
        "[ $r + 1 ] => 3"
    );
    assert_eq!(
        run(&mut s, &[":set show_inputs"]).lines().next().unwrap(),
        "error: `:set session.show_inputs` needs a value"
    );
}

/// `with`: settings for one statement (spec §2.5.3).
#[test]
fn statement_settings() {
    let mut s = session();
    assert_eq!(
        run(&mut s, &["pi with precision 5"]),
        "[ π ] => π ≈ 3.1416\n  with: display.precision 5"
    );
    // Afterwards the session's settings hold again, also after a failure.
    assert_eq!(run(&mut s, &["pi"]), "[ π ] => π ≈ 3.141592654");
    assert!(run(&mut s, &["1/0 with precision 3"]).starts_with("error: division by zero"));
    assert_eq!(
        run(&mut s, &[":set precision"]).lines().next(),
        Some("error: `:set display.precision` needs a value")
    );
    assert_eq!(run(&mut s, &["sqrt 2"]), "[ √(2) ] => √2 ≈ 1.414213562");
    // Several settings; names and values in any case; a comment; shown as `:set` lists them.
    assert_eq!(
        run(
            &mut s,
            &["2/3 + 1/7 with FORMAT Fraction, precision 3 // note"]
        ),
        "[ 2 ÷ 3 + 1 ÷ 7 ] => 17/21\n  with: display.format fraction"
    );
    assert_eq!(
        run(&mut s, &["255 with base 16"]),
        "[ 255 ] => 0xff\n  with: display.base hex"
    );
    // The value is kept: only this statement is shown with fewer digits.
    run(&mut s, &["$x = pi with precision 3"]);
    assert_eq!(run(&mut s, &["$x"]), "[ $x ] => π ≈ 3.141592654");
    // After `where`, a block, or `to`.
    assert_eq!(
        run(&mut s, &["{ $a = 2; $a * pi } with precision 3"]),
        "[ { $a = 2; $a × π } ] => 2π ≈ 6.28\n  with: display.precision 3"
    );
    assert_eq!(
        run(&mut s, &["pi * $a where $a = 1 with precision 2"]),
        "[ π × $a where $a = 1 ] => π ≈ 3.1\n  with: display.precision 2"
    );
    // Errors.
    let first = |s: &mut Session, input: &str| run(s, &[input]).lines().next().unwrap().to_owned();
    assert_eq!(
        first(&mut s, "pi with seed 3"),
        "error: `with` cannot change `session.seed`"
    );
    assert_eq!(
        first(&mut s, "pi with precison 5"),
        "error: unknown setting `precison`"
    );
    assert_eq!(
        first(&mut s, "pi with precision 0"),
        "error: display.precision must be between 1 and 1000, got 0"
    );
    assert_eq!(
        first(&mut s, "pi with precision 5,"),
        "error: expected a setting, such as `precision 5`"
    );
    assert_eq!(
        first(&mut s, "with precision 5"),
        "error: `with` must follow an expression"
    );
    assert_eq!(
        first(&mut s, "#f $x = $x with precision 3"),
        "error: `with` applies only to an expression or an assignment"
    );
    let out = run(&mut s, &["(pi with precision 5) + 1"]);
    assert!(
        out.contains("hint: `with` and its settings go at the end"),
        "{out}"
    );
}

/// Complex numbers (spec §3.10).
#[test]
fn complex_arithmetic() {
    assert_eq!(value(&["(1 + 2i) * (3 - i)"]), "5 + 5i");
    assert_eq!(value(&["(1 + 2i) / (3 - i)"]), "0.1 + 0.7i");
    assert_eq!(value(&["(2 + 3i) - (2 + i)"]), "2i");
    assert_eq!(value(&["-i"]), "-i");
    // An imaginary part of exactly 0 gives a real number.
    assert_eq!(value(&["i^2"]), "-1");
    assert_eq!(value(&["(1 + i)^8"]), "16");
    assert_eq!(value(&["i^-1"]), "-i");
    assert_eq!(value(&["(1 + i) * (1 - i) + 1"]), "3");
    assert_eq!(value(&["i * pi"]), "π i ≈ 3.141592654i");
    assert_eq!(value(&["3/4 i"]), "0.75i");
    assert_eq!(value(&["3/4 i with format fraction"]), "3/4 i");
    assert_eq!(value(&["1e-20 i"]), "1e-20 i");
    assert_eq!(value(&["i == i"]), "1");
    assert_eq!(value(&["1 + i != 1 - i"]), "1");
    assert_eq!(value(&["2 == 2 + 0 i"]), "1");
    let order = eval(&["i > 0"]);
    assert!(
        order.starts_with("error: complex numbers have no order"),
        "{order}"
    );
    for (statement, message) in [
        (
            "floor(1 + i)",
            "error: floor needs a real argument, got 1 + i",
        ),
        ("i % 2", "error: % needs a real argument, got i"),
        ("max(1, i)", "error: max needs a real argument, got i"),
        (
            "if(i, 1, 2)",
            "error: a condition needs a real argument, got i",
        ),
        ("cbrt i", "error: cbrt needs a real argument, got i"),
        ("arg 0", "error: arg needs a value other than 0"),
        ("atan i", "error: atan is undefined at i and -i"),
    ] {
        let out = eval(&[statement]);
        assert_eq!(out.lines().next().unwrap(), message, "{statement}");
    }
}

#[test]
fn complex_functions() {
    assert_eq!(value(&["abs(3 + 4i)"]), "5");
    assert_eq!(value(&["arg(-1)"]), "π ≈ 3.141592654");
    assert_eq!(value(&["arg(-i)"]), "-π/2 ≈ -1.570796327");
    assert_eq!(value(&["re i"]), "0");
    assert_eq!(value(&["im 5"]), "0");
    assert_eq!(value(&["im(3 - 4i)"]), "-4");
    assert_eq!(value(&["sqrt(3 + 4i)"]), "2 + i");
    assert_eq!(value(&["sqrt(3 - 4i)"]), "2 - i");
    assert_eq!(value(&["sqrt(-3 + 4i)"]), "1 + 2i");
    assert_eq!(value(&["(3 + 4i)^0.5"]), "2 + i");
    assert_eq!(value(&["e^(i pi)"]), "-1");
    assert_eq!(value(&["exp(i pi / 2)"]), "i");
    assert_eq!(value(&["ln i"]), "π/2 i ≈ 1.570796327i");
    assert_eq!(value(&["i^i"]), "≈ 0.2078795764");
    assert_eq!(value(&["0^(1 + i)"]), "0");
    assert_eq!(value(&["sin i"]), "≈ 1.175201194i");
    assert_eq!(value(&["cos i"]), "≈ 1.543080635");
    assert_eq!(value(&["sinh(i pi / 2)"]), "i");
    assert_eq!(value(&["cosh(i pi)"]), "-1");
    assert_eq!(value(&["sin(asin(2 + i))"]), "≈ 2 + i");
}

#[test]
fn complex_mode() {
    let mut s = session();
    let off = run(&mut s, &["ln(-1)"]);
    assert!(
        off.ends_with("hint: :set complex on, or with complex on, for a complex result"),
        "{off}"
    );
    // log 0 has no complex value either.
    assert!(!run(&mut s, &["ln 0 with complex on"]).contains("hint"));
    assert_eq!(
        run(&mut s, &[":set complex on"]),
        "compute.complex = \"on\""
    );
    assert_eq!(
        run(&mut s, &["sqrt(-2)"]),
        "[ √(-2) ] => √2 i ≈ 1.414213562i"
    );
    assert_eq!(run(&mut s, &["ln(-1)"]), "[ ln(-1) ] => π i ≈ 3.141592654i");
    assert_eq!(
        run(&mut s, &["log(-100)"]).split(" => ").nth(1).unwrap(),
        "≈ 2 + 1.364376354i"
    );
    assert_eq!(run(&mut s, &["(-4)^1.5"]), "[ (-4)^1.5 ] => -8i");
    assert_eq!(run(&mut s, &["cbrt(-8)"]), "[ cbrt(-8) ] => -2");
    assert_eq!(run(&mut s, &["acos 2"]), "[ acos(2) ] => ≈ 1.316957897i");
    assert_eq!(
        run(&mut s, &[":set"])
            .lines()
            .filter(|l| l.starts_with("compute.complex"))
            .count(),
        1
    );
}

#[test]
fn complex_display() {
    let mut s = session();
    assert_eq!(
        run(&mut s, &[":set polar angle"]),
        "display.polar = \"angle\""
    );
    assert_eq!(value_in(&mut s, "-1 - i"), "√2∠-135° ≈ 1.414213562∠-135°");
    assert_eq!(value_in(&mut s, "2i"), "2∠90°");
    // Real numbers are not changed.
    assert_eq!(value_in(&mut s, "-2"), "-2");
    assert_eq!(value_in(&mut s, "(3 + 4i) ohm"), "≈ (5∠53.13010235°) Ω");
    run(&mut s, &[":set polar exp"]);
    assert_eq!(value_in(&mut s, "i"), "e^(π/2 i) ≈ e^(1.570796327i)");
    assert_eq!(value_in(&mut s, "-2"), "-2");
    run(&mut s, &[":set polar off"]);
    // Units: parentheses around more than one piece; the best unit by size.
    assert_eq!(value_in(&mut s, "2i m"), "2i m");
    assert_eq!(value_in(&mut s, "(3000 + 4000i) m to best"), "(3 + 4i) km");
    assert_eq!(value_in(&mut s, "re((3 + 4i) ohm)"), "3 Ω");
    assert_eq!(value_in(&mut s, "conj((3 + 4i) ohm)"), "(3 - 4i) Ω");
    assert_eq!(value_in(&mut s, "arg((1 + i) m)"), "π/4 ≈ 0.7853981634");
    let temperature = run(&mut s, &["(1 + i) K to degC"]);
    assert!(
        temperature.starts_with("error: a temperature cannot be complex"),
        "{temperature}"
    );
    // Other bases: each part in the base.
    assert_eq!(value_in(&mut s, "0x3 + 0x4 * i"), "0x3 + 0x4 i");
    assert_eq!(value_in(&mut s, "(1/2 + i) to hex"), "16'0.8 + i");
    // `{ans}`: rectangular; the parts share the width, and ` + `, `i` and units do not count.
    s.execute("1/3 + 2/3 i").unwrap();
    assert_eq!(s.summary(8).ans.unwrap(), "0.33 + 0.67i");
    s.execute("(1/3 + 2/3 i) ohm").unwrap();
    assert_eq!(s.summary(8).ans.unwrap(), "(0.33 + 0.67i) Ω");
    s.execute("3 + 4i").unwrap();
    assert_eq!(s.summary(8).ans.unwrap(), "3 + 4i");
    s.execute("2^100 i").unwrap();
    assert_eq!(s.summary(8).ans.unwrap(), "1.268e30 i");
}

/// The value of a statement in session `s`, without the echo.
fn value_in(s: &mut Session, statement: &str) -> String {
    let out = run(s, &[statement]);
    // The result line alone, without a `with:` line.
    out.split_once(" => ")
        .unwrap_or_else(|| panic!("no value: {out}"))
        .1
        .lines()
        .next()
        .unwrap_or_default()
        .to_owned()
}

/// Only the settings of a `with` clause that made a difference are shown (spec §2.5.3).
#[test]
fn statement_settings_that_made_a_difference() {
    let mut s = session();
    s.execute("#d($n) = if($n == 0, 0, 1 + #d($n - 1))")
        .unwrap();
    let with = |s: &mut Session, statement: &str| {
        let out = run(s, &[statement]);
        out.lines()
            .find_map(|l| l.strip_prefix("  with: "))
            .unwrap_or_default()
            .to_owned()
    };
    for (statement, shown) in [
        // Display settings: the text would differ.
        ("pi with precision 3", "display.precision 3"),
        ("pi with precision 10", ""),
        ("1/2 with precision 3", ""),
        ("1/3 with precision 3, polar angle", "display.precision 3"),
        ("255 with base hex", "display.base hex"),
        ("0xff with base hex", ""),
        ("1.5e-7 with exponent power", "display.exponent power"),
        ("2 with exponent power", ""),
        ("2/3 with format fraction", "display.format fraction"),
        ("1000 m with units best", "display.units best"),
        ("1 m with units best", ""),
        ("3 + 4i with polar exp", "display.polar exp"),
        // The last value holds, and a value equal to the session's is left out.
        ("pi with precision 3, precision 10", ""),
        // Computation settings: a decision would have gone the other way.
        ("sqrt(-4) with complex on", "compute.complex on"),
        ("pi with complex on", ""),
        ("#d(300) with call_depth 1000", "limits.call_depth 1000"),
        ("#d(10) with call_depth 1000", ""),
        (
            "2^70000 with exact_digits 30000",
            "limits.exact_digits 30000",
        ),
        ("2^100 with exact_digits 30000", ""),
        (
            "sin(1)^2 + cos(1)^2 == 1 with compare_digits 20",
            "compute.compare_digits 20",
        ),
        ("sqrt 2 > 1 with compare_digits 20", ""),
        ("1 + 1 == 2 with compare strict", ""),
        // π + 10^-80 and π are told apart at about 80 digits: 60 are too few, and 200 are no
        // better than the session's 100. 10^-300 needs more than 100; then `compare strict`
        // also made a difference, since the session's tolerant setting would have decided.
        (
            "pi + 1e-80 > pi with compare_digits 60",
            "compute.compare_digits 60",
        ),
        ("pi + 1e-80 > pi with compare_digits 200", ""),
        (
            "pi + 1e-300 > pi with compare_digits 500",
            "compute.compare_digits 500",
        ),
        (
            "pi + 1e-300 > pi with compare strict, compare_digits 500",
            "compute.compare strict, compute.compare_digits 500",
        ),
    ] {
        assert_eq!(with(&mut s, statement), shown, "{statement}");
    }
    // The session's settings are as before.
    assert_eq!(run(&mut s, &["pi"]), "[ π ] => π ≈ 3.141592654");
    // The limits of computed reals: the session's value would have stopped the statement.
    run(
        &mut s,
        &[
            ":set work_digits 500",
            ":set real_depth 100",
            "#r($n) = if($n == 0, 1, sin(#r($n - 1)))",
        ],
    );
    for (statement, shown) in [
        (
            "pi with precision 1000, work_digits 2000",
            "display.precision 1000, limits.work_digits 2000",
        ),
        ("pi with work_digits 2000", ""),
        ("#r(150) with real_depth 1000", "limits.real_depth 1000"),
        ("#r(50) with real_depth 1000", ""),
    ] {
        assert_eq!(with(&mut s, statement), shown, "{statement}");
    }
}

/// sin and cos of numbers far larger than the working precision: the argument reduction needs
/// π to as many bits as the integer part has. These took minutes before.
#[test]
fn trigonometry_of_huge_arguments() {
    assert_eq!(
        value(&["sin(10^80) with precision 20"]),
        "≈ -0.05658992442818188003"
    );
    assert_eq!(
        value(&["sin(10^100) with precision 20"]),
        "≈ -0.37237612366127668826"
    );
    assert_eq!(value(&["cos(10^80)"]), "≈ -0.9983975062");
}

/// A computed real far larger than any exact number: shown by its leading digits, and a
/// *too complex* error (never a crash or a hang) where it would have to be written out.
#[test]
fn huge_computed_reals() {
    assert_eq!(value(&["31^(pi*1e12)"]), "≈ 9.58281635e4685250941194");
    assert_eq!(value(&["-(31^(pi*1e12))"]), "≈ -9.58281635e4685250941194");
    assert_eq!(value(&["1/31^(pi*1e12)"]), "≈ 1.043534555e-4685250941195");
    assert_eq!(
        value(&["31^(tau^sqrt(255))"]),
        "≈ 1.760498303e8307939983271"
    );
    for statement in [
        "31^(pi*1e12) > 5",
        "31^(pi*1e12) == 31^(pi*1e12)",
        "floor(31^(pi*1e12))",
        "sin(31^(pi*1e12))",
        "31^(pi*1e12) to hex",
    ] {
        let out = eval(&[statement]);
        assert!(
            out.starts_with(
                "error: this value is too complex to compute: written out it needs more than \
                 5050446 digits (limits.written_digits)"
            ),
            "{statement}: {out}"
        );
    }
}

/// Measures the stack the deepest statements need, for `STACK_NEEDED`. Run it by hand with
/// `RC_STACK_KB=<size>` and lower the size until the process aborts on overflow;
/// `RC_PROBE_FILE=<file>` runs that file's lines instead.
#[test]
#[ignore = "a measurement: run by hand with RC_STACK_KB"]
fn stack_probe() {
    let kb: usize = std::env::var("RC_STACK_KB").unwrap().parse().unwrap();
    std::thread::Builder::new()
        .stack_size(kb * 1024)
        .spawn(|| {
            let n = 255;
            let statements = [
                format!("{}1", "-".repeat(n)),
                format!("{}1", "sin ".repeat(n)),
                format!("{}2", "2^".repeat(n)),
                format!("{}1{}", "(".repeat(n), ")".repeat(n)),
                format!("{}0{}", "#id(".repeat(n), ")".repeat(n)),
                format!("{}0{}", "sin(".repeat(n), ")".repeat(n)),
            ];
            let mut state = super::State::new(Config {
                seed: Some(0),
                ..Config::default()
            });
            state.execute("#id $x = $x").unwrap();
            let statements = match std::env::var("RC_PROBE_FILE") {
                Ok(f) => std::fs::read_to_string(f)
                    .unwrap()
                    .lines()
                    .map(String::from)
                    .collect(),
                Err(_) => statements.to_vec(),
            };
            for s in &statements {
                let _ = state.execute(s);
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

/// A session on the caller's thread runs the deepest statements (spec §2.6) with only
/// `Session::STACK_NEEDED` of stack.
#[test]
fn on_this_thread_fits_in_stack_needed() {
    std::thread::Builder::new()
        .stack_size(crate::Session::STACK_NEEDED)
        .spawn(|| {
            let n = 256;
            let mut s = crate::Session::on_this_thread(Config {
                seed: Some(0),
                ..Config::default()
            });
            s.execute("#id $x = $x").unwrap();
            for statement in [
                format!("{}1", "-".repeat(n)),
                format!("{}1", "sin ".repeat(n)),
                format!("{}2", "2^".repeat(n - 1)),
                format!("{}1{}", "(".repeat(n), ")".repeat(n)),
                format!("{}0{}", "#id(".repeat(n), ")".repeat(n)),
                format!("{}0{}", "sin(".repeat(n), ")".repeat(n)),
            ] {
                let _ = s.execute(&statement);
            }
            let deeper = format!("{}1{}", "(".repeat(n + 1), ")".repeat(n + 1));
            assert!(s.execute(&deeper).is_err());
        })
        .unwrap()
        .join()
        .unwrap();
}

/// A function body's literal is worked out again when the size limit has changed since it last
/// ran (its value is cached with the limit).
#[test]
fn literals_follow_the_size_limit() {
    let mut s = session();
    let ok = |out: String| assert!(out.starts_with("[ #big(1) ]"), "{out}");
    run(&mut s, &[":set exact_digits 2500", "#big $x = 1e600 * $x"]);
    ok(run(&mut s, &["#big(1)"]));
    run(&mut s, &[":set exact_digits 300"]);
    let out = run(&mut s, &["#big(1)"]);
    assert!(
        out.starts_with("error: the result would have about"),
        "{out}"
    );
    run(&mut s, &[":set exact_digits 2500"]);
    ok(run(&mut s, &["#big(1)"]));
}

/// A parameter's last read moves it off the frame: every path must still see its value.
#[test]
fn parameters_read_on_every_path() {
    assert_eq!(
        value(&[
            "#f $x $y = if($x > 1, $x * $x + $y, $y - $x)",
            "#f(3, 1) + #f(0, 5)",
        ]),
        "15"
    );
    assert_eq!(
        value(&[
            "#g $x = or(and($x > 0, $x < 10), $x == 20)",
            "#g(5) + #g(20) + #g(11)"
        ]),
        "2"
    );
    assert_eq!(value(&["#h $x = { $a = $x + 1; $a * $x }", "#h(4)"]), "20");
    assert_eq!(
        value(&["#k $x = #k2($x, $x)", "#k2 $a $b = $a - $b + $a", "#k(7 m)"]),
        "7 m"
    );
}

/// The VM moves a `Quantity` for every value it handles, so its size is its cost: a rare,
/// large part belongs in a box (as `Pin::Multiple`, the display and a number's form are).
#[test]
fn quantities_stay_small() {
    assert!(std::mem::size_of::<crate::units::quantity::Quantity>() <= 112);
}
