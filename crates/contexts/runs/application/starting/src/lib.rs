// SPDX-License-Identifier: Apache-2.0
//! What runs' calls `start`, `read` and `message` ask (API §7.1): to start a run of a workflow by its name, to read a run's record or what changed in it, held until there is something where the caller asks to wait (API §6), and to send a run a message. Each answers its call's body with its call's reply, in runs' published language, or says why it answers none, and takes each port that it asks by reference.
//!
//! [`start`] judges a start in the order of starts §2: the run that its key names, where it carries one; the live revision of its workflow, from releases; that revision's checked graph, from [`CheckedGraphs`]; and the machine's judging, by that graph. It reads the server's clock once where it judges a start, and none where it answers before, and that one instant is the start's, its record's and its run's id's, a UUID of version 7 (starts §2). What passes is kept whole with the record that it writes, and handed to the runner, and the start is answered `started` whatever the runner returns, since a start that is kept is carried out with no call asking again. One that the runner was never handed, or did not take, is carried out under the Temporal runner by its look at its runs (Temporal runner §8), and under the local runner once its task next reads the list of the store's live runs: as the next server starts (local §6), or, where this server's list was not answered as it started and its task goes on, as it is read again, at most the runner's `TRIED_AGAIN` later each time.
//!
//! [`read`] writes its reply from the texts that the store keeps, as the formats write it ([`ReadReply::written_from`](runs::ReadReply::written_from)), and reads no part back. A held `read` registers its waiter with [`Waiters`] and then reads, so that no write told between the two is missed (API §6); [`read`] says what ends it.
//!
//! [`message`] hands a live run's message to the runner, whose answer, what the machine made of it, is the call's. It answers by itself what needs no step: a run that is not kept in the space, one that has ended, and a payload past a value's bound (bounds §1), of which nothing is kept.
//!
//! [`CheckedGraphs`] holds the graphs of the revisions that were checked, by space and digest, and [`CheckedGraphs::graph`] says what a read of it checks. [`Waiters`] holds the held `read`s that wait, and [`Waiters::written`] is told of a write of a record, and wakes the held `read`s of that run past their `after`.

mod graphs;
mod message;
mod read;
mod start;
mod waiters;

pub use graphs::{CHECKED_GRAPHS, CheckedGraphs};
pub use message::message;
pub use read::{NotReplied, read};
pub use start::{NotStarted, not_given, start};
pub use waiters::Waiters;
