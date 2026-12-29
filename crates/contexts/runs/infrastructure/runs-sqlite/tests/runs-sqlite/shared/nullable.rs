// SPDX-License-Identifier: Apache-2.0
//! The columns of runs' tables that hold NULL, in either kind of store.

/// The two columns that hold NULL: an attempt's instant of its hand-out, before it is handed out, and its text, once its run has ended.
pub(crate) const NULLABLE: [(&str, &str); 2] = [
    ("runs_attempts", "handed_out_at"),
    ("runs_attempts", "attempt"),
];
