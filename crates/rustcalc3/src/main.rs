//! The `rustcalc3` command-line program (spec chapter 5). Built in stage 7.

use std::process::ExitCode;

fn main() -> ExitCode {
    eprintln!(
        "rustcalc3 {} (core {}): not usable yet",
        env!("CARGO_PKG_VERSION"),
        rustcalc3_core::VERSION
    );
    ExitCode::from(2)
}
