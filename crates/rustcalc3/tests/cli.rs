//! Process-level tests of the `rustcalc3` program (spec chapter 5, testing.md §4).
//!
//! Every test runs with `HOME`, `XDG_CONFIG_HOME` and `XDG_STATE_HOME` in a temporary
//! directory, so it never reads or writes the developer's real files.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use assert_cmd::Command;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

struct Env {
    dir: TempDir,
}

impl Env {
    fn new() -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    /// The default RC file location under this environment.
    fn default_rc(&self) -> PathBuf {
        // Joined part by part, as the program does, so the separators match on Windows.
        self.path("config").join("rustcalc3").join("rc")
    }

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn cmd(&self) -> Command {
        let mut cmd = Command::cargo_bin("rustcalc3").unwrap();
        cmd.env("HOME", self.dir.path())
            .env("XDG_CONFIG_HOME", self.path("config"))
            .env("XDG_STATE_HOME", self.path("state"))
            .env("XDG_DATA_HOME", self.path("data"))
            .env_remove("RUSTCALC3_RC")
            .env_remove("NO_COLOR")
            .timeout(std::time::Duration::from_secs(30));
        cmd
    }
}

/// Runs and returns (stdout, stderr, exit code).
fn output(cmd: &mut Command) -> (String, String, i32) {
    let out = cmd.output().unwrap();
    (
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
        out.status.code().unwrap_or(-1),
    )
}

/// `--time` and `:time` in one-shot mode (spec §5.12): the time on stderr, the output and the
/// exit code as without them.
#[test]
fn timing_spec_5_12() {
    let env = Env::new();
    let time_line = |err: &str| {
        let rest = err
            .strip_prefix("  time: ")
            .unwrap_or_else(|| panic!("{err:?}"));
        let (number, unit) = rest.trim_end().split_once(' ').unwrap();
        assert!(number.parse::<f64>().is_ok(), "{err:?}");
        assert!(["ns", "µs", "ms", "s"].contains(&unit), "{err:?}");
    };
    let (out, err, code) = output(env.cmd().args(["--time", "6 * 7"]));
    assert_eq!((out.as_str(), code), ("42\n", 0));
    time_line(&err);
    let (out, err, code) = output(env.cmd().arg(":time 6 * 7"));
    assert_eq!((out.as_str(), code), ("42\n", 0));
    time_line(&err);
    let (out, err, code) = output(env.cmd().args(["--time", "1/0"]));
    assert_eq!((out.as_str(), code), ("", 1));
    let (error, time) = err.split_at(err.find("  time:").unwrap());
    assert_eq!(error, "error: division by zero\n  1/0\n  ^^^\n");
    time_line(time);
    // Commands are not timed by the setting.
    assert_eq!(
        output(env.cmd().args(["--time", ":set precision 3"])),
        ("display.precision = 3\n".into(), String::new(), 0)
    );
}

/// Themes and the config file (spec §5.10).
#[test]
fn themes_and_config() {
    let env = Env::new();
    let paint = |args: &[&str]| {
        output(
            env.cmd()
                .args(["--no-rc", "--color", "always", "--echo"])
                .args(args)
                .arg("1"),
        )
    };
    // The default theme, and a built-in one by name.
    assert_eq!(paint(&[]).0, "[ 1 ] => \x1b[34m1\x1b[0m\n");
    assert_eq!(
        paint(&["--theme", "catppuccin-mocha"]).0,
        "[ \x1b[38;2;250;179;135m1\x1b[0m ] => \x1b[1;38;2;166;227;161m1\x1b[0m\n"
    );
    // --dump-theme prints a theme that a user can save and edit.
    let (dumped, _, code) = output(env.cmd().arg("--dump-theme"));
    assert_eq!(code, 0);
    assert!(dumped.contains("result = \"blue\""), "{dumped}");
    let (mono, _, _) = output(env.cmd().arg("--dump-theme=mono"));
    assert!(
        mono.starts_with("# rustcalc3 colour theme: mono."),
        "{mono}"
    );
    // A theme in the themes folder, named in the config file. Unset parts keep the default.
    Env::write(
        &env.path("config/rustcalc3/themes/mine.toml"),
        &dumped.replace("result = \"blue\"", "result = \"bold #ff8800\""),
    );
    Env::write(
        &env.path("config/rustcalc3/config.toml"),
        "theme = \"mine\"\n",
    );
    assert_eq!(paint(&[]).0, "[ 1 ] => \x1b[1;38;2;255;136;0m1\x1b[0m\n");
    // --theme wins over the config file.
    assert_eq!(
        paint(&["--theme", "default"]).0,
        "[ 1 ] => \x1b[34m1\x1b[0m\n"
    );
    // Problems in the config file or its theme are warnings; the run goes on.
    Env::write(
        &env.path("config/rustcalc3/themes/mine.toml"),
        "result = \"blurple\"\nbogus = \"red\"\n",
    );
    let (out, err, code) = paint(&[]);
    assert_eq!((out.as_str(), code), ("[ 1 ] => \x1b[34m1\x1b[0m\n", 0));
    assert!(err.contains("unknown style `blurple`"), "{err}");
    assert!(err.contains("unknown part `bogus`"), "{err}");
    Env::write(
        &env.path("config/rustcalc3/config.toml"),
        "theme = \"ghost\"\n",
    );
    let (out, err, code) = paint(&[]);
    assert_eq!((out.as_str(), code), ("[ 1 ] => \x1b[34m1\x1b[0m\n", 0));
    assert!(err.starts_with("warning: unknown theme `ghost`"), "{err}");
    Env::write(&env.path("config/rustcalc3/config.toml"), "theme = [\n");
    let (_, err, code) = paint(&[]);
    assert_eq!(code, 0);
    assert!(err.contains("config.toml: line 1:"), "{err}");
    // A --theme that cannot be used is an error.
    let (_, err, code) = paint(&["--theme", "ghost"]);
    assert_eq!(code, 2);
    assert!(err.contains("error: unknown theme `ghost`"), "{err}");
    assert_eq!(output(env.cmd().arg("--dump-theme=ghost")).2, 2);
    // The config template sets nothing.
    std::fs::remove_file(env.path("config/rustcalc3/config.toml")).unwrap();
    assert_eq!(output(env.cmd().arg("--init")).2, 0);
    assert_eq!(paint(&[]).1, "", "the template sets nothing");
}

/// One-shot and script output for programs (not a terminal) and with `--echo` (spec §5.2, §5.6).
#[test]
fn echo_modes_and_plain_values() {
    let env = Env::new();
    let one = |args: &[&str]| output(env.cmd().arg("--no-rc").args(args));
    // Into a pipe, `auto` prints the plain value: no `≈`, no exact form, units kept.
    assert_eq!(one(&["2/3"]).0, "0.6666666667\n");
    assert_eq!(one(&["sqrt 8"]).0, "2.828427125\n");
    assert_eq!(one(&["3 cm * 3 cm * pi"]).0, "28.27433388 cm²\n");
    assert_eq!(one(&["255 to hex"]).0, "0xff\n");
    assert_eq!(one(&["3 h to 30 min"]).0, "6 × 30 min\n");
    let (out, err, code) = one(&["sqrt 2 + sqrt 3 == sqrt(5 + 2 sqrt 6)"]);
    assert_eq!((out.as_str(), code), ("1\n", 0));
    assert!(
        err.contains("note: decided by comparing 100 digits"),
        "{err}"
    );
    // --echo alone means always; the expression after it is not its value.
    assert_eq!(one(&["--echo", "2/3"]).0, "[ 2 ÷ 3 ] => ≈ 0.6666666667\n");
    assert_eq!(
        one(&["--echo=always", "sqrt 8"]).0,
        "[ √(8) ] => 2√2 ≈ 2.828427125\n"
    );
    assert_eq!(
        one(&["--echo", ":set precision 4"]).0,
        "[ :set precision 4 ] => display.precision = 4\n"
    );
    assert_eq!(one(&["--echo=never", "2/3"]).0, "0.6666666667\n");
    assert_eq!(one(&["--echo=auto", "2/3"]).0, "0.6666666667\n");
    // The last of --echo and --no-echo wins.
    assert_eq!(one(&["--echo", "--no-echo", "2/3"]).0, "0.6666666667\n");
    assert_eq!(
        one(&["--no-echo", "--echo", "2/3"]).0,
        "[ 2 ÷ 3 ] => ≈ 0.6666666667\n"
    );
    assert_eq!(one(&["--echo=sometimes", "1"]).2, 2);
    // Script mode into a pipe: plain values.
    assert_eq!(
        output(env.cmd().arg("--no-rc").write_stdin("// c\n2/3\nsqrt 8\n")).0,
        "0.6666666667\n2.828427125\n"
    );
}

#[test]
fn one_shot_spec_5_6() {
    let env = Env::new();
    assert_eq!(
        output(env.cmd().arg("2 + 3 × 4")),
        ("14\n".into(), String::new(), 0)
    );
    assert_eq!(
        output(env.cmd().args(["2", "+", "3", "*", "4"])),
        ("14\n".into(), String::new(), 0)
    );
    // An expression may start with a negative number, or with anything after `--`; later
    // words are never options.
    assert_eq!(output(env.cmd().args(["-5", "+", "1"])).0, "-4\n");
    assert_eq!(output(env.cmd().args(["--", "-pi"])).0, "-3.141592654\n");
    assert_eq!(output(env.cmd().args(["2", "-", "-3"])).0, "5\n");
    // A whole block in one argument.
    assert_eq!(output(env.cmd().arg("{ $s = 2; $s^2 }")).0, "4\n");
    // Definitions and lists print as in the REPL.
    assert_eq!(output(env.cmd().arg("#f $x = $x")).0, "[ #f($x) = $x ]\n");
    assert_eq!(output(env.cmd().arg("$")).0, "No variables\n");
    // A failure: the diagnostic on stderr, exit code 1.
    assert_eq!(
        output(env.cmd().arg("1/0")),
        (
            String::new(),
            "error: division by zero\n  1/0\n  ^^^\n".into(),
            1
        )
    );
    // A note goes to stderr; the exit code is still 0 (spec §6.4).
    assert_eq!(
        output(env.cmd().arg("sqrt 2 + sqrt 3 == sqrt(5 + 2 sqrt 6)")),
        (
            "1\n".into(),
            "  note: decided by comparing 100 digits\n".into(),
            0
        )
    );
}

#[test]
fn options() {
    let env = Env::new();
    assert_eq!(
        output(env.cmd().args(["--precision", "4", "pi"])).0,
        "3.142\n"
    );
    let strict = output(
        env.cmd()
            .args(["--set", "compare=strict", "sin(1)^2 + cos(1)^2 == 1"]),
    );
    assert_eq!(strict.2, 1);
    assert!(strict.1.starts_with("error: cannot decide"));
    let a = output(env.cmd().args(["--seed", "7", "randi(1, 1000000)"]));
    let b = output(env.cmd().args(["--seed", "7", "randi(1, 1000000)"]));
    assert_eq!(a, b);
    assert_eq!(
        output(env.cmd().args(["--format", "fraction", "1/7 + 1/11"])).0,
        "18/77\n"
    );
    assert_eq!(
        output(env.cmd().args(["--format", "decimal", "1/7 + 1/11"])).0,
        "0.2337662338\n"
    );
    // An option for each common setting, and `--set` for any (spec §5.2).
    let one = |args: &[&str]| output(env.cmd().arg("--no-rc").args(args));
    assert_eq!(one(&["--base", "hex", "255"]).0, "0xff\n");
    assert_eq!(one(&["--base", "3", "1/3"]).0, "3'0.1\n");
    assert_eq!(one(&["--units", "best", "10 A * 230 V"]).0, "2.3 kW\n");
    assert_eq!(one(&["--exponent", "power", "1.5e-7"]).0, "1.5×10⁻⁷\n");
    assert_eq!(one(&["--exponent", "e", "1.5e-7"]).0, "1.5e-7\n");
    assert_eq!(one(&["--complex", "sqrt(-4)"]).0, "2i\n");
    assert_eq!(one(&["sqrt(-4)"]).2, 1);
    assert_eq!(one(&["--polar", "angle", "2i"]).0, "2∠90°\n");
    assert_eq!(
        one(&["--polar", "exp", "conj(2i)"]).0,
        "2 e^(-1.570796327i)\n"
    );
    let undecided = "sin(1)^2 + cos(1)^2 == 1";
    assert_eq!(one(&["--set", "compare=strict", undecided]).2, 1);
    // The last `--set` of a setting wins.
    assert_eq!(
        one(&[
            "--set",
            "compare=strict",
            "--set",
            "compute.compare=tolerant",
            undecided
        ])
        .0,
        "1\n"
    );
    assert!(
        one(&["--set", "compare_digits=10", undecided])
            .1
            .contains("comparing 10 digits")
    );
    assert_eq!(one(&["--set", "exact_digits=300", "2^2000"]).2, 1);
    assert_eq!(one(&["--set", "exact_digits=1_000", "2^2000"]).2, 0);
    // `--set` takes the program's settings too.
    let prompt = one(&["--set", "prompt={n}> ", ":get prompt"]).0;
    assert!(
        prompt.starts_with("repl.prompt = \"{n}>\" (default \""),
        "{prompt}"
    );
    assert!(prompt.contains("\", from option)\n"), "{prompt}");
    // A value or name that `:set` refuses is a usage error.
    let (_, err, code) = one(&["--set", "precision=0", "1"]);
    assert_eq!(code, 2);
    assert_eq!(
        err,
        "error: invalid value for '--set <NAME=VALUE>': display.precision must be between 1 and 1000, got 0\n"
    );
    let (_, err, code) = one(&["--set", "precison=3", "1"]);
    assert_eq!(code, 2);
    assert!(err.contains("unknown setting `precison`"), "{err}");
    let (_, err, code) = one(&["--set", "theme=nord", "1"]);
    assert_eq!(code, 2);
    assert!(err.contains("repl.theme cannot change"), "{err}");
    // Old options are gone.
    assert_eq!(one(&["--max-depth", "50", "1"]).2, 2);
    let (_, err, code) = output(
        env.cmd()
            .args(["--no-rc", "--set", "call_depth=50"])
            .write_stdin("#f $n = if($n == 0, 0, 1 + #f($n - 1))\n#f(100)\n"),
    );
    assert_eq!(code, 1);
    assert!(
        err.contains("recursion limit reached (50 calls deep, limits.call_depth)"),
        "{err}"
    );
    // Options win over settings in the RC file.
    Env::write(
        &env.default_rc(),
        ":set precision 12\n:set format fraction\n:set seed 1\n",
    );
    assert_eq!(
        output(env.cmd().args(["--precision", "4", "pi"])).0,
        "3.142\n"
    );
    assert_eq!(
        output(env.cmd().args(["--format", "decimal", "1/4 + 1/3"])).0,
        "0.583333333333\n"
    );
    assert_eq!(output(env.cmd().arg("1/4 + 1/3")).0, "7/12\n");
    let c = output(env.cmd().args(["--seed", "7", "randi(1, 1000000)"]));
    assert_eq!(a, c);
}

#[test]
fn usage_errors_exit_2() {
    let env = Env::new();
    for args in [
        &["-f", "x", "1"][..],
        &["--precision", "0", "1"],
        &["--precision", "1001", "1"],
        &["--color", "sometimes", "1"],
        &["--format", "frac", "1"],
        &["--base", "37", "1"],
        &["--base", "dex", "1"],
        &["--units", "nope", "1"],
        &["--set", "compare=maybe", "1"],
        &["--set", "compare_digits=9", "1"],
        &["--set", "exact_digits=299", "1"],
        &["--set", "call_depth=0", "1"],
        &["--set", "nope=1", "1"],
        &["--set", "precision", "1"],
        &["--compare", "strict", "1"],
        &["--seed", "-1", "1"],
        &["--bogus"],
    ] {
        let (_, err, code) = output(env.cmd().args(args));
        assert_eq!(code, 2, "{args:?}: {err}");
        assert_ne!(err, "");
    }
    let (out, _, code) = output(env.cmd().arg("--help"));
    assert_eq!(code, 0);
    assert!(out.contains("single quotes"), "{out}");
    let (out, _, code) = output(env.cmd().arg("-V"));
    assert_eq!(code, 0);
    assert!(out.starts_with("rustcalc3 "));
}

#[test]
fn script_mode_spec_5_4() {
    let env = Env::new();
    // stdin that is not a terminal is a script.
    assert_eq!(
        output(env.cmd().arg("--no-rc").write_stdin("$r = 2\npi $r^2\n")),
        ("2\n12.56637061\n".into(), String::new(), 0)
    );
    // Errors have FILE:LINE:, running continues, the exit code is 1.
    let file = env.path("calc.txt");
    Env::write(&file, "1\n$nope\n{ $a = 2\n  $a × 3 }\n");
    let name = file.display().to_string();
    assert_eq!(
        output(env.cmd().arg("-f").arg(&file)),
        (
            "1\n6\n".into(),
            format!("{name}:2: error: unknown variable `$nope`\n  $nope\n  ^^^^^\n"),
            1
        )
    );
    assert_eq!(
        output(
            env.cmd()
                .args(["-f", "-", "--echo"])
                .write_stdin("$a = 1\n#f = 2\n")
        ),
        ("[ $a = 1 ] => 1\n[ #f() = 2 ]\n".into(), String::new(), 0)
    );
    let (_, err, code) = output(env.cmd().write_stdin("1/0"));
    assert_eq!(code, 1);
    assert!(err.starts_with("stdin:1: error: division by zero"), "{err}");
    // A script file that cannot be read.
    let (_, err, code) = output(env.cmd().arg("-f").arg(env.path("missing")));
    assert_eq!(code, 2);
    assert!(err.starts_with("error: cannot read"), "{err}");
}

#[test]
fn rc_file_spec_5_5() {
    let env = Env::new();
    // A missing default file is silent.
    assert_eq!(output(env.cmd().arg("1")), ("1\n".into(), String::new(), 0));
    // The default file runs in one-shot mode, silently; its errors go to stderr as rc:LINE:
    // and do not change the exit code.
    Env::write(
        &env.default_rc(),
        "// constants\n$g = 9.80665\n#fall $t = $g $t^2 / 2\n$oops\n",
    );
    let (out, err, code) = output(env.cmd().arg("#fall(2)"));
    assert_eq!((out.as_str(), code), ("19.6133\n", 0));
    assert!(
        err.starts_with("rc:4: error: unknown variable `$oops`"),
        "{err}"
    );
    // It also runs in script mode.
    assert_eq!(output(env.cmd().write_stdin("$g\n")).0, "9.80665\n");
    // --no-rc turns it off.
    assert_eq!(output(env.cmd().args(["--no-rc", "$g"])).2, 1);
    // --rc and RUSTCALC3_RC name another file; --rc wins.
    let named = env.path("other-rc");
    Env::write(&named, "$g = 10\n");
    assert_eq!(
        output(env.cmd().arg("--rc").arg(&named).arg("$g")).0,
        "10\n"
    );
    assert_eq!(
        output(env.cmd().env("RUSTCALC3_RC", &named).arg("$g")).0,
        "10\n"
    );
    assert_eq!(
        output(
            env.cmd()
                .env("RUSTCALC3_RC", env.path("nowhere"))
                .arg("--rc")
                .arg(&named)
                .arg("$g")
        )
        .0,
        "10\n"
    );
    // A named file that does not exist is an error.
    let (_, err, code) = output(env.cmd().arg("--rc").arg(env.path("nowhere")).arg("1"));
    assert_eq!(code, 2);
    assert!(err.starts_with("error: cannot read RC file"), "{err}");
    let (_, _, code) = output(env.cmd().env("RUSTCALC3_RC", env.path("nowhere")).arg("1"));
    assert_eq!(code, 2);
    // :quit stops reading the RC file.
    Env::write(&named, "$a = 1\n:quit\n$a = 2\n");
    assert_eq!(output(env.cmd().arg("--rc").arg(&named).arg("$a")).0, "1\n");
}

/// `--init` and `--init=overwrite` (spec §5.1).
#[test]
fn init() {
    let env = Env::new();
    let rc = env.default_rc();
    let config = rc.with_file_name("config.toml");
    let lines = |out: String| out.lines().map(str::to_owned).collect::<Vec<_>>();
    let (out, err, code) = output(env.cmd().arg("--init"));
    assert_eq!((err.as_str(), code), ("", 0));
    assert_eq!(
        lines(out),
        [
            format!("created {}", rc.display()),
            format!("created {}", config.display())
        ]
    );
    let text = std::fs::read_to_string(&rc).unwrap();
    assert!(text.lines().all(|l| l.starts_with("//")), "{text}");
    // The templates run cleanly.
    assert_eq!(output(env.cmd().arg("1")), ("1\n".into(), String::new(), 0));
    // Existing files are kept.
    std::fs::write(&rc, "$x = 1\n").unwrap();
    let (out, _, code) = output(env.cmd().arg("--init"));
    assert_eq!(code, 0);
    assert_eq!(
        lines(out),
        [
            format!("exists {}", rc.display()),
            format!("exists {}", config.display())
        ]
    );
    assert_eq!(std::fs::read_to_string(&rc).unwrap(), "$x = 1\n");
    // --init=overwrite replaces a changed file and keeps it as .bak; an unchanged one is left.
    let (out, _, code) = output(env.cmd().arg("--init=overwrite"));
    assert_eq!(code, 0);
    let backup = rc.with_file_name("rc.bak");
    assert_eq!(
        lines(out),
        [
            format!("replaced {} (old file: {})", rc.display(), backup.display()),
            format!("unchanged {}", config.display())
        ]
    );
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), "$x = 1\n");
    assert_eq!(std::fs::read_to_string(&rc).unwrap(), text);
    assert!(!config.with_file_name("config.toml.bak").exists());
    // With --rc, the RC template goes there.
    let named = env.path("sub/my-rc");
    let (out, _, code) = output(env.cmd().arg("--init").arg("--rc").arg(&named));
    assert_eq!(code, 0);
    assert_eq!(lines(out)[0], format!("created {}", named.display()));
    assert!(named.exists());
    // The old flags are gone, and a mode must follow `=`.
    assert_eq!(output(env.cmd().arg("--init-rc")).2, 2);
    assert_eq!(output(env.cmd().arg("--init=all")).2, 2);
}

#[test]
fn colour_spec_5_7() {
    let env = Env::new();
    let (out, err, _) = output(
        env.cmd()
            .args(["--color", "always", "--no-rc", "-f", "-", "--echo"])
            .write_stdin("1 + 1\n1/0\n"),
    );
    assert!(out.contains('\x1b'), "{out:?}");
    assert!(err.contains("\x1b[1;31merror"), "{err:?}");
    // NO_COLOR does not override --color always; it turns off auto.
    let (out, _, _) = output(
        env.cmd()
            .env("NO_COLOR", "1")
            .args(["--color", "always", "1"]),
    );
    assert!(out.contains('\x1b'));
    // Not a terminal, or never: exactly the plain text.
    for args in [
        &["--color", "never", "1"][..],
        &["--color", "auto", "1"],
        &["1"],
    ] {
        assert_eq!(output(env.cmd().args(args)).0, "1\n");
    }
}

/// Every script in `examples/` runs without an error.
#[test]
fn examples_run_cleanly() {
    let env = Env::new();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut count = 0;
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "calc") {
            continue;
        }
        count += 1;
        let (out, err, code) = output(env.cmd().args(["--no-rc", "--echo", "-f"]).arg(&path));
        assert_eq!(code, 0, "{}: {err}", path.display());
        assert!(!err.contains("error"), "{}: {err}", path.display());
        assert_ne!(out, "");
    }
    assert!(count >= 4, "found {count} examples");
}

/// `:load` (spec §5.11): paths, nesting, errors, loops and the summary line.
#[test]
fn load_files() {
    let env = Env::new();
    Env::write(&env.path("lib/consts.calc"), "// constants\n$g = 9.8\n");
    // A relative path in a loaded file starts from that file's folder.
    Env::write(
        &env.path("lib/funcs.calc"),
        ":load consts.calc\n#fall $t = $g $t^2 / 2\n",
    );
    Env::write(&env.path("lib/bad.calc"), "1\n1/0\n2\n");
    Env::write(&env.path("lib/loop.calc"), ":load ../lib/loop.calc\n");
    Env::write(&env.path("lib/quits.calc"), "$q = 1\n:quit\n$q = 2\n");
    Env::write(
        &env.path("work/main.calc"),
        ":load ../lib/funcs.calc\n#fall(2)\n:load ../lib/quits.calc\n$q\n",
    );

    // A script: relative to the script's folder, whatever the current folder is. `:quit` in a
    // loaded file stops only that file.
    let (out, err, code) = output(
        env.cmd()
            .args(["--no-rc", "--file"])
            .arg(env.path("work/main.calc"))
            .current_dir(env.path("")),
    );
    assert_eq!(
        (out.as_str(), err.as_str(), code),
        ("9.8\n19.6\n1\n1\n", "", 0)
    );

    // With echo: the statements as in script mode, then a summary on stderr.
    let (out, err, code) = output(
        env.cmd()
            .args(["--no-rc", "--echo", ":load lib/funcs.calc"])
            .current_dir(env.path("")),
    );
    assert_eq!(code, 0);
    assert_eq!(
        out,
        "// constants\n[ $g = 9.8 ] => 9.8\n[ #fall($t) = $g × $t² ÷ 2 ]\n"
    );
    // The nested file's path is joined to its folder, with the system's separator.
    let consts = Path::new("lib").join("consts.calc");
    assert_eq!(
        err,
        format!(
            "loaded {}: 1 statement\nloaded lib/funcs.calc: 2 statements\n",
            consts.display()
        )
    );

    // Errors in a loaded file have its name and line; the rest of it still runs.
    let (out, err, code) = output(
        env.cmd()
            .args(["--no-rc", ":load ~/lib/bad.calc"])
            .current_dir(env.path("")),
    );
    let bad = env.path("lib/bad.calc");
    assert_eq!(code, 1);
    assert_eq!(out, "1\n2\n");
    assert!(
        err.starts_with(&format!("{}:2: error: division by zero", bad.display())),
        "{err}"
    );

    // A file that cannot be read, and a loop, are errors of the command.
    let (_, err, code) = output(
        env.cmd()
            .args(["--no-rc", ":load nope.calc"])
            .current_dir(env.path("")),
    );
    assert_eq!(code, 1);
    assert!(
        err.starts_with("error: cannot read nope.calc: No such file or directory\n  :load nope.calc\n        ^^^^^^^^^"),
        "{err}"
    );
    let (_, err, code) = output(
        env.cmd()
            .args(["--no-rc", ":load lib/loop.calc"])
            .current_dir(env.path("")),
    );
    assert_eq!(code, 1);
    assert!(err.contains("loop.calc:1: error: "), "{err}");
    assert!(err.contains("is already being loaded"), "{err}");
    assert!(err.contains("hint: a file cannot load itself"), "{err}");
}

/// `:version`, `:about`, `:clear` and `:reset` (spec §3.9).
#[test]
fn version_about_clear_reset() {
    let env = Env::new();
    let version = format!("rustcalc3 {} (", env!("CARGO_PKG_VERSION"));
    let (out, err, code) = output(env.cmd().args(["--no-rc", ":version"]));
    assert_eq!((err.as_str(), code), ("", 0));
    assert!(out.starts_with(&version) && out.ends_with(")\n"), "{out}");
    let (out, _, code) = output(env.cmd().args(["--no-rc", ":about"]));
    assert_eq!(code, 0);
    assert!(
        out.contains("https://github.com/George-lewis/rustcalc3"),
        "{out}"
    );
    // How it was built: the target and the allocator at least.
    let built = out
        .lines()
        .find(|l| l.starts_with("Built "))
        .unwrap_or_default();
    assert!(
        built.contains(" for ") && built.contains("allocator") || built.contains("jemalloc"),
        "{out}"
    );
    // With echo, as command output.
    let (out, _, _) = output(env.cmd().args(["--no-rc", "--echo", ":version"]));
    assert!(
        out.starts_with(&format!("[ :version ] => {version}")),
        "{out}"
    );
    // Not a terminal: :clear writes nothing.
    assert_eq!(
        output(env.cmd().args(["--no-rc", ":clear"])),
        (String::new(), String::new(), 0)
    );
    assert_eq!(output(env.cmd().args(["--no-rc", ":clear now"])).2, 1);
    // :reset removes variables and functions.
    let (out, err, code) = output(env.cmd().arg("--no-rc").write_stdin("$a = 1\n:reset\n$a\n"));
    assert_eq!((out.as_str(), code), ("1\nReset\n", 1));
    assert!(err.contains("unknown variable"), "{err}");
}
