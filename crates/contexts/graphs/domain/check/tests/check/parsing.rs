// SPDX-License-Identifier: Apache-2.0
//! What the checks share: a text parsed as a file's, and the findings that refuse one.

use std::num::NonZeroU32;

use graphs::{Finding, Location, Rule};
use kinegraph_check::parse;
use pointer::Pointer;

/// Returns `count`, a line or a column of a test, which is from 1 and within 32 bits.
pub(crate) fn counted(count: usize) -> NonZeroU32 {
    NonZeroU32::new(u32::try_from(count).unwrap()).unwrap()
}

/// The name of the file that each text is given as.
pub(crate) const FILE: &str = "flows/refund.json";

/// Returns the findings that refuse `text`, parsed as the text of [`FILE`].
pub(crate) fn refused(text: &str) -> Vec<Finding> {
    parse(text, Some(FILE)).unwrap_err()
}

/// Returns a finding of [`FILE`] at `at`, written at `line` and `column`, by `rule`.
pub(crate) fn finding(at: &str, line: usize, column: usize, rule: Rule, message: &str) -> Finding {
    Finding {
        at: pointer(at),
        location: Some(Location {
            file: FILE.to_owned(),
            line: counted(line),
            column: counted(column),
        }),
        rule,
        message: message.to_owned(),
    }
}

/// Returns the pointer that RFC 6901 writes as `written`.
pub(crate) fn pointer(written: &str) -> Pointer {
    written.parse().unwrap()
}
