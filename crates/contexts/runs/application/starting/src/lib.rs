// SPDX-License-Identifier: Apache-2.0
//! What runs' calls `start` and `read` ask (API §7.1): to start a run of a workflow by its name, and to read a run's record or what changed in it, held until there is something where the caller asks to wait (API §6). Each answers its call's body with its call's reply, in runs' published language, or says why it answers none, and takes each port that it asks by reference.
//!
//! [`start`] judges a start in the order of starts §2: the run that its key names, where it carries one; the live revision of its workflow, from releases; that revision's checked graph, from [`CheckedGraphs`]; and the machine's judging, by that graph. It reads the server's clock once where it judges a start, and none where it answers before, and that one instant is the start's, its record's and its run's id's, a UUID of version 7 (starts §2). What passes is kept whole with the record that it writes, and handed to the runner, and the start is answered `started` whatever the runner returns, since a start that is kept is carried out still: the runner's own way back carries it out (local §2, Temporal runner §8).
//!
//! [`read`] writes its reply from the texts that the store keeps, as the formats write it ([`ReadReply::written_from`](runs::ReadReply::written_from)), and reads no part back. A held `read` registers its waiter with [`Waiters`] and then reads, so that no write told between the two is missed (API §6); [`read`] says what ends it.
//!
//! [`CheckedGraphs`] holds the graphs of the revisions that were checked, by space and digest, and [`CheckedGraphs::graph`] says what a read of it checks. [`Waiters`] holds the held `read`s that wait, and [`Waiters::moved`] is told of a write that moved a record, and wakes the held `read`s of that run past their `after`.

mod first;
mod graphs;
mod read;
mod start;
mod waiters;

pub use graphs::{CHECKED_GRAPHS, CheckedGraphs};
pub use read::{NotReplied, read};
pub use start::{NotStarted, rule_names, start};
pub use waiters::Waiters;
