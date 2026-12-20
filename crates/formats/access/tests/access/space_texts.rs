// SPDX-License-Identifier: Apache-2.0
//! The texts that are a space's name, and those that are not (principals §1). The parser's tests and the schema's read the same two lists, so that the two answer alike.

/// Texts that are a space's name: one letter, one digit, groups joined by a hyphen and by an underscore, and a name of 63 characters, the most.
pub(crate) const ADMITTED: [&str; 5] = [
    "a",
    "7",
    "team-a",
    "a_b-c9",
    "a-b-b-b-b-b-b-b-b-b-b-b-b-b-b-b-b-b-b-b-b-b-b-b-b-b-b-b-b-b-b-b",
];

/// Texts that are no space's name: an empty one, a separator at the start, at the end and after another, a capital, a space, a dot, a letter with an accent, and a name of 64 characters.
pub(crate) const REFUSED: [&str; 11] = [
    "",
    "-a",
    "a-",
    "_a",
    "a--b",
    "a-_b",
    "Team",
    "a b",
    "a.b",
    "é",
    "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
];
