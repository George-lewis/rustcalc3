# Notice: the GNU C Library in the Linux glibc builds

rustcalc3 is licensed under MIT or Apache-2.0 (see `LICENSE-MIT` and `LICENSE-APACHE`).

The Linux glibc release archives (`x86_64-unknown-linux-gnu` and `aarch64-unknown-linux-gnu`)
contain a rustcalc3 binary that is statically linked with the GNU C Library (glibc). glibc is
licensed under the GNU Lesser General Public License, version 2.1 or later. Its text is in
`LGPL-2.1.txt`. The other archives (macOS, Windows and the Linux musl builds) do not contain
glibc.

- The glibc version is the one of the build machine: GitHub's `ubuntu-22.04` runners, glibc 2.35.
  Its source is at <https://sourceware.org/glibc/> and in Ubuntu's `glibc` source package.
- To use rustcalc3 with a different or modified glibc, build it from its source, which is
  available at <https://github.com/George-lewis/rustcalc3>:

  ```sh
  cargo build --release
  ```

  This links against the glibc of your system dynamically. To link a glibc statically, as the
  release does:

  ```sh
  RUSTFLAGS=-Ctarget-feature=+crt-static cargo build --release --target x86_64-unknown-linux-gnu
  ```
