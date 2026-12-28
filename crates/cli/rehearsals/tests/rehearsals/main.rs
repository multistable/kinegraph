// SPDX-License-Identifier: Apache-2.0
//! The tests of the leaves of rehearsals, run as the program runs them over folders of their own: that `test` takes its paths by the rule that it shares with `check`, what it judges and rehearses of the scenarios that it took, and when it names `dev` as its next action.

#[cfg(test)]
mod aids;
#[cfg(test)]
mod naming_dev;
#[cfg(test)]
mod rehearsing;
#[cfg(test)]
#[path = "../../../../utils/sqlite/tests/sqlite/files.rs"]
#[expect(
    dead_code,
    reason = "the file is shared; the tests of `test` give no busy time, and take its folders alone"
)]
mod shared;
#[cfg(test)]
mod taking;
