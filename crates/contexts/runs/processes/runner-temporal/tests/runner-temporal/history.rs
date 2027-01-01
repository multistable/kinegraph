// SPDX-License-Identifier: Apache-2.0
//! What a run's program asks Temporal for, read from the program's history on Temporal's development server, which is exact: the length of each timer, the order and the ids of what is asked, and the attempts of a job's activity.

use std::future::Future;
use std::time::{Duration, UNIX_EPOCH};

use kinegraph_runner::{Clock, case};
use kinegraph_runner_temporal::{RECORD_WRITE, START_READ};
use kinegraph_runs::{Instant, RunId, duration_of};
use runs_clock::SystemClock;
use serde_json::json;
use temporalio_common::protos::temporal::api::enums::v1::EventType;
use temporalio_common::protos::temporal::api::history::v1::HistoryEvent;
use temporalio_common::protos::temporal::api::history::v1::history_event::Attributes;

use crate::kept_texts::kept;
use crate::limits::begins;
use crate::shop;
use crate::temporal::{Rig, carried, graphs};

/// The time within which a test's run ends.
const LIMIT: Duration = Duration::from_secs(60);

/// How long before its program begins a test's start is taken.
pub(crate) const BEHIND: Duration = Duration::from_secs(5);

/// A clock that shows the server's time less a length: a start taken by it is taken that long before its program begins.
pub(crate) struct Behind(pub(crate) Duration);

impl Clock for Behind {
    fn now(&self) -> Instant {
        let now = SystemClock.now().unix_milliseconds();
        let behind = u64::try_from(self.0.as_millis()).unwrap();
        Instant::of(UNIX_EPOCH + Duration::from_millis(now - behind))
    }

    fn until(&self, at: Instant) -> impl Future<Output = ()> + Send {
        SystemClock.until(at.later_by(self.0))
    }
}

/// Returns a workflow whose first step sets one wait of `seconds`, followed by a transform.
fn one_wait(seconds: u64) -> String {
    json!({
        "kinegraph": 1,
        "name": "one-wait",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "wait", "kind": "wait@1", "with": {"duration_seconds": seconds}},
            {"id": "after", "kind": "transform@1", "with": {"value": 1}}
        ],
        "edges": [
            {"from": "start", "to": "wait"},
            {"from": "wait", "to": "after"}
        ],
        "output": {"done": true}
    })
    .to_string()
}

/// Starts a run of [`one_wait`] of `seconds` by a clock [`BEHIND`] the server's, carries it to its end with time skipped, and returns its id.
async fn waited(rig: &Rig, seconds: u64) -> RunId {
    let document = one_wait(seconds);
    let manifests: &[&str] = &[];
    rig.deployments
        .deploy(&shop(), &[kept("one-wait", &document, manifests)]);
    let graphs = graphs();
    let body = async {
        let run = (rig.start_by(&document, &json!({}), &graphs, &Behind(BEHIND))).await;
        rig.skip_time(&run).await;
        rig.ended(&run).await;
        run
    };
    rig.serving(&graphs, Box::pin(body)).await
}

/// Returns the instant of `event`.
fn time_of(event: &HistoryEvent) -> Instant {
    let time = event.event_time.unwrap();
    let after = Duration::new(
        time.seconds.try_into().unwrap(),
        time.nanos.try_into().unwrap(),
    );
    Instant::of(UNIX_EPOCH + after)
}

/// Returns the length of the first timer that `history` holds, and the program's time as it asked for it: that of the start of the task that asked for it.
fn first_timer(history: &[HistoryEvent]) -> (Duration, Instant) {
    let started = (history.iter())
        .position(|event| event.event_type() == EventType::TimerStarted)
        .unwrap();
    let Some(Attributes::TimerStartedEventAttributes(timer)) = &history[started].attributes else {
        panic!("a timer's start holds no timer");
    };
    let length = timer.start_to_fire_timeout.unwrap();
    let length = Duration::new(
        length.seconds.try_into().unwrap(),
        length.nanos.try_into().unwrap(),
    );
    let task = (history[..started].iter())
        .rfind(|event| event.event_type() == EventType::WorkflowTaskStarted)
        .unwrap();
    (length, time_of(task))
}

/// Returns `seconds` as a length to the millisecond above, as the program counts one.
fn to_the_millisecond_above(seconds: f64) -> Duration {
    let length = duration_of(seconds).unwrap();
    let whole = Duration::from_millis(u64::try_from(length.as_millis()).unwrap());
    if whole < length {
        whole + Duration::from_millis(1)
    } else {
        whole
    }
}

/// A timer that the first step sets ends at its instant, as it would had the start been carried out at once: it is counted from the program's time as it asks for it, and not from the start's instant (Temporal runner §3).
///
/// Scenario: a start of a workflow whose first step sets a wait of 30 seconds is taken 5 seconds before its program begins, and carried to its end with time skipped.
///
/// Expected behavior:
/// - the length of the timer, as the program's history holds it, is the time from the program's time as it asked for it, the start of the task that asked, to the start's instant and 30 seconds, to the millisecond above;
/// - which is less than the wait by at least the 5 seconds.
///
/// It breaks where a timer is counted from the step's own time, the start's instant for the first step.
#[test]
fn a_timer_that_the_first_step_sets_ends_at_its_instant() {
    carried(LIMIT, |rig| async move {
        let run = waited(&rig, 30).await;
        let started_at = rig.record(&run).await.run.started_at;
        let (length, issued_at) = first_timer(&rig.history(&run).await);
        let at = started_at.later_by(Duration::from_secs(30));
        let left = at.seconds_since(issued_at).as_f64().unwrap();
        assert_eq!(length, to_the_millisecond_above(left));
        assert!(
            length <= Duration::from_secs(30).checked_sub(BEHIND).unwrap(),
            "{length:?}"
        );
    });
}

/// A timer whose instant has passed as the program asks for it ends at once: it is of no length, which Temporal takes, and fires at once.
///
/// Scenario: a start of a workflow whose first step sets a wait of 1 second is taken 5 seconds before its program begins, and carried to its end with time skipped.
///
/// Expected behavior:
/// - the run ends;
/// - the length of the timer, as the program's history holds it, is none, and the history holds that it fired;
/// - no task of the program failed.
///
/// It breaks where the timer is counted from the step's own time, the start's instant for the first step: it then lasts the wait.
#[test]
fn a_timer_whose_instant_has_passed_ends_at_once() {
    carried(LIMIT, |rig| async move {
        let run = waited(&rig, 1).await;
        let history = rig.history(&run).await;
        let (length, _) = first_timer(&history);
        assert_eq!(length, Duration::ZERO);
        let count = |kind: EventType| {
            let of_kind = history.iter().filter(|event| event.event_type() == kind);
            of_kind.count()
        };
        assert_eq!(count(EventType::TimerFired), 1);
        assert_eq!(count(EventType::WorkflowTaskFailed), 0);
    });
}

/// Carries the suite's case `name` to its end with time skipped, and returns the history of its program.
async fn history_of(rig: &Rig, name: &str) -> Vec<HistoryEvent> {
    let case = case(name).unwrap();
    rig.deploy(&case);
    let graphs = graphs();
    let body = async {
        let run = rig.start(&case, &graphs).await;
        rig.skip_time(&run).await;
        rig.ended(&run).await;
        run
    };
    let run = rig.serving(&graphs, Box::pin(body)).await;
    rig.history(&run).await
}

/// Returns what `event` asks Temporal for, where it is a command's, with the id of the event that ended the task that asked: a timer, with its length, or an activity, with its type and its id.
fn asked_of(event: &HistoryEvent) -> Option<(Asked, i64)> {
    match &event.attributes {
        Some(Attributes::TimerStartedEventAttributes(timer)) => {
            let length = timer.start_to_fire_timeout.unwrap();
            let task = timer.workflow_task_completed_event_id;
            Some((Asked::Timer(length.seconds), task))
        }
        Some(Attributes::ActivityTaskScheduledEventAttributes(activity)) => {
            let type_name = activity.activity_type.clone().unwrap().name;
            let task = activity.workflow_task_completed_event_id;
            Some((
                Asked::Activity(type_name, activity.activity_id.clone()),
                task,
            ))
        }
        _ => None,
    }
}

/// What a program asked Temporal for, as its history holds it.
#[derive(Debug, PartialEq, Eq)]
enum Asked {
    /// A timer, with its length's whole seconds.
    Timer(i64),
    /// An activity, with its type and its id.
    Activity(String, String),
}

/// A step's commands are issued in their order, and the record's write after them, in the order in which the program's history holds what it asked for.
///
/// Scenario: the case `two_waits`, whose first step asks for a timer of 60 seconds and then one of 30, is carried to its end with time skipped.
///
/// Expected behavior:
/// - after the reading of the start, the history holds the timer of 60 seconds, then that of 30, each less what the reading took, then the write of the record, each asked in one task.
///
/// It breaks where a step's commands are issued in the reverse of their order.
#[test]
fn a_step_s_commands_are_issued_in_their_order_and_then_the_record_s_write() {
    carried(LIMIT, |rig| async move {
        let history = history_of(&rig, "two_waits").await;
        let first_step: Vec<(Asked, i64)> = (history.iter().filter_map(asked_of))
            .skip(1)
            .take(3)
            .collect();
        let (asked, tasks): (Vec<Asked>, Vec<i64>) = first_step.into_iter().unzip();
        let Some(Asked::Activity(written, _)) = asked.get(2) else {
            panic!("no write of the record follows the two timers: {asked:?}");
        };
        assert_eq!(written, RECORD_WRITE);
        let lengths = [&asked[0], &asked[1]].map(|asked| match asked {
            Asked::Timer(length) => *length,
            Asked::Activity(_, _) => panic!("an activity before the record's write: {asked:?}"),
        });
        assert!(
            lengths[0] > lengths[1],
            "the timer of 60 seconds first: {lengths:?}"
        );
        assert!(tasks.windows(2).all(|pair| pair[0] == pair[1]), "{tasks:?}");
    });
}

/// The reading of a start is asked first and once, under the id `start-read` (Temporal runner §8, law E1).
///
/// Scenario: the case `thin_small` is carried to its end with time skipped, and its program's history is read.
///
/// Expected behavior:
/// - the first thing that the program asked for is an activity of the type `kinegraph.start_read`, under the id `start-read`;
/// - the history holds no other activity of that type.
///
/// It breaks where the reading is asked under another id, and where a write of the record is asked before it.
#[test]
fn the_reading_of_a_start_is_asked_first_and_once_under_its_id() {
    carried(LIMIT, |rig| async move {
        let history = history_of(&rig, "thin_small").await;
        let asked: Vec<Asked> = (history.iter().filter_map(asked_of))
            .map(|(asked, _)| asked)
            .collect();
        let reading = Asked::Activity(START_READ.to_owned(), "start-read".to_owned());
        assert_eq!(asked.first(), Some(&reading), "{asked:?}");
        let readings = (asked.iter()).filter(
            |asked| matches!(asked, Asked::Activity(type_name, _) if type_name == START_READ),
        );
        assert_eq!(readings.count(), 1, "{asked:?}");
    });
}

/// An activity of a job is scheduled with one attempt of Temporal's, so that Temporal never tries an attempt again, and the machine alone decides another.
///
/// Scenario: the case `thin_big`, whose refund is a job, is started, with no worker of the refund's kind; its program's history is read until it schedules the refund's activity.
///
/// Expected behavior:
/// - the activity is scheduled with a retry policy whose most attempts is 1.
///
/// It breaks where the program tells Temporal no most attempts, 0, which Temporal takes for no limit.
#[test]
fn an_activity_is_scheduled_with_one_attempt() {
    carried(LIMIT, |rig| async move {
        let case = case("thin_big").unwrap();
        rig.deploy(&case);
        let graphs = graphs();
        let body = async {
            let run = rig.start(&case, &graphs).await;
            begins("the wait for a job's activity to be scheduled");
            loop {
                let history = rig.history(&run).await;
                let mut jobs = (history.iter()).filter_map(|event| match &event.attributes {
                    Some(Attributes::ActivityTaskScheduledEventAttributes(activity)) => {
                        let type_name = &activity.activity_type.as_ref().unwrap().name;
                        (type_name != START_READ && type_name != RECORD_WRITE).then_some(activity)
                    }
                    _ => None,
                });
                if let Some(job) = jobs.next() {
                    return job.retry_policy.as_ref().unwrap().maximum_attempts;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        };
        let most = rig.serving(&graphs, Box::pin(body)).await;
        assert_eq!(most, 1);
    });
}
