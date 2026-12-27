// SPDX-License-Identifier: Apache-2.0
//! What a program wrote on standard error, as `manifests_not_given`'s `said` holds it (project §7): its lines, each read as `dev`'s `said` reads one, as UTF-8 with U+FFFD for what is not, without its line feed, and carried as a line carries a text that the caller gave; the last of them, as many as fit a refusal's line; and how many it wrote, what it wrote last with no line feed among them.
//!
//! A line is kept as far as its first 513 bytes, which read as at least 129 characters wherever the line is longer, so that its cut, at 128, is that of the whole line. The keeper holds the last lines that fit a refusal's line together, each counted at what it costs in the line that carries it, its text and three bytes more, its two quotes and a comma, so that what it holds stays bounded however much a program writes, empty lines too; the line of the refusal holds as many of them as fit beside its other details.

use std::collections::VecDeque;

use cli_runtime::cut;
use output::Line;

/// How many of a line's first bytes are kept: the most bytes of 128 characters, which a line carries of a text, and one more, so that a longer line is still read as longer than 128.
const LINE_BYTES: usize = 4 * 128 + 1;

/// The lines that a program wrote on standard error, the last of them as many as are kept, with how many it wrote.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Said {
    /// The last lines, in the order written, each without its line feed and carried as a line carries a text that the caller gave.
    pub lines: Vec<String>,
    /// How many lines the program wrote, held at the most that 32 bits hold.
    pub count: u32,
}

/// What a kept line costs in the line that carries it beyond its text: its two quotes and the comma after it.
const CARRYING_BYTES: usize = 3;

/// The keeper of a program's lines as its bytes come.
#[derive(Default)]
pub(crate) struct Keeper {
    /// The first bytes of the line that is being written.
    line: Vec<u8>,
    /// Whether a byte of the line that is being written has come.
    open: bool,
    /// The last lines, each carried.
    kept: VecDeque<String>,
    /// How many bytes the kept lines take in the line that carries them, each its text and [`CARRYING_BYTES`].
    bytes: usize,
    /// How many lines have ended.
    count: u32,
}

impl Keeper {
    /// Takes `bytes`, the next that the program wrote.
    pub(crate) fn heard(&mut self, bytes: &[u8]) {
        let mut parts = bytes.split(|&byte| byte == b'\n').peekable();
        while let Some(part) = parts.next() {
            let room = LINE_BYTES.saturating_sub(self.line.len());
            self.line.extend(part.iter().take(room));
            self.open |= !part.is_empty();
            if parts.peek().is_some() {
                self.ended();
            }
        }
    }

    /// Returns what the program wrote, once it has written all: what it wrote last with no line feed is a line too.
    pub(crate) fn said(mut self) -> Said {
        if self.open {
            self.ended();
        }
        Said {
            lines: self.kept.into(),
            count: self.count,
        }
    }

    /// Ends the line that is being written, and keeps it among the last.
    fn ended(&mut self) {
        let text = cut(&String::from_utf8_lossy(&self.line));
        self.line.clear();
        self.open = false;
        self.count = self.count.saturating_add(1);
        self.bytes = (self.bytes).saturating_add(text.len() + CARRYING_BYTES);
        self.kept.push_back(text);
        while self.bytes > Line::REFUSAL_BYTES {
            let Some(first) = self.kept.pop_front() else {
                break;
            };
            self.bytes = (self.bytes).saturating_sub(first.len() + CARRYING_BYTES);
        }
    }
}
