// SPDX-License-Identifier: Apache-2.0
//! The tests of the leaves of releases, run as the program runs them over folders of their own, against a server that answers its calls one after another: what each states of itself, what `releases plan` and `releases deploy` state of a folder and of revisions, what refuses them before they ask, a plan that holds a refusal, and the words that each judges.

#[cfg(test)]
mod aids;
#[cfg(test)]
#[path = "../../../runs/tests/runs/answering.rs"]
#[expect(
    dead_code,
    reason = "the file is shared; the tests of releases hold no call unanswered"
)]
mod answering;
#[cfg(test)]
mod describing;
#[cfg(test)]
mod refusing;
#[cfg(test)]
#[path = "../../../../utils/sqlite/tests/sqlite/files.rs"]
#[expect(
    dead_code,
    reason = "the file is shared; the tests of releases give no busy time, and take its folders alone"
)]
mod shared;
#[cfg(test)]
mod stating;
