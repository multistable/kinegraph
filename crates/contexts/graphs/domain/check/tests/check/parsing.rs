// SPDX-License-Identifier: Apache-2.0
//! What the checks share: a text parsed as a file's, and the findings that refuse one.

use kinegraph_check::{Finding, Location, Pointer, parse};

/// The name of the file that each text is given as.
pub(crate) const FILE: &str = "flows/refund.json";

/// Returns the findings that refuse `text`, parsed as the text of [`FILE`].
pub(crate) fn refused(text: &str) -> Vec<Finding> {
    parse(text, Some(FILE)).unwrap_err()
}

/// Returns a finding of [`FILE`] at `at`, written at `line` and `column`.
pub(crate) fn finding(at: &str, line: usize, column: usize, message: &str) -> Finding {
    Finding {
        at: pointer(at),
        location: Some(Location {
            file: FILE.to_owned(),
            line,
            column,
        }),
        message: message.to_owned(),
    }
}

/// Returns the pointer that RFC 6901 writes as `written`, whose keys hold neither `~` nor `/`.
pub(crate) fn pointer(written: &str) -> Pointer {
    written
        .split('/')
        .skip(1)
        .fold(Pointer::root(), |at, step| match step.parse::<usize>() {
            Ok(index) => at.index(index),
            Err(_) => at.key(step),
        })
}
