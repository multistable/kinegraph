// SPDX-License-Identifier: Apache-2.0
//! One attempt at a job, on a task of its own: its work, polled beside its beats, and its settlement, within its deadline (worker §4).
//!
//! An attempt's work is dropped where its beat is answered `stop`, `unknown` or a verdict that this build does not know, where its beat is refused for good or its reply is not read, where its deadline passes, and where the worker stops, and the worker says why, of every attempt that it was handed, whether or not its work was first polled. A settlement refused for good, or whose reply is not read, does nothing more for the attempt, and the worker says so. What a beat or a settlement meets ends the attempt alone, never the worker (worker §3). The deadline is read on the wall's clock, once, as the attempt starts.

use std::borrow::Cow;
use std::fmt::Write as _;
use std::future::{Future, poll_fn};
use std::path::Path;
use std::pin::pin;
use std::sync::Arc;
use std::task::Poll;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use graphs::One;
use runs::{Beat, BeatReplyRead, BeatVerdict, Instant, SettleReplyRead, Word, Work};
use sha2::{Digest as _, Sha256};

use super::serving::{Either, Pace, Unmended, called, first, written};
use super::{Attempted, Carried};
use crate::{Refused, Server, Withheld};

/// What one attempt needs beside its job: the server, the kind, the folder of secrets and the pace.
pub(super) struct Attempt {
    /// The server, its space and its credential.
    pub(super) told: Arc<Server>,
    /// The kind of the job.
    pub(super) carried: Arc<dyn Carried>,
    /// The folder of secrets, where one is named.
    pub(super) secrets: Option<Arc<Path>>,
    /// How often the worker beats, and how long it waits.
    pub(super) pace: Pace,
}

impl Attempt {
    /// Returns one attempt at a job: its work, a beat while it runs, and its settlement, all within its deadline, which gives the refusal that ends the worker where the job is not in form.
    ///
    /// What the worker says where the work is dropped is made here, before the attempt is first polled, and moved into it, so that an attempt that the worker stops before its work was first polled says so as one stopped later does.
    pub(super) fn done(self, job: runs::Job) -> impl Future<Output = Result<(), Refused>> {
        let said = Dropped {
            named: named(&job),
            why: Cow::Borrowed("the worker stopped"),
            done: false,
        };
        self.dropped_or_done(job, said)
    }

    /// Does the attempt, and says why where its work is dropped.
    async fn dropped_or_done(self, job: runs::Job, mut said: Dropped) -> Result<(), Refused> {
        let left = left_until(job.deadline);
        let beaten = tokio::time::timeout(left, self.beaten(&job, &mut said)).await;
        beaten.unwrap_or_else(|_| {
            said.why = Cow::Borrowed("its deadline passed");
            Ok(())
        })
    }

    /// Beats for an attempt while its work runs, and settles it once the work is done; returns the refusal that ends the worker where the job is not in form.
    async fn beaten(&self, job: &runs::Job, said: &mut Dropped) -> Result<(), Refused> {
        let mut work = Kept::new(
            self.carried.attempt(job, self.secrets.as_deref()),
            &mut said.done,
        );
        let beat = written(&Beat {
            protocol: One,
            key: job.key.clone(),
            attempt: job.attempt,
        });
        loop {
            if let Either::Left(()) = first(work.ended(), tokio::time::sleep(self.pace.beat)).await
            {
                break;
            }
            let answered = work
                .beside(called::<BeatReplyRead>(
                    &self.told, self.pace, "beat", &beat, 0, 0,
                ))
                .await;
            match answered.map_err(Unmended::refused) {
                // The worker does not know the beat's verdict, so the work ends as for `stop`, and the worker goes on (worker §3).
                Err(refused) => {
                    let why = format!("its beat was {}", refused_as(&refused));
                    if work.is_done() {
                        log::warn!("the attempt at {} settles nothing: {why}", named(job));
                    }
                    said.why = Cow::Owned(why);
                    return Ok(());
                }
                Ok(BeatReplyRead { verdict }) => match verdict {
                    Word::Known(BeatVerdict::GoOn) => {}
                    Word::Known(BeatVerdict::Stop) => {
                        said.why = Cow::Borrowed("its beat was answered `stop`");
                        return Ok(());
                    }
                    Word::Known(BeatVerdict::Unknown) => {
                        said.why = Cow::Borrowed("its beat was answered `unknown`");
                        return Ok(());
                    }
                    // A verdict that this build does not know ends the work as `stop` does (worker §3).
                    Word::Later(later) => {
                        said.why = Cow::Owned(format!(
                            "its beat was answered `{later}`, a verdict that this build does not know"
                        ));
                        return Ok(());
                    }
                },
            }
        }
        match work.taken() {
            None => Ok(()),
            Some(Err(_)) => Err(Refused::unread(Some(200))),
            Some(Ok(withheld)) => {
                self.settled(job, &withheld).await;
                Ok(())
            }
        }
    }

    /// Settles an attempt, and says so where what was settled did not pass. A verdict that this build does not know does nothing more, as `accepted` does, and nor does a settlement refused for good or whose reply is not read, which the worker says (worker §3).
    async fn settled(&self, job: &runs::Job, withheld: &Withheld) {
        let asked =
            called::<SettleReplyRead>(&self.told, self.pace, "settle", &written(withheld), 0, 0)
                .await
                .map_err(Unmended::refused);
        let settled = match asked {
            Ok(settled) => settled,
            Err(refused) => {
                log::warn!(
                    "the settlement of the attempt at {} was {}: nothing more is done for the attempt",
                    named(job),
                    refused_as(&refused)
                );
                return;
            }
        };
        match settled {
            // The violation's place is not said: its steps can be keys of the result, which are the run's content (security §4). The reply and the run's record keep it.
            SettleReplyRead::Violated(violation) => log::warn!(
                "the settlement of the attempt at {} did not pass, and the attempt failed: {} expected, and {} found",
                named(job),
                violation.expected,
                violation.found
            ),
            SettleReplyRead::Accepted
            | SettleReplyRead::Ended
            | SettleReplyRead::Unknown
            | SettleReplyRead::Later(_) => {}
        }
    }
}

/// Returns how a line says a call's refusal for good: by its reason and its class, and nothing of its details, which are of the reply's body (security §4).
fn refused_as(refused: &Refused) -> String {
    format!(
        "refused for good, as `{}` of the class `{}`",
        refused.reason(),
        refused.class().name()
    )
}

/// What the worker says of an attempt whose work is dropped before it is done: why, said as the attempt's task ends.
struct Dropped {
    /// How a line names the attempt.
    named: String,
    /// Why its work is dropped.
    why: Cow<'static, str>,
    /// Whether its work was done, so that nothing is dropped.
    done: bool,
}

impl Drop for Dropped {
    fn drop(&mut self) {
        if !self.done {
            log::warn!(
                "the work of the attempt at {} is cancelled: {}",
                self.named,
                self.why
            );
        }
    }
}

/// The work of an attempt, polled beside the calls of its beats, and what it gave once done.
struct Kept<'a, 'b> {
    /// The work, until it is done.
    work: Option<Attempted<'a>>,
    /// What the work gave, once done and until it is taken.
    done: Option<<Attempted<'a> as Future>::Output>,
    /// Set once the work is done, so that the attempt's word of a drop is not said.
    finished: &'b mut bool,
}

impl<'a, 'b> Kept<'a, 'b> {
    /// Returns the work, not yet polled, and the flag that it sets once done.
    fn new(work: Attempted<'a>, finished: &'b mut bool) -> Self {
        Self {
            work: Some(work),
            done: None,
            finished,
        }
    }

    /// Polls the work, and keeps what it gives; ready once it is done.
    fn poll_kept(&mut self, context: &mut std::task::Context<'_>) -> Poll<()> {
        let Some(work) = self.work.as_mut() else {
            return Poll::Ready(());
        };
        let given = std::task::ready!(work.as_mut().poll(context));
        self.done = Some(given);
        self.work = None;
        *self.finished = true;
        Poll::Ready(())
    }

    /// Resolves once the work is done.
    async fn ended(&mut self) {
        poll_fn(|context| self.poll_kept(context)).await;
    }

    /// Returns what another future gives, polling the work beside it, which goes on whether or not it is done first.
    async fn beside<F: Future>(&mut self, other: F) -> F::Output {
        let mut other = pin!(other);
        poll_fn(|context| {
            let _ = self.poll_kept(context);
            other.as_mut().poll(context)
        })
        .await
    }

    /// Returns whether the work is done.
    fn is_done(&self) -> bool {
        self.work.is_none()
    }

    /// Returns what the work gave, where it is done.
    fn taken(&mut self) -> Option<<Attempted<'a> as Future>::Output> {
        self.done.take()
    }
}

/// Returns how long is left until a deadline, read on the wall's clock: none where it has passed.
fn left_until(deadline: Instant) -> Duration {
    #[expect(
        clippy::disallowed_methods,
        reason = "a job's deadline is an instant of the wall's clock, which the worker reads once for each attempt, as it starts it"
    )]
    let now = SystemTime::now();
    let since = now.duration_since(UNIX_EPOCH).unwrap_or_default();
    // No input is known to reach the other arm: the text is an instant of the one form.
    let Ok(epoch) = "1970-01-01T00:00:00Z".parse::<Instant>() else {
        return Duration::ZERO;
    };
    let seconds = deadline
        .seconds_since(epoch.later_by(since))
        .as_f64()
        .unwrap_or(0.0);
    Duration::try_from_secs_f64(seconds.max(0.0)).unwrap_or(Duration::MAX)
}

/// Returns how a line names an attempt: its run, its node and its tag's SHA-256 (security §4).
///
/// A job's key holds its tag, and a tag may hold an id from outside the run, so no line writes either as it is, nor anything else of the job.
pub(super) fn named(job: &runs::Job) -> String {
    let Work::Effect {
        kind: _,
        version: _,
        run,
        node,
        tag,
        config: _,
        connection: _,
        secrets: _,
    } = &job.work;
    let digest = Sha256::digest(tag.0.as_bytes());
    let mut named = format!("run `{}`, node `{}`, tag ", run.0, node.0);
    for byte in digest {
        let _ = write!(named, "{byte:02x}");
    }
    named
}
