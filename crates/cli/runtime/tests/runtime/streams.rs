// SPDX-License-Identifier: Apache-2.0
//! The streams that the tests write on: one that refuses every write.

use std::io::{self, Write};

/// A stream that refuses every write, as a pipe whose reader has gone does.
pub(crate) struct Gone;

impl Write for Gone {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::ErrorKind::BrokenPipe.into())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
