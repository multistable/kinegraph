// SPDX-License-Identifier: Apache-2.0
//! [`Work`], which a worker for the Temporal runner hands its jobs to: one kind and version, as whoever carries it does an attempt at one of its jobs.

use std::pin::Pin;

use runs::{Job, Settle};

/// One attempt at a job, as its kind does it: the body that settles it, or the job refused as not in form.
pub type Attempted<'a, B> = Pin<Box<dyn Future<Output = Result<B, NotInForm>> + Send + 'a>>;

/// The job is not in form for the kind, as where it reads a secret into a place of its configuration that holds no null (worker §2): no work was done, and nothing is given back for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotInForm;

/// A kind and version that the worker carries, and how an attempt at one of its jobs is done.
///
/// What an attempt gives is read through [`Work::Body`] alone, and only to be handed to Temporal: whoever does the work withholds from it each secret's value that it holds (worker §2).
pub trait Work: Send + Sync + 'static {
    /// The body that settles an attempt.
    type Body: AsRef<Settle> + Send;

    /// Returns the kind and version, as a node writes them, such as `shop.refund@1`.
    fn kind(&self) -> &str;

    /// Does one attempt at `job`. The work is dropped where Temporal cancels the attempt, its deadline comes, or the worker stops. Whoever does it catches its panic, as over HTTP, and gives a body for it: Temporal's library would write the panic's text into what Temporal is sent.
    fn attempt<'a>(&'a self, job: &'a Job) -> Attempted<'a, Self::Body>;
}
