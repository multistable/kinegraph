// SPDX-License-Identifier: Apache-2.0
//! What a run's program asks Temporal for, read from the program's history on Temporal's development server, which is exact: the length of each timer, those before a job's attempts among them, the order and the ids of what is asked, and the queue, the limits and the most attempts of a job's activity.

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

/// A clock that shows the server's time and a length more: a start taken by it is taken, as the run has it, that long after the server took it.
struct Ahead(Duration);

impl Clock for Ahead {
    fn now(&self) -> Instant {
        SystemClock.now().later_by(self.0)
    }

    fn until(&self, at: Instant) -> impl Future<Output = ()> + Send {
        let ahead = u64::try_from(self.0.as_millis()).unwrap();
        let at = Duration::from_millis(at.unix_milliseconds() - ahead);
        SystemClock.until(Instant::of(UNIX_EPOCH + at))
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

/// Returns a workflow of one job, a refund of at most `seconds` seconds at each of two attempts, the second 20 seconds after the first at the soonest.
fn one_job(seconds: u64) -> String {
    json!({
        "kinegraph": 1,
        "name": "one-job",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {
                "id": "refund",
                "kind": "shop.refund@1",
                "with": {"order_id": "o1"},
                "timeout_seconds": seconds,
                "retry": {"attempts": 2, "first_seconds": 20}
            }
        ],
        "edges": [{"from": "start", "to": "refund"}]
    })
    .to_string()
}

/// Deploys [`one_job`] of `seconds`, beside the manifest of `shop.refund`, and returns its document.
fn deployed_job(rig: &Rig, seconds: u64) -> String {
    let document = one_job(seconds);
    let manifests = case("thin_big").unwrap().manifests;
    rig.deployments
        .deploy(&shop(), &[kept("one-job", &document, manifests)]);
    document
}

/// What Temporal holds of the activity of a job: its queue, each of its three limits, and the most attempts that Temporal makes of it.
#[derive(Debug, PartialEq, Eq)]
struct Scheduled {
    /// The queue on which a worker is handed it.
    queue: String,
    /// How long it may wait for a worker to start it.
    schedule_to_start: Duration,
    /// How long it may run once a worker started it.
    start_to_close: Duration,
    /// How long it may go with no heartbeat.
    heartbeat: Duration,
    /// The most attempts that Temporal makes of it.
    attempts: i32,
}

/// Returns what `event` schedules, where it schedules the activity of a job, and none of the server's own.
fn job_scheduled(event: &HistoryEvent) -> Option<Scheduled> {
    let Some(Attributes::ActivityTaskScheduledEventAttributes(activity)) = &event.attributes else {
        return None;
    };
    let type_name = &activity.activity_type.as_ref().unwrap().name;
    if type_name == START_READ || type_name == RECORD_WRITE {
        return None;
    }
    Some(Scheduled {
        queue: activity.task_queue.as_ref().unwrap().name.clone(),
        schedule_to_start: activity
            .schedule_to_start_timeout
            .unwrap()
            .try_into()
            .unwrap(),
        start_to_close: activity.start_to_close_timeout.unwrap().try_into().unwrap(),
        heartbeat: activity.heartbeat_timeout.unwrap().try_into().unwrap(),
        attempts: activity.retry_policy.as_ref().unwrap().maximum_attempts,
    })
}

/// Returns what `history` holds that was asked for of the one job of its program, in order: `attempt` for each activity of the job, and `timer` for each timer.
fn of_the_job(history: &[HistoryEvent]) -> Vec<&'static str> {
    (history.iter())
        .filter_map(|event| {
            let timer = event.event_type() == EventType::TimerStarted;
            let job = job_scheduled(event).map(|_| "attempt");
            job.or_else(|| timer.then_some("timer"))
        })
        .collect()
}

/// Reads the history of the program of `run` until it holds something asked for of its job, and returns it as it then is.
async fn asked_of_the_job(rig: &Rig, run: &RunId) -> Vec<HistoryEvent> {
    begins("the wait for a program to ask for its job");
    loop {
        let history = rig.history(run).await;
        if !of_the_job(&history).is_empty() {
            return history;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// An activity of a job is scheduled with one attempt of Temporal's, so that Temporal never tries an attempt again and the machine alone decides another; with the limits that keep what the worker page says of an attempt; and on its kind's queue (Temporal runner §5).
///
/// Scenario: a run of a workflow of one job, whose `timeout_seconds` is 120, is started, where the settings name no queue for the namespace `shop` and no worker asks on its queue; its program's history is read until it schedules the job's activity. The job may take longer than the 90 seconds with no heartbeat, since Temporal writes down a heartbeat's limit past the job's own as the job's own.
///
/// Expected behavior:
/// - the activity is scheduled with a retry policy whose most attempts is 1;
/// - it may wait 120 seconds for a worker to start it, run for 120 seconds once one did, and go 90 seconds with no heartbeat;
/// - its queue is `shop`, the namespace's own name.
///
/// It breaks where the program tells Temporal no most attempts, 0, which Temporal takes for no limit; where it leaves out how long the activity may wait for a worker, or go with no heartbeat, either of which Temporal then takes for no limit; where it gives one of the two the other's length; and where the activity goes to another queue.
#[test]
fn an_activity_is_scheduled_with_one_attempt() {
    carried(LIMIT, |rig| async move {
        let document = deployed_job(&rig, 120);
        let graphs = graphs();
        let body = async {
            let run = rig.start_of(&document, &json!({}), &graphs).await;
            asked_of_the_job(&rig, &run).await
        };
        let history = rig.serving(&graphs, Box::pin(body)).await;
        assert_eq!(
            history.iter().find_map(job_scheduled).unwrap(),
            Scheduled {
                queue: "shop".to_owned(),
                schedule_to_start: Duration::from_secs(120),
                start_to_close: Duration::from_secs(120),
                heartbeat: Duration::from_secs(90),
                attempts: 1,
            }
        );
    });
}

/// A job's next attempt waits for a timer of its own, which ends at the instant before which the attempt must not start, counted from the program's time as it asks for it (Temporal runner §3, §5).
///
/// Scenario: a run of a workflow of one job, of 1 second at each of two attempts, the second 20 seconds after the first, is carried to its end with time skipped, and no worker asks on the job's queue: so Temporal ends each attempt once it waited its second.
///
/// Expected behavior:
/// - the record holds two attempts of the job, each failed with `attempt.no_worker`, the second ready 20 seconds after the first ended;
/// - the one timer that the program's history holds lasts 20 seconds, the time from the program's time as it asked for it to the instant at which the second attempt is ready, to the millisecond above;
/// - the history holds the first attempt's activity, the timer, and then the second's.
///
/// It breaks where the program schedules the next attempt's activity at once, with no wait.
#[test]
fn a_job_s_next_attempt_waits_for_a_timer_that_ends_at_its_instant() {
    carried(LIMIT, |rig| async move {
        let document = deployed_job(&rig, 1);
        let graphs = graphs();
        let body = async {
            let run = rig.start_of(&document, &json!({}), &graphs).await;
            rig.skip_time(&run).await;
            rig.ended(&run).await;
            run
        };
        let run = rig.serving(&graphs, Box::pin(body)).await;
        let record = rig.record(&run).await;
        let firing = (record.firings.iter()).find(|firing| firing.node.0 == "refund");
        let attempts = &firing.unwrap().work.as_ref().unwrap().attempts;
        let failed = (attempts.iter().flat_map(|attempt| &attempt.failure))
            .map(|failure| failure.error.error_type.0.as_str());
        assert_eq!(failed.collect::<Vec<_>>(), ["attempt.no_worker"; 2]);
        let ready_at = attempts[1].ready_at;
        let wait = Duration::from_secs(20);
        assert_eq!(ready_at, attempts[0].ended_at.unwrap().later_by(wait));

        let history = rig.history(&run).await;
        let (length, issued_at) = first_timer(&history);
        let left = ready_at.seconds_since(issued_at).as_f64().unwrap();
        assert_eq!((length, to_the_millisecond_above(left)), (wait, wait));
        assert_eq!(of_the_job(&history), ["attempt", "timer", "attempt"]);
    });
}

/// A job's wait is counted from the program's time as it asks for the wait, and not from the instant of the step that asks for the job: a run whose start was taken by a clock that is ahead of Temporal's holds its first attempt back until the start's instant, before which that attempt must not start (Temporal runner §3).
///
/// Scenario: a run of a workflow of one job is started by a clock that is a minute ahead, as long as the test may last, so the start's instant has not come as the program asks for the job; and the program's history is read until it holds something asked for of the job.
///
/// Expected behavior:
/// - the first thing asked for of the job is a timer, and no activity;
/// - the timer's length is the time from the program's time as it asked for it to the run's `started_at`, to the millisecond above.
///
/// It breaks where the wait is counted from the step's own instant, which is the start's for the first step: the program then schedules the activity at once, before the instant at which it may start.
#[test]
fn a_job_s_first_attempt_waits_for_the_instant_of_a_start_by_a_clock_that_is_ahead() {
    carried(LIMIT, |rig| async move {
        let document = deployed_job(&rig, 1);
        let graphs = graphs();
        let body = async {
            let run = (rig.start_by(&document, &json!({}), &graphs, &Ahead(LIMIT))).await;
            let history = asked_of_the_job(&rig, &run).await;
            (run, history)
        };
        let (run, history) = rig.serving(&graphs, Box::pin(body)).await;
        assert_eq!(of_the_job(&history), ["timer"]);
        let (length, issued_at) = first_timer(&history);
        let started_at = rig.record(&run).await.run.started_at;
        let left = started_at.seconds_since(issued_at).as_f64().unwrap();
        assert_eq!(length, to_the_millisecond_above(left));
    });
}
