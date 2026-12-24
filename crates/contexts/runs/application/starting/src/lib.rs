// SPDX-License-Identifier: Apache-2.0
//! What runs' calls `start` and `read` ask (API §7.1): to start a run of a workflow by its name, and to read a run's record or what changed in it, held until there is something where the caller asks to wait (API §6). Each answers its call's body with its call's reply, in runs' published language, or says why it answers none, and takes each port that it asks by reference: the host hands it the adapters.
//!
//! [`start`] judges a start in the order of starts §2: the run that its key names, where it carries one; the live revision of its workflow, from releases; that revision's checked graph, from [`CheckedGraphs`]; and the machine's judging, by that graph. It reads the server's clock once, and that one instant is the start's, its record's and its run's id's, a UUID of version 7 (starts §2). What passes is kept whole with the record that it writes, and handed to the runner, and the start is answered `started` whatever the runner returns, since a start that is kept is carried out still: the runner's own way back carries it out (local §2, Temporal runner §8).
//!
//! [`read`] writes its reply from the texts that the store keeps, as the formats write it ([`ReadReply::written_from`](runs::ReadReply::written_from)), and reads no part back. A held `read` registers its waiter with [`Waiters`] and then reads, so that no write told between the two is missed (API §6); it is answered once the record's number is past its `after`, or once its time is up, with what changed then.
//!
//! [`CheckedGraphs`] is the one map of checked graphs, by digest, which a start and a runner both read: a digest names its texts for good, so a graph in it is never stale. [`Waiters`] is what a runner tells after each write that moved a record, and what wakes the held `read`s of that run.

mod first;
mod graphs;
mod read;
mod start;
mod waiters;

pub use graphs::{CHECKED_GRAPHS, CheckedGraphs};
pub use read::{NotReplied, read};
pub use start::{NotStarted, start};
pub use waiters::Waiters;
