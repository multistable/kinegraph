// SPDX-License-Identifier: Apache-2.0
//! The texts that a version is written as, which the tests of a format's and a protocol's version read: those of the version 1, and those of none.

/// Returns the values that the version 1 is written as: whole, and with a zero fraction, in three forms.
pub(crate) fn ones() -> [&'static str; 4] {
    ["1", "1.0", "1e0", "10e-1"]
}

/// Returns values that are no version 1, each read from its text: other whole numbers, numbers with a fraction, and what is no number.
pub(crate) fn others() -> [&'static str; 14] {
    [
        "2",
        "0",
        "-1",
        "2.0",
        "1e30",
        "1.5",
        "0.9999999999999999",
        "\"1\"",
        "true",
        "null",
        "[1]",
        "{}",
        "{\"version\": 1}",
        "\"one\"",
    ]
}
