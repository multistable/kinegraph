// SPDX-License-Identifier: Apache-2.0
//! The jobs that a worker's `take` is handed (local §4, worker §2): each the attempt as its step wrote it, with no connection, a deadline its `timeout_seconds` after its hand-out, and a trace made at its hand-out; the first limit that the store keeps of a hand-out; and the reply, as the worker's schema has it.

use std::time::Duration;

use at_once::at_once;
use kept_live_runs::{FirstLimit, KeptLiveRuns, Limit, NotHandedOut, NotRead};
use kinegraph_runner::Unavailable;
use runs::{Command, Job, RunId, Work};
use serde_json::{Value, json};
use validator::Validator;

use crate::driver::{handed, settle_each, take};
use crate::plants::{Method, Plant};
use crate::{Server, case, on_one_thread, shop};

/// The schema of the worker's calls that the crates publish.
const SCHEMA: &str = include_str!("../../../../../../../contracts/schemas/worker.v1.json");

/// Returns the run of `job`.
pub(crate) fn run_of(job: &Job) -> &RunId {
    let Work::Effect {
        kind: _,
        version: _,
        run,
        node: _,
        tag: _,
        config: _,
        connection: _,
        secrets: _,
    } = &job.work;
    run
}

/// Returns whether `trace` is written as version `00` of the Trace Context writes `traceparent`, with flags `00`: a trace's id of 32 lower-case hexadecimal digits and a parent's of 16, neither all zero.
fn is_trace(trace: &str) -> bool {
    let parts: Vec<&str> = trace.split('-').collect();
    let hex = |part: &str, length: usize| {
        part.len() == length
            && part
                .chars()
                .all(|digit| matches!(digit, '0'..='9' | 'a'..='f'))
            && part.chars().any(|digit| digit != '0')
    };
    matches!(parts.as_slice(), ["00", id, parent, "00"] if hex(id, 32) && hex(parent, 16))
}

/// A job holds its attempt as the step that asked for it wrote it, names no connection, has its deadline `timeout_seconds` after its hand-out, which the store keeps as the attempt's first limit where it comes before the 90 seconds of a beat, and has a trace made at its hand-out, which another hand-out does not share.
///
/// Scenario: a run of the thin workflow whose refund fails twice is started; its first attempt is handed out and settled as failed; the clock is moved two seconds on and its second attempt is handed out.
///
/// Expected behavior:
/// - each job holds the key, the number, the node, the tag, the kind, the version, the configuration and the secrets of the attempt that its step wrote, in the space `shop`, with no connection;
/// - its deadline is its attempt's `timeout_seconds` after the instant at which it was handed out;
/// - its trace is written as `traceparent` is, version `00` with flags `00`, and the two jobs' traces differ;
/// - the second attempt's first limit, as the tables keep it, is its deadline, at the second job's deadline.
#[test]
fn a_job_holds_its_attempt_as_its_step_wrote_it_with_a_trace_of_its_own() {
    let server = Server::new();
    let retried = case("thin_retried");
    let (first, second, at) = on_one_thread(async {
        let (runner, _task) = server.going();
        let _ = server.start(&runner, &retried).await;
        let first = handed(&runner).await;
        settle_each(&runner, &retried, &first).await;
        let at = server.now().later_by(Duration::from_secs(2));
        server.move_to(at);
        (first, handed(&runner).await, at)
    });
    let attempts: Vec<runs::Attempt> = (server.store.written().into_iter())
        .flat_map(|written| written.commands)
        .filter_map(|command| match command {
            Command::Run(attempt) => Some(attempt),
            Command::SetTimer { key: _, at: _ } | Command::Finish { key: _, ended: _ } => None,
        })
        .collect();
    assert_eq!(attempts.len(), 2);
    let handed_at = [crate::instant(crate::AT), at];
    for ((jobs, attempt), handed_at) in [&first, &second].into_iter().zip(&attempts).zip(handed_at)
    {
        assert_eq!(jobs.len(), 1);
        let job = &jobs[0];
        assert_eq!(
            (&job.key, job.attempt, &job.space),
            (&attempt.job, attempt.attempt, &shop())
        );
        let Work::Effect {
            kind,
            version,
            run: _,
            node,
            tag,
            config,
            connection,
            secrets,
        } = &job.work;
        assert_eq!(
            (kind, version, node, tag),
            (&attempt.kind, &attempt.version, &attempt.node, &attempt.tag)
        );
        assert_eq!((config, secrets), (&attempt.config, &attempt.secrets));
        assert!(connection.is_none());
        let timeout = Duration::from_secs(u64::from(attempt.timeout_seconds.get()));
        assert_eq!(job.deadline, handed_at.later_by(timeout));
        assert!(is_trace(&job.trace), "{}", job.trace);
    }
    assert_ne!(first[0].trace, second[0].trace);
    let until = at.later_by(Duration::from_secs(60));
    let limits = at_once(server.store.tables().limits(until))
        .unwrap()
        .unwrap();
    let kept: Vec<_> = (limits.passed.iter())
        .map(|kept| (&kept.key, kept.first))
        .collect();
    let deadline = FirstLimit {
        limit: Limit::Deadline,
        at: second[0].deadline,
    };
    assert_eq!(kept, [(&attempts[1].key, deadline)]);
}

/// What `take` answers passes the definition `TakeReply` of the worker's schema.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents is stepped to its open attempt, and a worker takes it with no wait; then takes again.
///
/// Expected behavior:
/// - the reply of one job, and the reply of none, each written as JSON, meet every keyword of `TakeReply`, read with the schema's definitions.
#[test]
fn what_take_answers_passes_the_worker_schema() {
    let server = Server::new();
    let replies = on_one_thread(async {
        let (runner, _task) = server.going();
        let _ = server.start(&runner, &case("thin_big")).await;
        let _ = runner.idle().await.unwrap();
        let one = runner.take(&shop(), &take(None)).await.unwrap();
        let none = runner.take(&shop(), &take(None)).await.unwrap();
        [one, none]
    });
    let schema: Value = serde_json::from_str(SCHEMA).unwrap();
    let definition = Validator::new(&json!({
        "$schema": schema["$schema"],
        "$defs": schema["$defs"],
        "$ref": "#/$defs/TakeReply",
    }))
    .unwrap();
    assert_eq!(
        replies
            .iter()
            .map(|reply| reply.jobs.len())
            .collect::<Vec<_>>(),
        [1, 0]
    );
    for reply in &replies {
        let written = serde_json::to_value(reply).unwrap();
        let unmet = definition.unmet(&written);
        assert!(
            unmet.is_empty(),
            "{written}: {} keywords unmet",
            unmet.len()
        );
    }
}

/// A `take` of which no attempt is handed out because the store did not serve a hand-out, or the read of a run's record that a hand-out makes, or did not answer its read of the attempts that may be handed out, whatever the cause, is answered unavailable; one that was handed some is given them.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents is stepped to its open attempt, and a worker takes while the store does not serve that read; then takes again. The same, the store not serving the attempt's hand-out. The same, the store refusing the first hand-out as made from another record, so that the task reads the record again at the next, and not serving that read; the worker takes three times. The same, the store unable to read back what it holds of the attempts at that read. Then two such runs, the second started a second after the first, so that the first's attempt is ready first, the store not serving the first hand-out; a worker takes, with no wait.
///
/// Expected behavior:
/// - the first `take` is answered unavailable, and the second is handed the attempt, both where the read and where the hand-out is not served;
/// - where the record's read is not served, the first `take` is handed nothing, the second is answered unavailable, and the third is handed the attempt;
/// - where the store cannot read back the attempts, the first `take` is answered unavailable too, and the second is handed the attempt;
/// - of the two runs, the worker is handed the second run's attempt alone.
#[test]
fn a_take_that_the_store_does_not_serve_is_unavailable() {
    let plants = [
        (Method::ReadyAttempts, Plant::Unread(NotRead::Unavailable)),
        (Method::HandOut, Plant::HandedOut(NotHandedOut::Unavailable)),
        (Method::ReadyAttempts, Plant::Unread(NotRead::Unreadable)),
    ];
    for (method, plant) in plants {
        let server = Server::new();
        server.store.plant(method, 1, plant);
        on_one_thread(async {
            let (runner, _task) = server.going();
            let _ = server.start(&runner, &case("thin_big")).await;
            let _ = runner.idle().await.unwrap();
            let first = runner.take(&shop(), &take(None)).await;
            assert_eq!(first, Err(Unavailable), "{method:?}");
            assert_eq!(handed(&runner).await.len(), 1, "{method:?}");
        });
    }
    record_unserved();
    let server = Server::new();
    let plant = Plant::HandedOut(NotHandedOut::Unavailable);
    server.store.plant(Method::HandOut, 1, plant);
    let (other, jobs) = on_one_thread(async {
        let (runner, _task) = server.going();
        let _ = server.start(&runner, &case("thin_big")).await;
        server.move_to(server.now().later_by(Duration::from_secs(1)));
        let other = server.start(&runner, &case("thin_big")).await;
        (other, handed(&runner).await)
    });
    let handed: Vec<&RunId> = jobs.iter().map(run_of).collect();
    assert_eq!(handed, vec![&other]);
}

/// A `take` whose hand-out's read of the run's record the store does not serve is answered unavailable: the first hand-out refused as made from another record, the next read of the record not served.
fn record_unserved() {
    let server = Server::new();
    let plant = Plant::HandedOut(NotHandedOut::OtherRecord);
    server.store.plant(Method::HandOut, 1, plant);
    on_one_thread(async {
        let (runner, _task) = server.going();
        let _ = server.start(&runner, &case("thin_big")).await;
        assert_eq!(handed(&runner).await.len(), 0);
        let next = server.store.calls(Method::Parts) + 1;
        let plant = Plant::PartsUnread(kept_runs::NotRead::Unavailable);
        server.store.plant(Method::Parts, next, plant);
        let _ = runner.idle().await.unwrap();
        let second = runner.take(&shop(), &take(None)).await;
        assert_eq!(second, Err(Unavailable));
        assert_eq!(handed(&runner).await.len(), 1);
    });
}

/// A run whose input nests as deep as a value may goes on: its record's run part stands one level above the input, past the 127 levels that `serde_json` reads by its default.
///
/// Scenario: a run of the thin workflow is started with an order of 500 cents and, beside it, a member `deep` of lists nested 127 levels around the number 1, so that the input nests 128 deep, the deepest that a value may (bounds §1); the runner steps it to its open attempt, and a worker takes with no wait.
///
/// Expected behavior:
/// - the run's record, as the tables hold it, reads back with that input;
/// - the worker is handed the run's one job.
#[test]
fn a_run_whose_input_nests_as_deep_as_a_value_may_goes_on() {
    let server = Server::new();
    let nested = (0..127).fold(json!(1), |inner, _| json!([inner]));
    let mut deep = case("thin_big");
    deep.event = json!({"cents": 500, "deep": nested});
    let (run, jobs) = on_one_thread(async {
        let (runner, _task) = server.going();
        let run = server.start(&runner, &deep).await;
        (run, handed(&runner).await)
    });
    assert_eq!(server.record(&run).run.input, deep.event);
    let handed: Vec<&RunId> = jobs.iter().map(run_of).collect();
    assert_eq!(handed, vec![&run]);
}
