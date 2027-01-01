// SPDX-License-Identifier: Apache-2.0
//! The tests of the leaves of runs, run as the program runs them against a server that answers its calls one after another, or one that never answers: the forms of their words, a reply that holds no run, no record's number or no verdict, the leaf's time, a held read, how `runs wait` waits for a run to end, and the whole line of `runs message`.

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
mod messages;
#[cfg(test)]
mod waits;
