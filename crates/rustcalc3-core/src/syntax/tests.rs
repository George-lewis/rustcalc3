//! Parser and echo tests (spec §2.3–§2.7, §7.3, §7.7, §7.9).

use super::ast::{
    Body, BodyStyle, Callee, ChainOp, CmpOp, Expr, ExprKind, Sign, Stmt, Target, UnitFactor,
};
use super::parser::{MAX_NESTING, parse};
use super::render::{self, literal};
use crate::diag::Kind;
use proptest::prelude::*;

// ---- a style-free form of the tree ----

/// The tree as an S-expression. It leaves out what the round trip may change (spec §2.7): call
/// style, implicit or explicit multiplication, superscript or `^`, and unit spelling.
fn tree(stmt: &Stmt, groups: bool) -> String {
    let t = |e: &Expr| expr(e, groups);
    let body = |b: &Body| {
        let bindings: Vec<String> = b
            .bindings
            .iter()
            .map(|b| format!("(${} {})", b.name, t(&b.value)))
            .collect();
        let style = match b.style {
            BodyStyle::Plain => "plain",
            BodyStyle::Where => "where",
            BodyStyle::Block => "block",
        };
        format!("({style} {} [{}])", t(&b.result), bindings.join(" "))
    };
    match stmt {
        Stmt::Empty => "empty".into(),
        Stmt::Command(c) => format!("{c:?}"),
        Stmt::ListVars => "$".into(),
        Stmt::ListFuncs => "#".into(),
        Stmt::Assign { name, body: b, .. } => format!("(= ${name} {})", body(b)),
        Stmt::Define {
            name,
            params,
            body: b,
            ..
        } => {
            let params: Vec<String> = params.iter().map(|(p, _)| format!("${p}")).collect();
            format!("(def #{name} [{}] {})", params.join(" "), body(b))
        }
        Stmt::Expr(b) => body(b),
        Stmt::With { stmt, settings } => {
            let settings: Vec<String> = settings
                .iter()
                .map(|s| {
                    let (name, value) = s.parts();
                    format!("{name} {value}")
                })
                .collect();
            format!("(with {} [{}])", tree(stmt, groups), settings.join(", "))
        }
    }
}

fn units(units: &[UnitFactor]) -> String {
    units
        .iter()
        .map(|u| {
            let mut s = String::new();
            if u.divide {
                s.push('/');
            }
            s.push_str(&u.unit.unit().symbol());
            if let Some(p) = &u.power {
                let digits = p.digits.trim_start_matches('0');
                s.push('^');
                if p.negative {
                    s.push('-');
                }
                s.push_str(digits);
            }
            s
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn expr(e: &Expr, groups: bool) -> String {
    let t = |e: &Expr| expr(e, groups);
    match &e.kind {
        ExprKind::Number(lit) => literal(lit),
        ExprKind::Quantity(q) => format!("(qty {} {})", literal(&q.number), units(&q.units)),
        ExprKind::Unit(u) => format!("unit:{}", u.unit().symbol()),
        ExprKind::Constant(c) => format!("{c:?}"),
        ExprKind::Variable(v) => format!("${v}"),
        ExprKind::StatementResult(n) => format!("@{n}"),
        ExprKind::Previous { back, bare } => crate::syntax::render::previous_name(*back, *bare),
        ExprKind::Group(inner) if groups => format!("(group {})", t(inner)),
        ExprKind::Group(inner) => t(inner),
        ExprKind::Call(call) => {
            let name = match &call.callee {
                Callee::Builtin(f) => f.names()[0].to_owned(),
                Callee::User(n) => format!("#{n}"),
            };
            let args: Vec<String> = call.args.iter().map(t).collect();
            format!("({name} {})", args.join(" "))
        }
        ExprKind::Prefix { op, operand } => {
            let op = if *op == Sign::Minus { "neg" } else { "pos" };
            format!("({op} {})", t(operand))
        }
        ExprKind::Factorial { operand, count } => {
            let mut s = t(operand);
            for _ in 0..*count {
                s = format!("(! {s})");
            }
            s
        }
        ExprKind::Power { base, exponent, .. } => format!("(^ {} {})", t(base), t(exponent)),
        ExprKind::Chain(chain) => {
            let mut s = t(&chain.first);
            for link in &chain.rest {
                let op = match link.op {
                    ChainOp::Add => "+",
                    ChainOp::Sub => "-",
                    ChainOp::Mul => "*",
                    ChainOp::Div => "/",
                    ChainOp::Mod => "%",
                };
                s = format!("({op} {s} {})", t(&link.operand));
            }
            s
        }
        ExprKind::Compare(c) => {
            let op = match c.op {
                CmpOp::Less => "<",
                CmpOp::LessEq => "<=",
                CmpOp::Greater => ">",
                CmpOp::GreaterEq => ">=",
                CmpOp::Equal => "==",
                CmpOp::NotEqual => "!=",
            };
            format!("({op} {} {})", t(&c.lhs), t(&c.rhs))
        }
        ExprKind::Convert(c) => {
            let target = match &c.target {
                Target::Units { number, units: u } => format!(
                    "[{}{}]",
                    number
                        .as_ref()
                        .map_or_else(String::new, |n| format!("{} ", literal(n))),
                    units(u)
                ),
                other => format!("{other:?}"),
            };
            format!("(to {} {target})", t(&c.value))
        }
    }
}

fn parsed(source: &str) -> Stmt {
    parse(source).unwrap_or_else(|d| panic!("{source:?} did not parse: {d:?}"))
}

fn echo(source: &str) -> String {
    render::statement(&parsed(source)).map_or_else(String::new, |r| r.to_string())
}

/// (kind, message, span, hints)
fn error(source: &str) -> (Kind, String, (usize, usize), Vec<String>) {
    match parse(source) {
        Ok(s) => panic!("{source:?} parsed as {}", tree(&s, true)),
        Err(d) => (d.kind, d.message, (d.span.start, d.span.end), d.hints),
    }
}

// ---- precedence (spec §2.3.1, §2.4, §7.3.2) ----

#[test]
fn every_precedence_row_parses_as_stated() {
    let rows = [
        // §2.3.1 levels
        ("3!!", "(3!)!"),
        ("2^3^2", "2^(3^2)"),
        ("sin sin $x", "sin(sin($x))"),
        ("-2^2", "-(2^2)"),
        ("8 ÷ 2 × 2", "(8 ÷ 2) × 2"),
        ("1 - 2 - 3", "(1 - 2) - 3"),
        ("1 + 1 == 2", "(1 + 1) == 2"),
        ("1 km + 1 m to m", "(1 km + 1 m) to m"),
        // §2.3.1 second table
        ("-3!", "-(3!)"),
        ("2^-2^2", "2^(-(2^2))"),
        ("sin 2^2", "sin(2^2)"),
        ("sin 2 × 3", "sin(2) × 3"),
        ("sin $x!", "sin($x!)"),
        ("sin($x)^2", "(sin $x)^2"),
        ("-sin $x", "-(sin $x)"),
        ("2 × 5 % 3", "(2 × 5) % 3"),
        ("2^-1", "2^(-1)"),
        ("2^sin $x", "2^(sin $x)"),
        ("sin -$x", "sin(-$x)"),
        ("sin (1+2)^2", "(sin(1+2))^2"),
        // §2.4
        ("2 pi", "2 × pi"),
        ("1 2 3", "(1 × 2) × 3"),
        ("2(3 + 4)", "2 × (3 + 4)"),
        ("2 sin(0) + 1", "(2 × sin(0)) + 1"),
        ("3! 2", "(3!) × 2"),
        ("1/2 4", "(1 / 2) × 4"),
        ("2 -3", "2 - 3"),
        ("sqrt 2^4 + 1", "sqrt(2^4) + 1"),
        ("sin 0 cos 0", "sin(0) × cos(0)"),
        ("5 #two", "5 × #two()"),
        ("#two + 1", "#two() + 1"),
        // §2.2
        ("5!=120", "5 != 120"),
        ("2e - 3", "(2 × e) - 3"),
        // §7.3.2
        ("5 km/h × 3 h", "(5 km/h) × (3 h)"),
        ("5 m / 2 s", "(5 m) ÷ (2 s)"),
        ("$d / 2 h", "$d ÷ (2 h)"),
        ("9.81 m/s² × 70 kg", "(9.81 m/s²) × (70 kg)"),
        ("1/2 m", "1 ÷ (2 m)"),
        ("9.81 m/s^2", "9.81 m/s²"),
        ("5 m/s/s", "5 m/s/s"),
        ("$x m", "$x × m"),
        ("$d / h", "$d ÷ h"),
        // §7.7
        ("$a + $b to km", "($a + $b) to km"),
    ];
    for (input, expected) in rows {
        assert_eq!(
            tree(&parsed(input), false),
            tree(&parsed(expected), false),
            "{input} should parse as {expected}"
        );
    }
}

#[test]
fn where_binds_looser_than_to() {
    let s = tree(&parsed("$d to km where $d = 5000 m"), true);
    assert_eq!(s, "(where (to $d [km]) [($d (qty 5000 m))])");
}

#[test]
fn statement_kinds_spec_2_5() {
    assert_eq!(tree(&parsed("$"), true), "$");
    assert_eq!(tree(&parsed("#"), true), "#");
    assert_eq!(tree(&parsed(""), true), "empty");
    assert_eq!(tree(&parsed("  // just a comment"), true), "empty");
    assert_eq!(tree(&parsed("$a = 1"), true), "(= $a (plain 1 []))");
    assert_eq!(
        tree(&parsed("#f $a $b = $a"), true),
        "(def #f [$a $b] (plain $a []))"
    );
    // `where` before the first `=` makes it an expression
    assert_eq!(
        tree(&parsed("#f(2) + $a where $a = 1"), true),
        "(where (+ (#f 2) $a) [($a 1)])"
    );
    assert!(matches!(parsed(":set precision 4"), Stmt::Command(_)));
    // the echo's form of a definition is valid input too (spec §2.7)
    assert_eq!(
        tree(&parsed("#f($a, $b) = $a"), true),
        tree(&parsed("#f $a $b = $a"), true)
    );
    assert_eq!(
        tree(&parsed("#two() = 2"), true),
        "(def #two [] (plain 2 []))"
    );
    assert_eq!(error("#f($a $b) = 1").1, "unexpected `$b`");
    assert_eq!(error("#f(2) = 1").0, Kind::InvalidParameter);
    assert_eq!(error("#f($a, $a) = 1").0, Kind::DuplicateParameter);
    // a sign starts the argument of a builtin, but not of a user function (spec §2.4)
    assert_eq!(tree(&parsed("sin -1"), true), "(plain (sin (neg 1)) [])");
    assert_eq!(tree(&parsed("#two - 1"), true), "(plain (- (#two ) 1) [])");
}

#[test]
fn blocks_spec_2_5_2() {
    let source = "#range $v $th = {\n    $vx = $v cos $th          // horizontal speed\n    $vy = $v sin $th\n    $t  = 2 $vy / (9.81 m/s²) // time of flight\n    $vx × $t\n}";
    assert_eq!(
        echo(source),
        "#range($v, $th) = { $vx = $v × cos($th); $vy = $v × sin($th); $t = 2 × $vy ÷ (9.81 m/s²); $vx × $t }"
    );
    assert_eq!(echo("{ 5 }"), "{ 5 }");
    assert_eq!(echo("{ $a = 1; $a }"), "{ $a = 1; $a }");
    assert_eq!(echo("{ ;$a = 1;; $a; }"), "{ $a = 1; $a }");
    assert_eq!(echo("$x = {\n $a = 2\n $a\n}\n"), "$x = { $a = 2; $a }");
}

// ---- errors (spec §2.5, §6.1, §7.9) ----

#[test]
fn error_examples_from_spec_6() {
    assert_eq!(
        error("1 + 2 +"),
        (
            Kind::ExpectedExpression,
            "expected an expression".into(),
            (7, 7),
            vec![]
        )
    );
    assert_eq!(
        error("(1 + 2"),
        (
            Kind::UnclosedParen,
            "this `(` is never closed".into(),
            (0, 1),
            vec![]
        )
    );
    assert_eq!(
        error("1 + 2)"),
        (Kind::UnmatchedParen, "unmatched `)`".into(), (5, 6), vec![])
    );
    assert_eq!(
        error("2 × pie"),
        (
            Kind::UnknownName,
            "unknown name `pie`".into(),
            (4, 7),
            vec!["did you mean `pi`?".into()]
        )
    );
    assert_eq!(
        error("1.2.3 + 1"),
        (
            Kind::MalformedNumber,
            "malformed number `1.2.3`".into(),
            (0, 5),
            vec![]
        )
    );
    assert_eq!(
        error("sin(1, 2)"),
        (
            Kind::Arity,
            "sin takes 1 argument, got 2".into(),
            (0, 9),
            vec![]
        )
    );
    assert_eq!(
        error("1 < 2 < 3"),
        (
            Kind::UnexpectedToken,
            "unexpected `<`".into(),
            (6, 7),
            vec!["comparisons cannot be chained".into()]
        )
    );
    assert_eq!(
        error("#f x = x"),
        (
            Kind::InvalidParameter,
            "parameters must be variables".into(),
            (3, 4),
            vec!["write `$x`".into()]
        )
    );
}

#[test]
fn local_binding_errors_spec_3_6_5() {
    assert_eq!(
        error("$a where $a = $b, $b = 1"),
        (
            Kind::UsedBeforeBound,
            "local `$b` is used before it is bound".into(),
            (14, 16),
            vec!["move the binding of $b earlier".into()]
        )
    );
    assert_eq!(
        error("#f $x = $x where $x = 1"),
        (
            Kind::DuplicateBinding,
            "`$x` is already a parameter".into(),
            (17, 19),
            vec![]
        )
    );
    assert_eq!(error("1 where $s = 1, $s = 2").1, "`$s` is bound twice");
    assert_eq!(error("{ $a = $a + 1; $a }").0, Kind::UsedBeforeBound);
    assert_eq!(error("1 where $ans = 1").0, Kind::ReservedName);
    // the result of a `where` may use every binding
    assert_eq!(
        echo("$a + $b where $a = 1, $b = $a"),
        "$a + $b where $a = 1, $b = $a"
    );
}

#[test]
fn statement_errors_spec_2_5() {
    for source in ["$x + 1 = 2", "= 5", "$a = $b = 1"] {
        let (kind, message, _, _) = error(source);
        assert_eq!(
            (kind, message.as_str()),
            (Kind::UnexpectedToken, "unexpected `=`"),
            "{source}"
        );
    }
    assert_eq!(error("$a = $b = 1").2, (8, 9));
    assert_eq!(error("#f $a =").0, Kind::ExpectedExpression);
    assert_eq!(error("#f $a =").2, (7, 7));
    assert_eq!(
        error("#f $a $a = 1"),
        (
            Kind::DuplicateParameter,
            "parameter `$a` is listed twice".into(),
            (6, 8),
            vec![]
        )
    );
    assert_eq!(
        error("$ans = 1"),
        (
            Kind::ReservedName,
            "`$ans` cannot be assigned".into(),
            (0, 4),
            vec![]
        )
    );
    assert_eq!(error("#f 2 = 1").3, Vec::<String>::new());
    assert_eq!(error("$ x").0, Kind::UnexpectedToken);
}

#[test]
fn block_errors_spec_2_5_2() {
    assert_eq!(
        error("{}"),
        (
            Kind::BlockNeedsResult,
            "a block must end with an expression".into(),
            (0, 2),
            vec![]
        )
    );
    assert_eq!(error("{ $a = 1 }").0, Kind::BlockNeedsResult);
    assert_eq!(error("{ 1; 2 }").0, Kind::UnexpectedToken);
    assert_eq!(
        error("#f = {\n  1"),
        (
            Kind::UnclosedBlock,
            "this `{` is never closed".into(),
            (5, 6),
            vec![]
        )
    );
    assert_eq!(error("2 × { 1 }").0, Kind::UnexpectedToken);
    assert_eq!(error("{ 1 } where $a = 1").1, "unexpected `where`");
    assert_eq!(error("1 where $a = 1 where $b = 2").1, "unexpected `where`");
    assert_eq!(error("{ $a = 1 where $b = 2; $a }").1, "unexpected `where`");
    assert_eq!(error("}").1, "unexpected `}`");
    assert_eq!(error("1; 2").1, "unexpected `;`");
    assert_eq!(error("1\n2").1, "unexpected line break");
}

#[test]
fn arity_errors_are_found_when_parsing() {
    assert_eq!(
        error("sin"),
        (
            Kind::Arity,
            "sin takes 1 argument, got 0".into(),
            (0, 3),
            vec!["write `sin(a)`".into()]
        )
    );
    assert_eq!(error("atan2 1").3, ["write `atan2(a, b)`"]);
    assert_eq!(error("max()").1, "max takes at least 1 argument, got 0");
    assert_eq!(error("band(1)").1, "band takes at least 2 arguments, got 1");
    assert_eq!(error("√(1, 2)").1, "sqrt takes 1 argument, got 2");
    // user functions are checked when called (spec §6.1)
    assert_eq!(echo("#f 1 2"), "#f(1) × 2");
}

#[test]
fn unknown_names() {
    assert_eq!(error("0XFF").3, ["write `0xFF`"]);
    assert_eq!(error("0XFF").2, (1, 4));
    assert_eq!(error("3 kms").3, ["did you mean `km`?"]);
    assert_eq!(error("3 metr").3, ["did you mean `meter`?"]);
    assert_eq!(error("sni 1").3, ["did you mean `sin`?"]);
    assert_eq!(error("x").3, Vec::<String>::new());
    // target words are only words after `to`
    assert_eq!(error("hex").1, "unknown name `hex`");
    assert_eq!(error("1 to foo").1, "unknown name `foo`");
}

#[test]
fn conversion_errors_spec_7_7() {
    let (kind, _, span, _) = error("2->3");
    assert_eq!((kind, span), (Kind::InvalidConversion, (0, 4)));
    assert_eq!(error("1 to").0, Kind::InvalidConversion);
    assert_eq!(
        error("1 m to km to m").3,
        ["conversions cannot be chained; use parentheses"]
    );
    assert_eq!(
        error("255 to radix 37").1,
        "radix must be an integer from 2 to 36, got `37`"
    );
    assert_eq!(error("255 to radix 2.5").0, Kind::InvalidArgument);
    assert_eq!(
        error("255 to radix").1,
        "radix must be an integer from 2 to 36, got nothing"
    );
}

#[test]
fn temperature_rules_spec_7_9() {
    for ok in [
        "20 °C to °F",
        "-40 °F to °C",
        "300 K to °C",
        "(20 °C to K) × 2",
        "20 degC to degF",
        "1 celsius to K",
        // A temperature literal as a whole value: a statement, a binding, a function body.
        "5 celsius",
        "-40 °F",
        "$t = 20 °C",
        "#body = 37 °C",
        "$a where $a = 20 °F",
    ] {
        parsed(ok);
    }
    assert_eq!(
        error("20 °C + 1 K"),
        (
            Kind::TemperatureContext,
            "°C is a temperature scale, not a unit, so it cannot be used in a calculation".into(),
            (0, 5),
            vec!["convert it to kelvin first: (20 °C to K)".into()]
        )
    );
    assert_eq!(error("$t °C").2, (3, 5));
    assert_eq!(error("20 °C × 2").0, Kind::TemperatureContext);
    assert_eq!(error("20 °C/h to K").0, Kind::TemperatureContext);
    assert_eq!(error("1 K to °C/h").0, Kind::TemperatureContext);
    assert_eq!(error("(20 °C) to K").0, Kind::TemperatureContext);
    // An operator after a conversion target: `to` is the loosest operator.
    let (kind, message, span, hints) = error("5 °C to K + 0");
    assert_eq!(
        (kind, message.as_str(), span),
        (Kind::UnexpectedToken, "unexpected `+`", (10, 11))
    );
    assert_eq!(
        hints,
        ["`to` applies to everything before it; write (5 °C to K) to calculate with the result"]
    );
    // The error and the hint keep the sign.
    assert_eq!(
        error("1 + -40 °F"),
        (
            Kind::TemperatureContext,
            "°F is a temperature scale, not a unit, so it cannot be used in a calculation".into(),
            (4, 10),
            vec!["convert it to kelvin first: (-40 °F to K)".into()]
        )
    );
}

#[test]
fn lexical_errors_come_first_in_source_order() {
    assert_eq!(error("(1 + @").0, Kind::UnexpectedCharacter);
    assert_eq!(error("1 @ 2").0, Kind::UnexpectedCharacter);
    assert_eq!(error("sin(1, 2) @").0, Kind::Arity);
    assert_eq!(error("#f x@ = 1").0, Kind::InvalidParameter);
    assert_eq!(error("1 + 0b102").0, Kind::MalformedNumber);
}

/// Runs `f` on a thread with the stack the CLI gives the session (architecture.md §2): debug
/// builds need several MiB for 256 levels of nesting.
fn on_big_stack(f: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(f)
        .and_then(|h| h.join().map_err(|_| std::io::Error::other("panicked")))
        .unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn nesting_limit_spec_2_6() {
    on_big_stack(nesting_limit);
}

fn nesting_limit() {
    let ok = format!("{}1{}", "(".repeat(MAX_NESTING), ")".repeat(MAX_NESTING));
    parsed(&ok);
    let deep = format!(
        "{}1{}",
        "(".repeat(MAX_NESTING + 1),
        ")".repeat(MAX_NESTING + 1)
    );
    assert_eq!(
        error(&deep),
        (
            Kind::TooDeep,
            "expression is nested too deeply (limit 256)".into(),
            (256, 257),
            vec![]
        )
    );
    for (head, tail) in [
        ("-", ""),
        ("2^", ""),
        ("sin ", ""),
        ("max(", ")"),
        ("√", ""),
    ] {
        let ok = format!("{}1{}", head.repeat(MAX_NESTING), tail.repeat(MAX_NESTING));
        parsed(&ok);
        let deep = format!("{}1{}", head.repeat(10_000), tail.repeat(10_000));
        assert_eq!(error(&deep).0, Kind::TooDeep, "{head}");
    }
}

#[test]
fn long_flat_chains_do_not_nest() {
    // 64 KiB of `1+1+…` is one chain, so rendering and dropping it uses little stack.
    let sum = format!("1{}", "+1".repeat(30_000));
    assert_eq!(echo(&sum).len(), 1 + 30_000 * 4);
    let product = format!("2{}", " 2".repeat(20_000));
    parsed(&product);
    let facts = format!("3{}", "!".repeat(60_000));
    assert_eq!(echo(&facts).len(), 60_001);
    let units = format!("5 m{}", "/s".repeat(20_000));
    parsed(&units);
}

/// Several statements where one is expected: the hint shows them as a block if that parses.
#[test]
fn several_statements_hint() {
    let block = |b: &str| {
        vec![format!(
            "only one statement runs at a time; write {b} to run these as one block"
        )]
    };
    let (kind, message, span, hints) = error("$x = 2; $x + 1");
    assert_eq!(
        (kind, message.as_str(), span),
        (Kind::UnexpectedToken, "unexpected `;`", (6, 7))
    );
    assert_eq!(hints, block("{ $x = 2; $x + 1 }"));
    let (_, message, _, hints) = error("$x = 2 // two\n$x + 1");
    assert_eq!(message, "unexpected line break");
    assert_eq!(hints, block("{ $x = 2; $x + 1 }"));
    // Not a valid block: the general hint.
    assert_eq!(
        error("1; 2").3,
        [
            "only one statement runs at a time; `;` and line breaks separate items only inside a \
          block `{ … }`"
        ]
    );
}

// ---- the echo (spec §2.7, §7.5.4) ----

#[test]
fn echo_examples() {
    let examples = [
        // §2.4
        ("2 pi", "2π"),
        // A coefficient is shown next to a constant or a root, but not after `÷` or `%`.
        ("2 * pi * 3", "2π × 3"),
        ("-2 pi^2", "-2π^2"),
        ("3 sqrt 2", "3√(2)"),
        ("2.5 tau", "2.5τ"),
        ("2 e", "2 e"),
        ("1/2 pi", "1 ÷ 2 × π"),
        ("1/3 * 2 pi", "1 ÷ 3 × 2π"),
        ("2 3 pi", "2 × 3π"),
        ("2 * -pi", "2 × -π"),
        ("0xff pi", "0xff × π"),
        ("2 pi m", "2π m"),
        ("1 2 3", "1 × 2 × 3"),
        ("2(3 + 4)", "2 × (3 + 4)"),
        ("(1 + 1)(2 + 2)", "(1 + 1) × (2 + 2)"),
        ("2 sin(0) + 1", "2 × sin(0) + 1"),
        ("3! 2", "3! × 2"),
        ("1/2 4", "1 ÷ 2 × 4"),
        ("2 -3", "2 - 3"),
        ("sin pi", "sin(π)"),
        ("sqrt 2^4 + 1", "√(2^4) + 1"),
        ("√ -4", "√(-4)"),
        ("#two = 2", "#two() = 2"),
        ("#two + 1", "#two() + 1"),
        ("5 #two", "5 × #two()"),
        // §2.7
        ("((1))", "((1))"),
        ("10.", "10"),
        ("1_000", "1000"),
        ("1e3", "1000"),
        ("0xF_F", "0xFF"),
        ("16'f_f", "16'ff"),
        ("2**3", "2^3"),
        ("5!=120", "5 ≠ 120"),
        ("1<=2", "1 ≤ 2"),
        ("2 times 3 plus 1", "2 × 3 + 1"),
        ("10 MOD 3", "10 % 3"),
        ("MAX(1,2)", "max(1, 2)"),
        ("2 ⋅ 3", "2 × 3"),
        ("ROOT 4", "√(4)"),
        ("$tax = 0.13 // HST", "$tax = 0.13"),
        ("e^1", "e^1"),
        ("3²", "3²"),
        ("3 m^2²", "3 m²^2"),
        ("3 m²^2", "3 m²^2"),
        ("2^-1", "2^-1"),
        ("--1", "--1"),
        // §7.3, §7.5.4
        ("$x m", "$x m"),
        ("(5 + 3) km", "(5 + 3) km"),
        ("$d / h", "$d ÷ h"),
        ("9.81 m/s^2", "9.81 m/s²"),
        ("9.81 m/s²", "9.81 m/s²"),
        ("5 kg m", "5 kg·m"),
        ("m^2", "m²"),
        ("m^-1", "m⁻¹"),
        ("km^1e3", "km¹⁰⁰⁰"),
        ("km^2.0", "km²"),
        ("km^1e20", "km^1e20"),
        ("km^0.5", "km^0.5"),
        ("30°**3 m", "30°³·m"),
        ("5 m pow 2", "5 m²"),
        ("5 m^+2", "5 m^+2"),
        ("$x m^2", "$x m²"),
        ("km m", "km m"),
        ("5 kilometers", "5 km"),
        ("5 hours", "5 h"),
        ("5 kiloseconds", "5 kiloseconds"),
        ("5 ks", "5 ks"),
        ("1 kilosecond", "1 kilosecond"),
        ("1 kiloseconds", "1 kilosecond"),
        ("kiloseconds", "kilosecond"),
        ("30 °", "30°"),
        ("30 deg", "30 deg"),
        ("5 us", "5 us"),
        ("2 ohms", "2 Ω"),
        ("2 ohm", "2 ohm"),
        ("0x10 KiB", "0x10 KiB"),
        ("3 min", "3 min"),
        // §7.7
        ("60 mph -> km/h", "60 mph to km/h"),
        ("1 TO HEX", "1 to hex"),
        ("255 to radix 7", "255 to radix 7"),
        ("3 h to 30 min", "3 h to 30 min"),
        ("1 m to best", "1 m to best"),
        ("20 °C to °F", "20 °C to °F"),
        ("1 Celsius to K", "1 °C to K"),
        // §3.6.5
        (
            "#hyp $a $b = sqrt($s) / $s where $s = $a^2 + $b^2",
            "#hyp($a, $b) = √($s) ÷ $s where $s = $a^2 + $b^2",
        ),
        (
            "$area = π $r^2 where $r = 2.5",
            "$area = π × $r^2 where $r = 2.5",
        ),
    ];
    for (input, expected) in examples {
        assert_eq!(echo(input), expected, "echo of {input}");
    }
}

#[test]
fn echo_roles() {
    use crate::Role;
    let stmt = parsed("$x = sin(2 km) where $y = 1");
    let rendered = render::statement(&stmt).unwrap_or_default();
    let roles: Vec<(Role, &str)> = rendered
        .0
        .iter()
        .filter(|s| s.text.trim() != "")
        .map(|s| (s.role, s.text.as_str()))
        .collect();
    assert_eq!(
        roles,
        [
            (Role::Variable, "$x"),
            (Role::Operator, "="),
            (Role::Function, "sin"),
            (Role::Paren, "("),
            (Role::Number, "2"),
            (Role::Unit, "km"),
            (Role::Paren, ")"),
            (Role::Keyword, "where"),
            (Role::Variable, "$y"),
            (Role::Operator, "="),
            (Role::Number, "1"),
        ]
    );
}

// ---- the round trip (spec §2.7) ----

fn atom() -> impl Strategy<Value = String> {
    prop_oneof![
        Just("1"),
        Just("2.50"),
        Just(".5"),
        Just("1e3"),
        Just("1_000"),
        Just("1e20"),
        Just("0xFF"),
        Just("16'f_f"),
        Just("pi"),
        Just("π"),
        Just("e"),
        Just("tau"),
        Just("φ"),
        Just("1e-7"),
        Just("$a"),
        Just("$b"),
        Just("km"),
        Just("m"),
        Just("s"),
        Just("min"),
        Just("kiloseconds"),
        Just("°"),
        Just("ohm"),
        Just("#two"),
        Just("5 km/h"),
        Just("9.81 m/s²"),
        Just("3 m^2"),
        Just("30°"),
        Just("2 kg·m"),
        Just("1 kilosecond"),
        Just("5 m/s/s"),
        Just("2 m^-1"),
    ]
    .prop_map(String::from)
}

fn expression() -> impl Strategy<Value = String> {
    atom().prop_recursive(5, 48, 2, |inner| {
        let binary = (
            inner.clone(),
            inner.clone(),
            prop_oneof![
                Just(" + "),
                Just(" - "),
                Just("-"),
                Just(" * "),
                Just(" / "),
                Just("/"),
                Just(" % "),
                Just("^"),
                Just("**"),
                Just(" "),
                Just(" plus "),
                Just(" == "),
                Just(" < "),
                Just("·"),
            ],
        )
            .prop_map(|(a, b, op)| format!("{a}{op}{b}"));
        let unary = (
            inner.clone(),
            prop_oneof![
                Just("-{}"),
                Just("+{}"),
                Just("{}!"),
                Just("{}²"),
                Just("{}⁻¹"),
                Just("({})"),
                Just("sin {}"),
                Just("sin({})"),
                Just("√{}"),
                Just("#f {}"),
                Just("{} to km"),
                Just("{} to hex"),
                Just("{} -> best"),
                Just("{} to radix 7"),
                Just("{} to 30 min"),
                Just("{} m"),
            ],
        )
            .prop_map(|(a, template)| template.replace("{}", &a));
        let call = (inner.clone(), inner).prop_map(|(a, b)| format!("max({a}, {b})"));
        prop_oneof![binary, unary, call]
    })
}

fn statement() -> impl Strategy<Value = String> {
    (expression(), expression(), 0..5_u8).prop_map(|(a, b, kind)| match kind {
        0 => a,
        1 => format!("$x = {a}"),
        2 => format!("#f $a $b = {a}"),
        3 => format!("{a} where $c = {b}"),
        _ => format!("{{ $c = {b}; {a} }}"),
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    /// spec §2.7: parsing the echo gives the same tree, apart from call style and implicit
    /// multiplication; and the echo of the echo is the echo.
    #[test]
    fn round_trip(source in statement()) {
        if let Ok(stmt) = parse(&source) {
            let rendered = render::statement(&stmt).map_or_else(String::new, |r| r.to_string());
            let again = parse(&rendered);
            prop_assert!(again.is_ok(), "{source:?} → {rendered:?} → {:?}", again.err());
            let again = again.unwrap_or(Stmt::Empty);
            prop_assert_eq!(tree(&stmt, true), tree(&again, true), "{:?} → {:?}", source, rendered);
            let twice = render::statement(&again).map_or_else(String::new, |r| r.to_string());
            prop_assert_eq!(rendered, twice);
        }
    }

    /// The parser never panics, on any text.
    #[test]
    fn parser_never_panics(source in "\\PC{0,60}") {
        let _ = parse(&source);
    }

    #[test]
    fn parser_never_panics_on_token_soup(
        source in "[0-9a-z$#(){};,:=<>!+*/^%°·×√²⁻ \n.'-]{0,50}"
    ) {
        let _ = parse(&source);
    }
}
