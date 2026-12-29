// SPDX-License-Identifier: Apache-2.0
//! What the activity does with each job, over an attempt and a kind that are stood in for. Each that has a twin in `python/kinegraph/tests/sdk/temporal/test_activity.py` bears its name, and the one of the deadline that of its twin over HTTP, in `crates/sdk/sdk/src/worker/tests/served.rs`. `crossing`'s tests hold what a failure crosses as.

use std::future::pending;
use std::num::NonZeroU32;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use log::Level;
use runs::{Job, Settle, Settlement, named};
use serde_json::{Value, json};
use temporalio_common::data_converters::RawValue;
use temporalio_sdk::activities::ActivityError;
use tokio::sync::Notify;
use tokio::time::Instant;

use super::{Attempt, Stop, attempted};
use crate::given::{argument, ends, job, payload, ran, said};
use crate::{Attempted, NotInForm, Work};

/// How often a heartbeat is sent here.
const BEAT: Duration = Duration::from_secs(10);

/// How long Temporal gives an attempt here.
const TIME: Duration = Duration::from_secs(100);

/// An attempt that stands in for Temporal's, which gives it [`TIME`].
struct Stood {
    /// The instant by which it must end.
    deadline: Option<SystemTime>,
    /// Told once Temporal cancels it.
    cancel: Notify,
    /// When on the clock each heartbeat was sent.
    beats: Mutex<Vec<Instant>>,
}

impl Stood {
    /// Returns one that must end by `deadline`.
    fn by(deadline: Option<SystemTime>) -> Self {
        Self {
            deadline,
            cancel: Notify::new(),
            beats: Mutex::default(),
        }
    }

    /// Returns when each heartbeat was sent.
    fn beats(&self) -> Vec<Instant> {
        (self.beats.lock().unwrap_or_else(PoisonError::into_inner)).clone()
    }
}

impl Attempt for Stood {
    fn activity(&self) -> &'static str {
        "a1"
    }

    fn program(&self) -> Option<&str> {
        Some("shop/r1")
    }

    fn started(&self) -> Option<SystemTime> {
        self.deadline.map(|deadline| deadline - TIME)
    }

    fn deadline(&self) -> Option<SystemTime> {
        self.deadline
    }

    async fn cancelled(&self) {
        self.cancel.notified().await;
    }

    async fn beat(&self) {
        (self.beats.lock().unwrap_or_else(PoisonError::into_inner)).push(Instant::now());
    }
}

/// How the work of a test's kind goes.
#[derive(Clone, Copy)]
enum Goes {
    /// It ends after this long, with the job's key as its result.
    Ends(Duration),
    /// It never ends.
    Waits,
    /// It refuses the job as not in form.
    Refuses,
}

/// A kind that stands in for one of a worker's, whose work goes as it says. It keeps each job that it is handed, and whether its work ended or was dropped.
struct Kind {
    /// How its work goes.
    goes: Goes,
    /// Told once its work has begun.
    begun: Notify,
    /// The jobs that it was handed.
    handed: Mutex<Vec<Job>>,
    /// Holds once a work of its is over, ended or dropped.
    over: Arc<AtomicBool>,
}

impl Kind {
    /// Returns a kind whose work goes as `goes` says.
    fn that(goes: Goes) -> Self {
        Self {
            goes,
            begun: Notify::new(),
            handed: Mutex::default(),
            over: Arc::default(),
        }
    }
}

/// The body that settles an attempt of a test's kind.
struct Body(Settle);

impl AsRef<Settle> for Body {
    fn as_ref(&self) -> &Settle {
        &self.0
    }
}

/// Says that a work is over once it is dropped, as it is where it ends too.
struct Over(Arc<AtomicBool>);

impl Drop for Over {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

impl Work for Kind {
    type Body = Body;

    fn kind(&self) -> &'static str {
        "shop.order@1"
    }

    fn attempt<'a>(&'a self, job: &'a Job) -> Attempted<'a, Body> {
        Box::pin(async move {
            let _over = Over(Arc::clone(&self.over));
            (self.handed.lock().unwrap_or_else(PoisonError::into_inner)).push(job.clone());
            self.begun.notify_one();
            match self.goes {
                Goes::Ends(after) => tokio::time::sleep(after).await,
                Goes::Waits => pending().await,
                Goes::Refuses => return Err(NotInForm),
            }
            Ok(Body(Settle {
                key: job.key.clone(),
                attempt: NonZeroU32::MIN,
                settlement: Settlement::Result(json!({"slip_id": job.key})),
            }))
        })
    }
}

/// Returns what the activity gives of an attempt with the arguments `given`, whose worker is not stopped, and the attempt.
fn done(
    kind: &Kind,
    given: &RawValue,
    by: Option<SystemTime>,
) -> (Result<RawValue, ActivityError>, Stood) {
    ran(async {
        let at = Stood::by(by);
        let given = attempted(kind, given, &at, BEAT, &Stop::default()).await;
        (given, at)
    })
}

/// Returns the slip of the job `key` as it crosses.
fn slip(key: &str) -> Value {
    json!({ "slip_id": key })
}

/// A job of a kind that the worker carries gives its result as the activity's result.
///
/// Scenario: a kind is handed a job, whose work ends at once.
///
/// Expected behavior:
/// - the result is one value in plain JSON, the result that the work gave;
/// - no heartbeat is sent.
#[test]
fn a_job_of_a_kind_carried_gives_its_result_as_one_value() {
    let kind = Kind::that(Goes::Ends(Duration::ZERO));

    let (given, at) = done(&kind, &argument(&job("k1")), Some(ends()));

    assert_eq!(given.unwrap().payloads, argument(&slip("k1")).payloads);
    assert_eq!(at.beats(), []);
}

/// A job's deadline is the instant by which Temporal says that its attempt must end.
///
/// Scenario: a job is handed without `deadline` to an attempt that must end at 10:00:30 and a quarter of a second.
///
/// Expected behavior:
/// - the kind is handed the job, with that deadline, as the engine writes an instant.
#[test]
fn the_job_is_read_with_the_deadline_that_temporal_keeps() {
    let kind = Kind::that(Goes::Ends(Duration::ZERO));

    let _ = done(&kind, &argument(&job("k1")), Some(ends()));

    let mut whole = job("k1");
    whole["deadline"] = json!("2026-12-21T10:00:30.25Z");
    let whole: Job = serde_json::from_value(whole).unwrap();
    assert_eq!(*kind.handed.lock().unwrap(), [whole]);
}

/// A job that cannot be read is said, given nothing back, and the worker goes on (Temporal runner §5).
///
/// Scenario: a kind is handed what is no job of worker §2: no argument or two, one of another encoding or of none, text that is no JSON or no object, an object that is no job, a job whose attempt Temporal keeps no time for, or one that the kind refuses as not in form; then the kind is handed a job that it reads.
///
/// Expected behavior:
/// - the activity gives nothing back for the first, and sends no heartbeat;
/// - it says so at error, naming the attempt by Temporal's ids alone;
/// - it gives the second its result.
#[test]
fn a_job_that_cannot_be_read_is_given_nothing_back_and_the_worker_goes_on() {
    let whole = job("k1").to_string();
    let raw = |encoding: &str, data: &str| RawValue::new(vec![payload(encoding, data)]);
    let two = [argument(&job("k1")), argument(&job("k2"))].map(|each| each.payloads);
    let mut unnamed = argument(&job("k1"));
    unnamed.payloads[0].metadata.clear();
    let ends_at_once = Goes::Ends(Duration::ZERO);
    for (given, by, goes) in [
        (RawValue::new(Vec::new()), Some(ends()), ends_at_once),
        (RawValue::new(two.concat()), Some(ends()), ends_at_once),
        (raw("binary/plain", &whole), Some(ends()), ends_at_once),
        (unnamed, Some(ends()), ends_at_once),
        (raw("json/plain", "{"), Some(ends()), ends_at_once),
        (raw("json/plain", "[]"), Some(ends()), ends_at_once),
        (argument(&json!({"key": "k1"})), Some(ends()), ends_at_once),
        (argument(&job("k1")), None, ends_at_once),
        (argument(&job("k1")), Some(ends()), Goes::Refuses),
    ] {
        let before = said().len();

        let (first, at) = done(&Kind::that(goes), &given, by);
        let kind = Kind::that(ends_at_once);
        let (second, _) = done(&kind, &argument(&job("k2")), Some(ends()));

        assert!(matches!(first, Err(ActivityError::WillCompleteAsync)));
        assert_eq!(at.beats(), []);
        let line = "the job of the attempt at activity `a1`, program `shop/r1` cannot be read: the worker gives nothing back for the attempt";
        assert_eq!(said()[before..], [(Level::Error, line.to_owned())]);
        assert_eq!(second.unwrap().payloads, argument(&slip("k2")).payloads);
    }
}

/// While the work of an attempt runs, the activity sends a heartbeat at each beat's time.
///
/// Scenario: a kind whose work ends 35 seconds after it starts is handed a job, at a beat of 10 seconds.
///
/// Expected behavior:
/// - the work ends with its result, after three heartbeats, 10 seconds apart, the first 10 seconds after its start.
#[test]
fn the_work_sends_a_heartbeat_at_the_pace_of_a_beat() {
    let kind = Kind::that(Goes::Ends(Duration::from_secs(35)));

    let (given, beats) = ran(async {
        let from = Instant::now();
        let at = Stood::by(Some(ends()));
        let argument = argument(&job("k1"));
        let given = attempted(&kind, &argument, &at, BEAT, &Stop::default()).await;
        let beats: Vec<_> = at
            .beats()
            .iter()
            .map(|beat| (*beat - from).as_secs())
            .collect();
        (given, beats)
    });

    assert_eq!(given.unwrap().payloads, argument(&slip("k1")).payloads);
    assert_eq!(beats, [10, 20, 30]);
}

/// What ends the work of an attempt here before it is done.
#[derive(Clone, Copy, Debug)]
enum Comes {
    /// The worker's stop, with nothing of Temporal's library's.
    Stop,
    /// A cancel of Temporal's own.
    Cancel,
    /// The worker's stop, and the cancel that Temporal's library makes of it.
    Both,
}

impl Comes {
    /// Makes it come to the attempt `at` of the worker that `stop` stops.
    fn come(self, at: &Stood, stop: &Stop) {
        if matches!(self, Self::Stop | Self::Both) {
            stop.stop();
        }
        if matches!(self, Self::Cancel | Self::Both) {
            at.cancel.notify_one();
        }
    }
}

/// How the activity ended where its work waited.
struct Ended {
    /// What it ended with.
    with: Result<RawValue, ActivityError>,
    /// Whether the work was over then.
    over: bool,
    /// How long it took.
    took: Duration,
    /// How many heartbeats were sent.
    beats: usize,
}

/// Returns how the activity ends where its work waits, and `comes` comes once it has begun, or nothing does.
fn ended(comes: Option<Comes>) -> Ended {
    let kind = Kind::that(Goes::Waits);
    ran(async {
        let from = Instant::now();
        let (at, stop) = (Stood::by(Some(ends())), Stop::default());
        let argument = argument(&job("k1"));
        let coming = async {
            kind.begun.notified().await;
            if let Some(comes) = comes {
                comes.come(&at, &stop);
            }
        };
        let ending = async {
            let with = attempted(&kind, &argument, &at, BEAT, &stop).await;
            Ended {
                with,
                over: kind.over.load(Ordering::SeqCst),
                took: from.elapsed(),
                beats: at.beats().len(),
            }
        };
        futures_util::future::join(ending, coming).await.0
    })
}

/// Returns the line of an attempt at the job `k1` whose work is dropped for `why`.
fn dropped(why: &str) -> (Level, String) {
    let mut whole = job("k1");
    whole["deadline"] = json!("2026-12-21T10:00:30.25Z");
    let named = named(&serde_json::from_value(whole).unwrap());
    let line = format!(
        "the work of the attempt at {named} is cancelled: {why}, and the worker gives nothing back for the attempt"
    );
    (Level::Warn, line)
}

/// A stopped worker drops the work in hand, and gives nothing back for it.
///
/// Scenario: the worker stops while the work of an attempt waits, and Temporal's library delivers nothing, or cancels the activity for the stop.
///
/// Expected behavior:
/// - the activity ends at the stop, and the work is over then;
/// - the activity gives nothing back, so that nothing reports the stop as the attempt's end;
/// - the worker says so at warning, naming the attempt by its run, its node and its tag's SHA-256.
#[test]
fn a_stop_with_work_in_hand_cancels_it_and_gives_nothing_back() {
    for comes in [Comes::Stop, Comes::Both] {
        let before = said().len();

        let ended = ended(Some(comes));

        assert!(
            matches!(ended.with, Err(ActivityError::WillCompleteAsync)),
            "{comes:?}"
        );
        assert!(ended.over);
        assert_eq!(ended.took, Duration::ZERO);
        assert_eq!(said()[before..], [dropped("the worker stopped")]);
    }
}

/// The work of an attempt whose deadline (worker §4) passes is dropped, and it settles nothing, as over HTTP.
///
/// Scenario: the work of an attempt that Temporal gives 100 seconds never ends, at a beat of 10 seconds, the worker is not stopped, and Temporal's library delivers nothing.
///
/// Expected behavior:
/// - the activity ends 100 seconds after its start, and the work is over then;
/// - nine heartbeats were sent, and none at the instant of the deadline;
/// - the activity gives nothing back, and the worker says so at warning.
#[test]
fn an_attempt_past_its_deadline_is_cancelled() {
    said();

    let ended = ended(None);

    assert!(matches!(ended.with, Err(ActivityError::WillCompleteAsync)));
    assert!(ended.over);
    assert_eq!((ended.took.as_secs(), ended.beats), (100, 9));
    assert_eq!(said(), [dropped("its deadline passed")]);
}

/// Work that ends at the instant of its attempt's deadline gives its result: only work that has not ended by then is dropped (worker §4).
///
/// Scenario: Temporal gives an attempt 100 seconds, and its work ends 100 seconds after its start.
///
/// Expected behavior:
/// - the activity gives the work's result.
#[test]
fn work_that_ends_at_the_instant_of_its_deadline_gives_its_result() {
    let kind = Kind::that(Goes::Ends(TIME));

    let (given, _) = done(&kind, &argument(&job("k1")), Some(ends()));

    assert_eq!(given.unwrap().payloads, argument(&slip("k1")).payloads);
}

/// A cancel of Temporal's own ends the work, and is answered as a cancel (Temporal runner §5).
///
/// Scenario: while the work of an attempt waits, Temporal cancels the activity, and the worker is not stopped.
///
/// Expected behavior:
/// - the work is over when the activity ends;
/// - the activity ends cancelled, with no detail, and the worker says nothing.
#[test]
fn a_cancel_of_temporal_s_own_ends_the_work_and_is_raised_as_it_came() {
    said();

    let ended = ended(Some(Comes::Cancel));

    assert!(matches!(
        ended.with,
        Err(ActivityError::Cancelled { details: None })
    ));
    assert!(ended.over);
    assert_eq!(said(), []);
}

/// Work that ends as its attempt is cancelled gives nothing back.
///
/// Scenario: the worker is stopped, or Temporal cancels the attempt, before the activity starts, and the work ends at once.
///
/// Expected behavior:
/// - the activity gives nothing back for the stop, and answers the cancel as one, and the kind's result does not cross.
#[test]
fn work_that_ends_as_its_attempt_is_cancelled_gives_nothing_back() {
    let ended = |comes: Comes| {
        ran(async {
            let (at, stop) = (Stood::by(Some(ends())), Stop::default());
            comes.come(&at, &stop);
            let kind = Kind::that(Goes::Ends(Duration::ZERO));
            attempted(&kind, &argument(&job("k1")), &at, BEAT, &stop).await
        })
    };

    let (stopped, cancelled) = (ended(Comes::Stop), ended(Comes::Cancel));

    assert!(matches!(stopped, Err(ActivityError::WillCompleteAsync)));
    assert!(matches!(cancelled, Err(ActivityError::Cancelled { .. })));
}
