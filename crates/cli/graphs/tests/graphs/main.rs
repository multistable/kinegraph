// SPDX-License-Identifier: Apache-2.0
//! The tests of the leaves of graphs, run as the program runs them over folders of their own: what `check` takes of its paths, and what it judges of the documents that it took, and what the check of one gives of its nodes; what `kinds lock` writes from the stand-in programs and what it refuses, and what `dev` takes of graphs; and what `kinds list` and `kinds show` read of a folder's lock file.

#[cfg(test)]
mod aids;
#[cfg(test)]
#[path = "../../../../sdk/sdk/tests/sdk/aids/built.rs"]
mod built;
#[cfg(test)]
mod judging;
#[cfg(test)]
mod kinds;
#[cfg(test)]
mod listing;
#[cfg(test)]
mod locking;
#[cfg(test)]
mod making;
#[cfg(test)]
mod nodes;
#[cfg(test)]
#[path = "../../../../utils/sqlite/tests/sqlite/files.rs"]
#[expect(
    dead_code,
    reason = "the file is shared; the tests of `check` give no busy time, and take its folders alone"
)]
mod shared;
#[cfg(test)]
mod taking;
