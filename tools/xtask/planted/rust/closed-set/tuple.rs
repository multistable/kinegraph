// SPDX-License-Identifier: Apache-2.0
//! A planted fault, in a case whose fields have no names.

use crate::Said;

/// Returns when it was asked, or who told it.
pub(crate) fn one(said: &Said) -> u8 {
    match said {
        Said::Asked { by: _, at } => *at,
        // The fault: a new field would go there unseen.
        Said::Told(by, ..) => *by,
    }
}
