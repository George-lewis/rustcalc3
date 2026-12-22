//! Build details for `:version` (spec §3.9): the target, and the git commit when the source
//! is a git checkout. A build from a source archive has no commit, and `:version` leaves it out.

use std::process::Command;

fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    let text = String::from_utf8(out.stdout).ok()?.trim().to_owned();
    (out.status.success() && !text.is_empty()).then_some(text)
}

fn main() {
    let target = std::env::var("TARGET").unwrap_or_default();
    println!("cargo:rustc-env=RUSTCALC3_TARGET={target}");

    let commit = git(&["log", "-1", "--format=%h %cs", "--abbrev=9"]).unwrap_or_default();
    println!("cargo:rustc-env=RUSTCALC3_COMMIT={commit}");

    // Build again when HEAD moves: a new commit, or another branch.
    if let Some(dir) = git(&["rev-parse", "--absolute-git-dir"]) {
        println!("cargo:rerun-if-changed={dir}/HEAD");
        if let Some(head) = git(&["symbolic-ref", "-q", "HEAD"]) {
            println!("cargo:rerun-if-changed={dir}/{head}");
        }
        println!("cargo:rerun-if-changed={dir}/packed-refs");
    }
    println!("cargo:rerun-if-changed=build.rs");
}
