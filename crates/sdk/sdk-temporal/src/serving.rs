// SPDX-License-Identifier: Apache-2.0
//! The serving of a worker for the Temporal runner: it reaches Temporal, serves each of its queues, and ends at its stop or where Temporal's worker of one of them ends (worker §5).
//!
//! What it serves through is [`Temporal`], which `library` is of Temporal's library, and a stand-in in the tests.

use std::fmt;
use std::pin::pin;

use futures_util::future::{Either, select};
use futures_util::stream::{FuturesUnordered, StreamExt as _};

use crate::Told;
use crate::connect::{Reaches, reached};

/// The serving ended otherwise than by its stop, for a cause that Temporal's library gave, held in the library's words. Nothing that the worker does mends it, so it is not tried again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ended {
    /// Temporal's worker of a queue was not made.
    NotMade(String),
    /// Temporal's library ended its worker of a queue with an error, as where Temporal holds no Temporal namespace of the name told.
    Stopped(String),
}

impl fmt::Display for Ended {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotMade(cause) => write!(formatter, "Temporal's worker was not made: {cause}"),
            Self::Stopped(cause) => {
                write!(formatter, "Temporal's library ended its worker: {cause}")
            }
        }
    }
}

impl std::error::Error for Ended {}

/// What a worker serves through: how it reaches Temporal, and Temporal's worker of each queue.
pub(crate) trait Temporal: Reaches {
    /// Temporal's worker of one queue.
    type Queue: Queue;

    /// Returns Temporal's worker of the queue `name`, over `client`.
    ///
    /// # Errors
    ///
    /// [`Ended::NotMade`] where Temporal's library makes none.
    fn queue(&self, client: &Self::Client, name: &str) -> Result<Self::Queue, Ended>;
}

/// Temporal's worker of one queue.
pub(crate) trait Queue {
    /// Returns what stops it: it begins no more work, and the work of its attempts is dropped at once, whether or not Temporal's library goes on.
    fn stopper(&self) -> impl Fn() + use<Self>;

    /// Serves the queue until it is stopped, and every attempt that it holds has ended. It ends then, or within five seconds of the stop where Temporal's library does not end its worker, with no error.
    ///
    /// # Errors
    ///
    /// [`Ended::Stopped`] where Temporal's library ends it with an error, once the work that it holds has ended.
    fn serve(self) -> impl Future<Output = Result<(), Ended>>;
}

/// Reaches Temporal through `temporal` as `told` says and serves each queue of `told`, until `stop` ends. A stop before Temporal is reached ends it at once, with no worker of Temporal's made. One after, or the end of one queue's worker, stops every worker of Temporal's, and each is waited for.
///
/// # Errors
///
/// [`Ended`] where a worker of Temporal's is not made or ends with an error, the first that does.
pub(crate) async fn served<T: Temporal>(
    temporal: &T,
    told: &Told,
    stop: impl Future<Output = ()>,
) -> Result<(), Ended> {
    let mut stop = pin!(stop);
    let reaching = pin!(reached(temporal, told.tls()));
    let Either::Right((client, _)) = select(stop.as_mut(), reaching).await else {
        return Ok(());
    };
    let queues = (told.queues().iter())
        .map(|name| temporal.queue(&client, name))
        .collect::<Result<Vec<_>, _>>()?;
    let stoppers: Vec<_> = queues.iter().map(Queue::stopper).collect();
    let mut serving: FuturesUnordered<_> = queues.into_iter().map(Queue::serve).collect();
    let mut ended = match select(stop, serving.next()).await {
        Either::Left(((), _)) => Ok(()),
        Either::Right((first, _)) => first.unwrap_or(Ok(())),
    };
    for stopped in &stoppers {
        stopped();
    }
    while let Some(next) = serving.next().await {
        ended = ended.and(next);
    }
    ended
}

#[cfg(test)]
mod tests;
