// SPDX-License-Identifier: Apache-2.0
//! The streams that the tests hand a logger: one whose bytes they read back, and one that refuses its first write.

use std::io::{self, Write};
use std::sync::{Arc, Mutex};

/// A stream whose bytes the test reads back, shared with the logger that writes them.
#[derive(Clone, Default)]
pub(crate) struct Kept(Arc<Mutex<Vec<u8>>>);

impl Kept {
    /// Returns what was written on it, as text.
    pub(crate) fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }
}

impl Write for Kept {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// A stream that refuses its first write, as a pipe whose reader has gone does, and keeps every write after it.
pub(crate) struct RefusedOnce {
    /// Whether it has refused a write.
    refused: bool,
    /// What it keeps.
    kept: Kept,
}

impl RefusedOnce {
    /// Returns the stream, which keeps what it takes in `kept`.
    pub(crate) const fn new(kept: Kept) -> Self {
        Self {
            refused: false,
            kept,
        }
    }
}

impl Write for RefusedOnce {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.refused {
            return self.kept.write(bytes);
        }
        self.refused = true;
        Err(io::Error::from(io::ErrorKind::BrokenPipe))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
