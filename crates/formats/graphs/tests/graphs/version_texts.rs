// SPDX-License-Identifier: Apache-2.0
//! The texts that a version is written as, which the tests of a format's and a protocol's version read: those of the version 1, and those of none.

/// Returns the values that the version 1 is written as: whole, and with a zero fraction, in three forms.
pub(crate) fn ones() -> [&'static str; 4] {
    ["1", "1.0", "1e0", "10e-1"]
}

/// Returns values that are no version 1, each read from its text: [`other_whole_numbers`], then [`no_whole_numbers`].
pub(crate) fn others() -> impl Iterator<Item = &'static str> {
    other_whole_numbers().into_iter().chain(no_whole_numbers())
}

/// Returns whole numbers other than 1, each read from its text.
pub(crate) fn other_whole_numbers() -> [&'static str; 5] {
    ["2", "0", "-1", "2.0", "1e30"]
}

/// Returns values that are no whole number, each read from its text: numbers with a fraction, and what is no number.
pub(crate) fn no_whole_numbers() -> [&'static str; 9] {
    [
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
