// SPDX-License-Identifier: Apache-2.0
//! A planted fault.

use std::process::ExitCode;

/// What was said.
enum Said {
    /// A question.
    Asked,
    /// A refusal.
    Refused,
}

fn main() -> ExitCode {
    let said = [Said::Asked, Said::Refused];
    let shown = said.iter().all(|said| match said {
        Said::Asked => true,
        // The fault: a new case would go there unseen.
        _ => false,
    });
    ExitCode::from(u8::from(shown))
}
