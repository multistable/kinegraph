// SPDX-License-Identifier: Apache-2.0
//! The tests of the leaves of graphs, run as the program runs them over folders of their own: what `check` takes of its paths, and what it judges of the documents that it took.

#[cfg(test)]
mod aids;
#[cfg(test)]
mod judging;
#[cfg(test)]
#[path = "../../../../utils/sqlite/tests/sqlite/files.rs"]
#[expect(
    dead_code,
    reason = "the file is shared; the tests of `check` give no busy time, and take its folders alone"
)]
mod shared;
#[cfg(test)]
mod taking;
