// SPDX-License-Identifier: Apache-2.0
//! The calls in a space that the program's tests walk, each as its context and its call, in the order of the program's table. The program's own tests hold that the list is that table's, and include this file by its path.

/// The calls in a space that the tests that say "each call" walk.
pub(crate) const IN_SPACE: &[&str] = &[
    "runs/start",
    "runs/read",
    "runs/message",
    "runs/take",
    "runs/beat",
    "runs/settle",
    "releases/deploy",
    "releases/plan",
    "releases/deployment",
];
