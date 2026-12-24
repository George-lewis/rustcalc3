//! Transcript conformance tests (docs/design/testing.md §1).
//!
//! Every fenced block in `docs/spec/*.md` and `README.md` whose first line starts with `> ` is a
//! transcript. Transcripts are read straight from the Markdown, so the docs and the tests cannot
//! drift apart. A block directly after the line `<!-- not tested -->` is skipped: use it for an
//! example that needs the terminal program, such as `:load` of a file. Each one runs in a new session (default settings, seed 0) and its output must match
//! exactly.
//!
//! Transcripts that a later stage of the implementation plan will make pass are listed in
//! `tests/spec/pending.txt`. The test fails if a transcript fails and is not pending, if a pending
//! transcript passes (so the list cannot go stale), or if the list names a transcript that does
//! not exist.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use rustcalc3_core::Outcome;
use rustcalc3_core::text::{
    command_output, format_command, format_diagnostic, format_note, format_outcome,
};
use rustcalc3_core::{Config, Session, echo, unknown_command};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// One statement of a transcript and the output expected for it.
struct Step {
    input: String,
    expected: String,
}

struct Transcript {
    /// `<file> §<section> #<n>`: the n-th transcript in that section.
    id: String,
    steps: Vec<Step>,
}

/// The line before a fenced block that is not run as a transcript.
const NOT_TESTED: &str = "<!-- not tested -->";

fn spec_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/spec")
}

fn readme() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../README.md")
}

/// The text of a Markdown heading line in quotes, such as `"Complex numbers"`, for files whose
/// headings have no numbers.
fn heading_text(line: &str) -> Option<String> {
    let rest = line.trim_start_matches('#');
    (rest.len() != line.len() && rest.starts_with(' ')).then(|| format!("\"{}\"", rest.trim()))
}

/// The section number of a Markdown heading line, such as `3.2.1` for `### 3.2.1 Result format`.
fn heading_number(line: &str) -> Option<String> {
    let rest = line.trim_start_matches('#');
    if rest.len() == line.len() || !rest.starts_with(' ') {
        return None;
    }
    let word = rest.split_whitespace().next()?;
    let number = word.trim_end_matches('.');
    if !number.is_empty() && number.chars().all(|c| c.is_ascii_digit() || c == '.') {
        Some(number.to_owned())
    } else {
        None
    }
}

fn parse_steps(lines: &[&str]) -> Vec<Step> {
    let mut steps: Vec<Step> = Vec::new();
    let mut in_input = false;
    for line in lines {
        if let Some(input) = line.strip_prefix("> ") {
            steps.push(Step {
                input: input.to_owned(),
                expected: String::new(),
            });
            in_input = true;
            continue;
        }
        let step = steps.last_mut().expect("a transcript starts with `> `");
        if in_input && let Some(more) = line.strip_prefix("... ") {
            // A continuation line of a block (spec §2.1, §5.3).
            step.input.push('\n');
            step.input.push_str(more);
            continue;
        }
        in_input = false;
        if !step.expected.is_empty() {
            step.expected.push('\n');
        }
        step.expected.push_str(line);
    }
    steps
}

/// The transcripts of one Markdown file. Each is named by the section it is in: the heading's
/// number (`§3.2.1`), or with `numbered` false, its text (`§"Complex numbers"`).
fn extract(file_name: &str, markdown: &str, numbered: bool) -> Vec<Transcript> {
    let mut transcripts = Vec::new();
    let mut section = String::from("0");
    let mut count_in_section: BTreeMap<String, usize> = BTreeMap::new();
    let mut block: Option<Vec<&str>> = None;
    let mut skip = false;
    let mut previous = "";
    for line in markdown.lines() {
        if line.trim_start().starts_with("```") {
            match block.take() {
                None => {
                    skip = previous.trim() == NOT_TESTED;
                    block = Some(Vec::new());
                }
                Some(lines) => {
                    if !skip && lines.first().is_some_and(|l| l.starts_with("> ")) {
                        let n = count_in_section.entry(section.clone()).or_default();
                        *n += 1;
                        transcripts.push(Transcript {
                            id: format!("{file_name} §{section} #{n}"),
                            steps: parse_steps(&lines),
                        });
                    }
                }
            }
            continue;
        }
        if let Some(lines) = &mut block {
            lines.push(line);
            continue;
        }
        let heading = if numbered {
            heading_number(line)
        } else {
            heading_text(line)
        };
        if let Some(heading) = heading {
            section = heading;
        }
        previous = line;
    }
    assert!(block.is_none(), "{file_name}: a fenced block is not closed");
    transcripts
}

fn all_transcripts() -> Vec<Transcript> {
    let mut files: Vec<_> = std::fs::read_dir(spec_dir())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "md"))
        .collect();
    files.sort();
    files
        .iter()
        .flat_map(|path| {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            extract(&name, &std::fs::read_to_string(path).unwrap(), true)
        })
        .chain(extract(
            "README.md",
            &std::fs::read_to_string(readme()).unwrap(),
            false,
        ))
        .collect()
}

/// Runs a transcript. Returns `None` if it passes, or a description of the first difference.
fn run(transcript: &Transcript) -> Option<String> {
    let mut session = Session::new(Config {
        seed: Some(0),
        ..Config::default()
    });
    for step in &transcript.steps {
        // stdout, then the note that the CLI prints on stderr (spec §6.4).
        let result = session.execute(&step.input);
        let output = result.as_ref().ok().and_then(command_output);
        let actual = match result {
            // A command is shown before its output, as in the REPL (spec §5.6).
            Ok(_) if output.is_some() => format_command(&step.input, &output.unwrap_or_default()),
            // The session passes other commands to the program; one it does not know is an
            // unknown command (spec §3.9).
            Ok(Outcome::Command {
                name, name_span, ..
            }) => format_diagnostic(&unknown_command(&name, name_span, &[]), &step.input),
            Ok(outcome) => match format_note(&outcome) {
                Some(note) => format!("{}\n{note}", format_outcome(&outcome)),
                None => format_outcome(&outcome),
            },
            Err(diagnostic) => format_diagnostic(&diagnostic, &step.input),
        };
        if actual != step.expected {
            return Some(format!(
                "> {}\n--- expected\n{}\n--- actual\n{}",
                step.input, step.expected, actual
            ));
        }
    }
    None
}

/// `tests/spec/pending.txt`: lines of `<stage> <transcript id>`. A line that starts with `#` is a
/// comment (ids contain `#`, so comments cannot follow an entry).
fn pending() -> BTreeMap<String, u32> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spec/pending.txt");
    let text = std::fs::read_to_string(path).unwrap();
    let mut map = BTreeMap::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (stage, id) = line
            .split_once(' ')
            .unwrap_or_else(|| panic!("pending.txt:{}: expected `<stage> <id>`", i + 1));
        let stage = stage
            .parse()
            .unwrap_or_else(|_| panic!("pending.txt:{}: bad stage `{stage}`", i + 1));
        assert!(
            map.insert(id.trim().to_owned(), stage).is_none(),
            "pending.txt:{}: `{id}` is listed twice",
            i + 1
        );
    }
    map
}

#[test]
fn spec_transcripts() {
    let transcripts = all_transcripts();
    assert!(!transcripts.is_empty(), "no transcripts found in docs/spec");
    let mut pending = pending();

    let mut failures = String::new();
    let mut unexpected_passes = Vec::new();
    let mut passed = 0;
    let mut pending_by_stage: BTreeMap<u32, usize> = BTreeMap::new();

    for transcript in &transcripts {
        let result = run(transcript);
        match (pending.remove(&transcript.id), result) {
            (None, None) => passed += 1,
            (None, Some(diff)) => {
                writeln!(failures, "FAIL {}\n{diff}\n", transcript.id).unwrap();
            }
            (Some(_), None) => unexpected_passes.push(transcript.id.clone()),
            (Some(stage), Some(_)) => *pending_by_stage.entry(stage).or_default() += 1,
        }
    }

    eprintln!(
        "spec transcripts: {} total, {passed} passing, pending by stage: {pending_by_stage:?}",
        transcripts.len()
    );

    let mut problems = failures;
    for id in &unexpected_passes {
        writeln!(
            problems,
            "PASSES BUT IS PENDING (remove it from pending.txt): {id}"
        )
        .unwrap();
    }
    for id in pending.keys() {
        writeln!(
            problems,
            "PENDING BUT NOT FOUND (remove it from pending.txt): {id}"
        )
        .unwrap();
    }
    assert!(problems.is_empty(), "\n{problems}");
}

/// Stage 2 of the implementation plan: every echo in the spec matches, ignoring the value; and
/// every syntax error in the spec is reported as shown. Parsing does not depend on the session
/// (spec G2), so each statement is checked on its own.
#[test]
fn spec_echoes_and_syntax_errors() {
    let mut failures = Vec::new();
    let mut checked = (0, 0);
    for transcript in all_transcripts() {
        for step in &transcript.steps {
            let first = step.expected.lines().next().unwrap_or("");
            match echo(&step.input) {
                Ok(Some(rendered)) => {
                    let Some(inside) = first.strip_prefix("[ ") else {
                        continue; // an evaluation error, or the output of a command
                    };
                    let expected = inside
                        .split_once(" ] => ")
                        .map(|(e, _)| e)
                        .or_else(|| inside.strip_suffix(" ]"))
                        .unwrap_or(inside);
                    checked.0 += 1;
                    if rendered.to_string() != expected {
                        failures.push(format!(
                            "{}: `{}`\n    expected [ {expected} ]\n    got      [ {rendered} ]",
                            transcript.id, step.input
                        ));
                    }
                }
                Ok(None) => {}
                Err(diagnostic) => {
                    checked.1 += 1;
                    let got = format_diagnostic(&diagnostic, &step.input);
                    if got != step.expected {
                        failures.push(format!(
                            "{}: `{}`\n    expected:\n{}\n    got:\n{got}",
                            transcript.id, step.input, step.expected
                        ));
                    }
                }
            }
        }
    }
    eprintln!(
        "spec echoes: {} checked; syntax errors: {} checked",
        checked.0, checked.1
    );
    assert!(
        failures.is_empty(),
        "{} mismatches:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn readme_sections_and_skipped_blocks() {
    let markdown = "## Basics\n\n```\n> 1 + 1\n[ 1 + 1 ] => 2\n```\n\n<!-- not tested -->\n```\n> :load f\n```\n\n```\n> 2\n[ 2 ] => 2\n```\n";
    let ids: Vec<_> = extract("README.md", markdown, false)
        .into_iter()
        .map(|t| t.id)
        .collect();
    assert_eq!(
        ids,
        [r#"README.md §"Basics" #1"#, r#"README.md §"Basics" #2"#]
    );
}

#[test]
fn transcript_ids_are_unique() {
    let mut seen = std::collections::BTreeSet::new();
    for t in all_transcripts() {
        assert!(
            seen.insert(t.id.clone()),
            "duplicate transcript id {}",
            t.id
        );
    }
}

#[test]
fn parse_steps_handles_continuation_and_multi_line_output() {
    let lines = [
        "> #f $a = {",
        "...     $a",
        "... }",
        "[ #f($a) = { $a } ]",
        "> 1/0",
        "error: division by zero",
        "  1/0",
        "  ^^^",
    ];
    let steps = parse_steps(&lines);
    assert_eq!(steps.len(), 2);
    assert_eq!(steps[0].input, "#f $a = {\n    $a\n}");
    assert_eq!(steps[0].expected, "[ #f($a) = { $a } ]");
    assert_eq!(steps[1].expected, "error: division by zero\n  1/0\n  ^^^");
}

/// Prints every transcript id; used to build `pending.txt`.
/// Run with `cargo test --test spec_transcripts list_ids -- --ignored --nocapture`.
#[test]
#[ignore = "helper, not a check"]
fn list_ids() {
    for t in all_transcripts() {
        println!("{}", t.id);
    }
}
