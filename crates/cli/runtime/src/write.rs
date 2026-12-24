// SPDX-License-Identifier: Apache-2.0
//! The one writer of the line: the line as JSON on the stream that the program hands it, with its one line feed, and the exit class that the program ends with (command line §1, §4).
//!
//! The exit is the line's whether or not the stream takes the write: where the system refuses it, as it does to a pipe whose reader has gone, the program exits as the line that it could not write would have, and [`Printed::Refused`] holds what the system said, for the program's one warning on standard error.

use std::io::{self, Write};

use output::{Line, Unwritten};

/// What became of a line that was written.
#[derive(Debug)]
pub enum Printed {
    /// The stream took the line whole.
    Written {
        /// The exit class that the program ends with: the line's.
        exit: u8,
    },
    /// The system refused the write.
    Refused {
        /// The exit class that the program ends with: the line's.
        exit: u8,
        /// What the system said.
        error: io::Error,
    },
}

impl Printed {
    /// Returns the exit class that the program ends with: the line's, whether or not the stream took it.
    #[must_use]
    pub const fn exit(&self) -> u8 {
        match self {
            Self::Written { exit } | Self::Refused { exit, error: _ } => *exit,
        }
    }
}

/// Writes `line` on `out`, and returns what became of it.
///
/// # Errors
///
/// [`Unwritten`] where the line is not written as JSON, or would be past its bound, which is a fault of the program that made it: nothing is written then.
pub fn print(line: &Line, out: &mut impl Write) -> Result<Printed, Unwritten> {
    let text = line.text()?;
    let exit = line.exit_class();
    Ok(
        match out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
            Ok(()) => Printed::Written { exit },
            Err(error) => Printed::Refused { exit, error },
        },
    )
}
