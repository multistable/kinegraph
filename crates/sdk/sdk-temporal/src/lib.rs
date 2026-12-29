// SPDX-License-Identifier: Apache-2.0
//! What a worker written in Rust needs to serve the Temporal runner (worker §5): the one crate of the row `sdk` that names Temporal's library.
//!
//! A worker's program hands it the kinds that it carries, each a [`Work`], how many attempts it holds at once on each queue, how often it beats, what its code names, its variables and its stop. [`Told::read`] judges what the worker is told, by its variables and by its code, where it starts, and [`NotTold`] says why that refuses the start; [`serve`] then serves the Temporal runner until the stop, and [`Ended`] says why it ended otherwise.
//!
//! Laws:
//! - one attempt of a [`Work`] is one attempt of Temporal's, and what a kind is handed and gives back is what it is over HTTP, field for field (worker §5);
//! - Temporal's library is named one type for each kind and version, as a node writes the kind, and none that takes any type: it fails at once a job of any other type, which the runner settles as `attempt.no_worker` (Temporal runner §5);
//! - a try that does not reach Temporal is said and tried again, until one does or the worker is stopped (worker §5);
//! - once Temporal is reached, an error of Temporal's worker ends the serving, which is not tried again; Temporal's library gives the error once the work in hand on that queue has ended, at its deadline at the latest, and the other queues are then stopped;
//! - on each of its queues the worker holds at most as many attempts at once as it is given;
//! - a job that cannot be read is said, given nothing back and sent no heartbeat, and the worker goes on: its attempt ends as one that nobody settles ends (worker §4);
//! - a stopped worker begins no more work, drops the work of its attempts, whatever Temporal's library delivers, waits for each to end, and gives nothing back for any, as a worker that dies gives nothing back; and it ends within five seconds of its stop, whether or not Temporal's library has ended its worker, whose open polls, where it has not, go on in the caller's runtime and may each still take one job, which is given no work;
//! - work whose attempt's deadline (worker §4) comes is dropped, as over HTTP, and given nothing back: Temporal ends the attempt by its own limit (Temporal runner §5);
//! - a cancel of Temporal's own, asked for or of an attempt that Temporal has already ended, ends the work and settles nothing;
//! - each secret's value is withheld by whoever does the work, before the body of [`Work::Body`] is read here (worker §2);
//! - a line that the worker says names an attempt by its ids alone, and says a try in fixed words (security §4).
//!
//! It never reads the program's arguments, `KINEGRAPH_RUNNER_KIND` or the folder of secrets, which are its caller's.

mod activity;
mod connect;
mod crossing;
#[cfg(test)]
mod given;
mod library;
mod serving;
mod told;
mod work;

pub use library::serve;
pub use serving::Ended;
pub use told::{Named, NotTold, Of, Tls, Told};
pub use work::{Attempted, NotInForm, Work};
