// SPDX-License-Identifier: Apache-2.0
//! A planted fault.

use std::process::ExitCode;

/// What was said.
enum Said {
    /// A question, with who put it and when.
    Asked { by: u8, at: u8 },
    /// Nothing.
    Silent,
}

fn main() -> ExitCode {
    let said = [Said::Asked { by: 1, at: 2 }, Said::Silent];
    let whole = said.iter().map(|said| match said {
        Said::Asked { by, at } => by + at,
        Said::Silent => 0,
    });
    let by = said.iter().map(|said| match said {
        // The fault: a new field would go there unseen.
        Said::Asked { by, .. } => *by,
        Said::Silent => 0,
    });
    ExitCode::from(whole.chain(by).sum::<u8>())
}
