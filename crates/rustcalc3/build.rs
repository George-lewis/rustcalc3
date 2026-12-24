//! Build details for `:version` (spec §3.9): the target, and the git commit when the source
//! is a git checkout. A build from a source archive has no commit, and `:version` leaves it out.
//! Also, for `:about`, how the program was built: the compiler, the C library and whether it is
//! linked statically, and whether profile-guided optimisation was used.

use std::process::Command;

fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    let text = String::from_utf8(out.stdout).ok()?.trim().to_owned();
    (out.status.success() && !text.is_empty()).then_some(text)
}

/// `rustc 1.100.1`, from `rustc -V`.
fn rustc_version() -> String {
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_owned());
    Command::new(rustc)
        .arg("-V")
        .output()
        .ok()
        .and_then(|out| String::from_utf8(out.stdout).ok())
        .and_then(|text| {
            let mut words = text.split_whitespace();
            Some(format!("{} {}", words.next()?, words.next()?))
        })
        .unwrap_or_default()
}

/// The C library: `glibc 2.41 (static)`, `glibc (dynamic)`, `musl (static)`,
/// `the Microsoft C runtime (static)`, `libSystem (dynamic)`; empty on other systems. The version of a static glibc is the build machine's, which is the one linked in;
/// a dynamic one is whatever the system has when the program runs, so it is not given.
fn libc(target: &str, flags: &str) -> String {
    let env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    // Cargo leaves crt-static out of CARGO_CFG_TARGET_FEATURE, so it is read from the flags:
    // musl links statically unless told not to, glibc only when told to.
    let static_crt = if flags.contains("-crt-static") {
        false
    } else {
        flags.contains("+crt-static") || env == "musl"
    };
    let linked = if static_crt { "static" } else { "dynamic" };
    match env.as_str() {
        "gnu" if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") => {
            let native = std::env::var("HOST").as_deref() == Ok(target);
            let version = Command::new("getconf")
                .arg("GNU_LIBC_VERSION")
                .output()
                .ok()
                .and_then(|out| String::from_utf8(out.stdout).ok())
                .filter(|_| native && linked == "static")
                .unwrap_or_default();
            match version.trim().strip_prefix("glibc ") {
                Some(v) => format!("glibc {v} ({linked})"),
                None => format!("glibc ({linked})"),
            }
        }
        "musl" => format!("musl ({linked})"),
        "msvc" => format!("the Microsoft C runtime ({linked})"),
        // macOS has no static C library: libSystem is always linked dynamically.
        _ if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") => {
            "libSystem (dynamic)".to_owned()
        }
        _ => String::new(),
    }
}

fn main() {
    let target = std::env::var("TARGET").unwrap_or_default();
    println!("cargo:rustc-env=RUSTCALC3_TARGET={target}");
    println!("cargo:rustc-env=RUSTCALC3_RUSTC={}", rustc_version());
    let flags = std::env::var("CARGO_ENCODED_RUSTFLAGS").unwrap_or_default();
    println!("cargo:rustc-env=RUSTCALC3_LIBC={}", libc(&target, &flags));
    // -Cprofile-use=FILE, or -C profile-use=FILE as two flags.
    let pgo = flags.split('\x1f').any(|f| f.contains("profile-use="));
    println!(
        "cargo:rustc-env=RUSTCALC3_PGO={}",
        if pgo { "1" } else { "" }
    );
    println!("cargo:rerun-if-env-changed=RUSTFLAGS");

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
