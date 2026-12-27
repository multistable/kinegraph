// SPDX-License-Identifier: Apache-2.0
//! The tests of the leaves of runs, run as the program runs them against a server that answers its calls one after another, or one that never answers: the forms of their words, a reply that holds no run or no record's number, the leaf's time, a held read, and how `runs wait` waits for a run to end.

#[cfg(test)]
mod aids;
#[cfg(test)]
#[expect(
    dead_code,
    reason = "the file is shared; the tests of runs ask no server that is to be asked nothing"
)]
mod answering;
#[cfg(test)]
mod leaves;
#[cfg(test)]
mod waits;
