//! Checks that tables in the code match tables in the spec.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use rustcalc3_core::Kind;
use std::path::Path;

fn spec(file: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/spec")
        .join(file);
    std::fs::read_to_string(path).unwrap()
}

/// The first-column identifiers (in backticks) of the Markdown table under `heading`.
fn first_column(markdown: &str, heading: &str) -> Vec<String> {
    let mut lines = markdown.lines().skip_while(|l| !l.starts_with(heading));
    assert!(lines.next().is_some(), "heading `{heading}` not found");
    lines
        .skip_while(|l| !l.starts_with('|'))
        .take_while(|l| l.starts_with('|'))
        .skip(2) // header and separator
        .map(|row| {
            let cell = row.split('|').nth(1).unwrap().trim();
            cell.trim_matches('`').to_owned()
        })
        .collect()
}

#[test]
fn diagnostic_kinds_match_spec_6_1() {
    let in_spec = first_column(&spec("06-diagnostics.md"), "## 6.1 Kinds");
    let in_code: Vec<String> = Kind::SPEC.iter().map(|k| k.id().to_owned()).collect();
    assert_eq!(
        in_code, in_spec,
        "Kind::SPEC must list the kinds of spec §6.1, in order"
    );
}

#[test]
fn unit_error_kinds_are_in_6_1() {
    let all = first_column(&spec("06-diagnostics.md"), "## 6.1 Kinds");
    for kind in first_column(&spec("07-units.md"), "## 7.10 Errors") {
        assert!(
            all.contains(&kind),
            "§7.10 kind `{kind}` is missing from §6.1"
        );
    }
}
