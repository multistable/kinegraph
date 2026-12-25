// SPDX-License-Identifier: Apache-2.0
//! One run of a worker: the `take` that asks for jobs while a slot is free, the attempt that each job it is handed is given, on a task of its own, with its beats and its settlement, and how the run ends: at its stop, or at a refusal of a `take` that asking again does not mend, or a job not in form (worker §3 to §5).
//!
//! A slot counts until the attempt's task has ended; what the task does is in `attempting.rs`.

use std::collections::HashMap;
use std::future::{Future, pending, poll_fn};
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::Arc;
use std::task::Poll;
use std::time::Duration;

use graphs::{KindAndVersion, One};
use output::{Class, Context};
use runs::{MaxJobs, Take, TakeReply, WaitSeconds, Work};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use tokio::task::{JoinError, JoinSet};

use super::Carried;
use super::attempting::{Attempt, named};
use crate::{Refused, Server};

/// How often a worker beats for an attempt, and how long it waits before it asks a refused call again: the first wait, which doubles at each refusal, and the last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Pace {
    /// How often the worker beats for an attempt; worker §4 asks for every 30 seconds at least.
    pub(crate) beat: Duration,
    /// The first wait before a refused call is asked again.
    pub(crate) first_wait: Duration,
    /// The longest wait before a refused call is asked again.
    pub(crate) last_wait: Duration,
}

impl Default for Pace {
    /// Returns the worker's pace: a beat every 10 seconds, and waits from 1 second to 30.
    fn default() -> Self {
        Self {
            beat: Duration::from_secs(10),
            first_wait: Duration::from_secs(1),
            last_wait: Duration::from_secs(30),
        }
    }
}

/// The longest rest after `unavailable`: thirty years, as far as tokio's own `sleep` goes, for a wait that the clock cannot add.
const FARTHEST_REST: Duration = Duration::from_hours(24 * 365 * 30);

/// The attempts that a worker holds, each on a task of its own, which ends with the refusal that ends the worker where its job is not in form.
type Held = JoinSet<Result<(), Refused>>;

/// One run of a worker: what it was told, the kinds that it carries, its `take`, its secrets and its pace.
pub(super) struct Serving {
    /// The server, its space and its credential.
    told: Arc<Server>,
    /// Each kind that the worker carries, by the text `kind@version`.
    carried: HashMap<String, Arc<dyn Carried>>,
    /// The `take` that the worker asks, for as many jobs as it holds at once.
    take: Take,
    /// The folder of secrets, where one is named.
    secrets: Option<Arc<Path>>,
    /// How often the worker beats, and how long it waits.
    pace: Pace,
}

impl Serving {
    /// Returns the run of a worker that was told its server, which carries the kinds given, each by its kind and version, and holds `max_jobs` attempts at once.
    pub(super) fn new(
        told: Server,
        carried: Vec<(KindAndVersion, Arc<dyn Carried>)>,
        max_jobs: MaxJobs,
        secrets: Option<PathBuf>,
        pace: Pace,
    ) -> Self {
        let take = Take {
            protocol: One,
            name: String::new(),
            build: String::new(),
            kinds: carried.iter().map(|(kind, _)| kind.clone()).collect(),
            max_jobs,
            wait_seconds: Some(WaitSeconds::MOST),
        };
        Self {
            told: Arc::new(told),
            carried: (carried.into_iter())
                .map(|(kind, carried)| (kind.0, carried))
                .collect(),
            take,
            secrets: secrets.map(Arc::from),
            pace,
        }
    }

    /// Serves until `stop` resolves, or until a `take` is refused in a way that asking again does not mend or a job is not in form, and then drops the work of every attempt that it holds, waits for each to end, and returns the refusal, if any.
    pub(super) async fn served<S: Future<Output = ()>>(&self, stop: S) -> Result<(), Refused> {
        let mut held = Held::new();
        let ended = first(stop, self.taking(&mut held)).await;
        held.abort_all();
        let mut failure = match ended {
            Either::Left(()) => None,
            Either::Right(refused) => Some(refused),
        };
        while let Some(attempted) = held.join_next().await {
            if let Some(refused) = refusal(attempted) {
                failure.get_or_insert(refused);
            }
        }
        failure.map_or(Ok(()), Err)
    }

    /// Takes jobs while a slot is free, and starts an attempt at each, until a `take` is refused for good or a job is not in form.
    async fn taking(&self, attempts: &mut Held) -> Refused {
        let mut quick = false;
        let mut refusals = 0;
        let mut rest_until: Option<tokio::time::Instant> = None;
        loop {
            while let Some(attempted) = attempts.try_join_next() {
                if let Some(refused) = refusal(attempted) {
                    return refused;
                }
            }
            let free = usize::from(self.take.max_jobs.jobs()).saturating_sub(attempts.len());
            // Where no slot is free, the worker asks nothing until an attempt ends.
            let Some(free) = u8::try_from(free).ok().and_then(MaxJobs::new) else {
                if let Some(refused) = attempts.join_next().await.and_then(refusal) {
                    return refused;
                }
                continue;
            };
            if let Some(until) =
                rest_until.filter(|until| !quick && tokio::time::Instant::now() < *until)
            {
                if let Either::Right(refused) =
                    first(tokio::time::sleep_until(until), failed(attempts)).await
                {
                    return refused;
                }
                continue;
            }
            // After `unavailable`, one `take` holds nothing open, and the next holds again once the refusal's wait has passed (worker §5).
            let hold = if quick {
                WaitSeconds::ZERO
            } else {
                WaitSeconds::MOST
            };
            quick = false;
            let body = Take {
                max_jobs: free,
                wait_seconds: Some(hold),
                ..self.take.clone()
            };
            let body = written(&body);
            let asked = self.called::<TakeReply>("take", &body, hold.seconds(), refusals);
            match first(asked, failed(attempts)).await {
                Either::Right(refused) | Either::Left(Err(Unmended::Refused(refused))) => {
                    return refused;
                }
                Either::Left(Err(Unmended::Unavailable(refused, counted))) => {
                    quick = true;
                    refusals = counted;
                    let wait = Duration::from_secs(refused.retry_after_seconds().unwrap_or(0));
                    let now = tokio::time::Instant::now();
                    // A wait past what the clock holds rests as far as tokio's own `sleep` goes.
                    rest_until = Some(now.checked_add(wait).unwrap_or(now + FARTHEST_REST));
                }
                Either::Left(Ok(taken)) => {
                    refusals = 0;
                    for job in taken.jobs {
                        self.start(job, attempts);
                    }
                }
            }
        }
    }

    /// Starts an attempt at a job on a task of its own, or says that its kind is not carried, and settles nothing.
    fn start(&self, job: runs::Job, held: &mut Held) {
        let Work::Effect {
            kind,
            version,
            run: _,
            node: _,
            tag: _,
            config: _,
            connection: _,
            secrets: _,
        } = &job.work;
        let Some(carried) = self.carried.get(&KindAndVersion::of(kind, version).0) else {
            log::warn!(
                "the job of the attempt at {} is of a kind that the worker does not carry: it settles nothing, and its attempt ends as lost",
                named(&job)
            );
            return;
        };
        let attempt = Attempt {
            told: Arc::clone(&self.told),
            carried: Arc::clone(carried),
            secrets: self.secrets.clone(),
            pace: self.pace,
        };
        held.spawn(attempt.done(job));
    }

    /// Returns the reply to a call, asked again while asking again may mend its refusal.
    async fn called<R: DeserializeOwned>(
        &self,
        name: &str,
        body: &Value,
        hold: u8,
        refusals: u32,
    ) -> Result<R, Unmended> {
        called(&self.told, self.pace, name, body, hold, refusals).await
    }
}

/// A call's refusal that asking again does not mend, or a `take` that the server holds no room for, with the refusals counted.
pub(super) enum Unmended {
    /// A refusal that asking again does not mend.
    Refused(Refused),
    /// A `take` that holds and is refused as `unavailable`, and the refusals counted from the one that the worker said it waits after.
    Unavailable(Refused, u32),
}

impl Unmended {
    /// Returns the refusal, whichever it is.
    pub(super) fn refused(self) -> Refused {
        match self {
            Self::Refused(refused) | Self::Unavailable(refused, _) => refused,
        }
    }
}

/// Returns the reply to a call, asked again while asking again may mend its refusal.
///
/// The refusals are counted from the one that the worker said it waits after: a `take` asked at once after `unavailable` starts from the count of the one before it, so that across it the worker says once that it waits, and once that the call is answered again; where it is refused, its wait, if the refusal gives none, goes on doubling from that count.
pub(super) async fn called<R: DeserializeOwned>(
    told: &Server,
    pace: Pace,
    name: &str,
    body: &Value,
    hold: u8,
    mut refusals: u32,
) -> Result<R, Unmended> {
    loop {
        let refused = match told
            .call::<R>(Context::Runs, name, body, u32::from(hold))
            .await
        {
            Ok(answered) => {
                if refusals > 0 {
                    let counted = if refusals == 1 {
                        "1 refusal".to_owned()
                    } else {
                        format!("{refusals} refusals")
                    };
                    log::warn!("`{name}` is answered again, after {counted}");
                }
                return Ok(answered.reply);
            }
            Err(refused) => refused,
        };
        if !mended(refused.class()) {
            return Err(Unmended::Refused(refused));
        }
        // A `take` that held nothing open, and is refused as `unavailable` too, waits as any.
        if name == "take" && refused.reason() == "unavailable" && hold > 0 {
            let counted = if refusals > 0 { refusals + 1 } else { 0 };
            return Err(Unmended::Unavailable(refused, counted));
        }
        let (wait, said) = if let Some(seconds) = refused.retry_after_seconds() {
            (Duration::from_secs(seconds), seconds.to_string())
        } else {
            let doubled = (pace.first_wait)
                .saturating_mul(2_u32.saturating_pow(refusals))
                .min(pace.last_wait);
            (doubled, format!("{:?}", doubled.as_secs_f64()))
        };
        if refusals == 0 {
            log::warn!(
                "`{name}` is refused as `{}`: asking again after {said} seconds, and again until it is answered",
                refused.reason()
            );
        }
        refusals = refusals.saturating_add(1);
        // A stop ends the wait, as it drops the future that waits.
        tokio::time::sleep(wait).await;
    }
}

/// Returns whether asking again may mend a refusal of the class (API §4).
fn mended(class: Class) -> bool {
    match class {
        Class::Transient | Class::Unauthenticated => true,
        Class::NotFound | Class::Refused | Class::InvalidInput | Class::Generic => false,
    }
}

/// One of two outcomes: the first future's or the second's.
pub(super) enum Either<L, R> {
    /// What the first gave.
    Left(L),
    /// What the second gave.
    Right(R),
}

/// Returns what the first of two futures to be done gives, the first given polled first.
pub(super) async fn first<L: Future, R: Future>(left: L, right: R) -> Either<L::Output, R::Output> {
    let mut left = pin!(left);
    let mut right = pin!(right);
    poll_fn(|context| {
        if let Poll::Ready(given) = left.as_mut().poll(context) {
            return Poll::Ready(Either::Left(given));
        }
        right.as_mut().poll(context).map(Either::Right)
    })
    .await
}

/// Resolves with the refusal of the first attempt that ends with one, and never while none does.
async fn failed(held: &mut Held) -> Refused {
    loop {
        match held.join_next().await {
            None => pending::<()>().await,
            Some(attempted) => {
                if let Some(refused) = refusal(attempted) {
                    return refused;
                }
            }
        }
    }
}

/// Returns the refusal that an attempt's task ended with, if any; the panic of one is the worker's own, and goes on.
fn refusal(attempted: Result<Result<(), Refused>, JoinError>) -> Option<Refused> {
    match attempted {
        Ok(ended) => ended.err(),
        Err(error) => match error.try_into_panic() {
            Ok(panic) => std::panic::resume_unwind(panic),
            Err(_) => None,
        },
    }
}

/// Returns a body as JSON.
pub(super) fn written(body: &impl Serialize) -> Value {
    // No input is known to reach the other arm: a body's maps are keyed by text, and serde_json writes every value that one holds; a body of null is refused by the server, which ends the worker where it is a `take`'s, and the attempt alone where it is a `beat`'s or a `settle`'s.
    serde_json::to_value(body).unwrap_or(Value::Null)
}
