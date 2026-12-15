//! `:copy` (spec §5.3): the terminal's clipboard, through the OSC 52 escape sequence, and the
//! plain text of what a statement printed.

use std::cell::RefCell;
use std::io::{self, Write};

/// The escape sequence that asks the terminal to put `text` on the system clipboard (OSC 52).
/// The terminal must support it; some need it turned on, such as tmux with `set-clipboard on`.
pub(crate) fn osc52(text: &str) -> String {
    format!("\x1b]52;c;{}\x07", base64(text.as_bytes()))
}

fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(TABLE[(n >> (18 - 6 * i)) as usize & 63]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// `text` without terminal escape sequences: colours (`ESC [ … m`) and other controls.
pub(crate) fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\x1b' {
            out.push(c);
            continue;
        }
        match chars.next() {
            // CSI: parameters, then one final character from `@` to `~`.
            Some('[') => {
                for c in chars.by_ref() {
                    if ('@'..='~').contains(&c) {
                        break;
                    }
                }
            }
            // OSC: up to BEL or ESC `\`.
            Some(']') => {
                while let Some(c) = chars.next() {
                    if c == '\x07' {
                        break;
                    }
                    if c == '\x1b' && chars.peek() == Some(&'\\') {
                        chars.next();
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// The plain text of what was kept, without trailing whitespace, unless it is empty.
pub(crate) fn kept_text(kept: &RefCell<Vec<u8>>) -> Option<String> {
    let text = plain(&String::from_utf8_lossy(&kept.take()));
    let text = text.trim_end();
    (!text.is_empty()).then(|| text.to_owned())
}

/// A writer that also keeps what is written, for `:copy`.
pub(crate) struct Tee<'a> {
    pub inner: &'a mut dyn Write,
    pub kept: &'a RefCell<Vec<u8>>,
}

impl Write for Tee<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = self.inner.write(buf)?;
        self.kept.borrow_mut().extend_from_slice(&buf[..n]);
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_and_osc52() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64("π ≈ 3".as_bytes()), "z4Ag4omIIDM=");
        assert_eq!(osc52("hi"), "\x1b]52;c;aGk=\x07");
    }

    #[test]
    fn plain_text() {
        assert_eq!(plain("\x1b[1;32m0.5\x1b[0m"), "0.5");
        assert_eq!(plain("a\x1b]52;c;aGk=\x07b"), "ab");
        assert_eq!(plain("[ π ] => π"), "[ π ] => π");
    }
}
