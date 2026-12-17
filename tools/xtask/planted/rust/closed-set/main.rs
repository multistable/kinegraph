// SPDX-License-Identifier: Apache-2.0
//! A planted fault.

mod tuple;

use std::process::ExitCode;

/// What was said.
enum Said {
    /// A question, with who put it and when.
    Asked { by: u8, at: u8 },
    /// An answer, with who gave it and when.
    Told(u8, u8),
}

fn main() -> ExitCode {
    let said = [Said::Asked { by: 1, at: 2 }, Said::Told(3, 4)];
    let whole = said.iter().map(|said| match said {
        Said::Asked { by, at } | Said::Told(by, at) => by + at,
    });
    let one = said.iter().map(|said| match said {
        // The fault: a new field would go there unseen.
        Said::Asked { by, .. } => *by,
        Said::Told(_, at) => *at,
    });
    let all = whole.chain(one).chain(said.iter().map(tuple::one));
    ExitCode::from(all.sum::<u8>())
}
