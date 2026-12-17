// SPDX-License-Identifier: Apache-2.0
//! A planted fault, which is the file: it holds 501 lines.

use std::process::ExitCode;

/// Many words.
const WORDS: &[&str] = &[
    "one line of many", // 489 times
];

fn main() -> ExitCode {
    ExitCode::from(u8::from(WORDS.contains(&"")))
}
