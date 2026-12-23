#!/usr/bin/env bash
# Makes a profile for profile-guided optimisation (PGO) of rustcalc3.
#
# Usage: benches/pgo/profile.sh TARGET OUT.profdata
#
# Builds an instrumented rustcalc3 for TARGET with the dist profile, runs it on
# benches/pgo/train.calc, the spec transcript inputs and a one-shot expression, and merges
# what it recorded into OUT.profdata. TARGET must run on this machine. Prints the profile's
# path as rustc wants it; build with it like this:
#   RUSTFLAGS="-Cprofile-use=PATH" cargo build --profile dist --target TARGET
# Any RUSTFLAGS already set are kept for the instrumented build, so that it matches the real
# one. Needs the llvm-tools rustup component (for llvm-profdata). Works in Git Bash too.
set -euo pipefail
target=$1
out=$2
root=$(cd "$(dirname "$0")/../.." && pwd)
work=$root/target/pgo

# rustc on Windows wants C:/... paths, not Git Bash's /c/...
native() {
  if command -v cygpath >/dev/null; then cygpath -m "$1"; else printf '%s\n' "$1"; fi
}

rm -rf "$work/raw"
mkdir -p "$work/raw" "$(dirname "$out")"
out=$(cd "$(dirname "$out")" && pwd)/$(basename "$out")

# --target keeps the instrumentation out of build scripts and proc macros.
flags=${RUSTFLAGS:-}
# With a static glibc, the instrumentation keeps alive termios wrappers that the real build
# drops, and the libc crate links those functions by versioned name (cfsetspeed@GLIBC_2.2.5),
# which a static glibc does not have. The training never calls them: alias each to the
# plain symbol so that the instrumented build still links, statically like the real one.
case "$target:$flags" in
  *-linux-gnu*:*+crt-static*)
    case "$target" in
      x86_64-*) version=GLIBC_2.2.5 ;;
      aarch64-*) version=GLIBC_2.17 ;;
      *) echo "profile.sh: no termios symbol version known for $target" >&2; exit 1 ;;
    esac
    for f in cfgetispeed cfgetospeed cfsetispeed cfsetospeed cfsetspeed; do
      # -u: GNU ld only takes a symbol from libc.a for --defsym if something needs it.
      flags="$flags -Clink-arg=-Wl,-u,$f -Clink-arg=-Wl,--defsym=\"$f@$version\"=$f"
    done
    ;;
esac
RUSTFLAGS="$flags -Cprofile-generate=$(native "$work/raw")" \
  CARGO_TARGET_DIR=$work/build \
  cargo build --profile dist --locked --target "$target" -p rustcalc3 >&2
bin=$work/build/$target/dist/rustcalc3
[ -e "$bin" ] || bin=$bin.exe

# Errors in the inputs are deliberate (they train the diagnostic paths), so exit codes are
# ignored.
"$bin" --no-rc -f "$root/benches/pgo/train.calc" >/dev/null 2>&1 || true
sed -n 's/^> //p' "$root"/docs/spec/*.md >"$work/spec.calc"
"$bin" --no-rc -f "$work/spec.calc" >/dev/null 2>&1 || true
"$bin" --no-rc -- '1+1' >/dev/null 2>&1 || true

profdata=$(find "$(rustc --print sysroot)" -name 'llvm-profdata*' -type f | head -n 1)
"$profdata" merge -o "$(native "$out")" "$(native "$work/raw")"
native "$out"
