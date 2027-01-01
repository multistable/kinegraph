// SPDX-License-Identifier: Apache-2.0
//! `runs wait`, run as the program runs it against a server of the test's own: a run that has ended, one that ends while the leaf waits, a held read that comes back with the run not ended, the leaf's time, a run that is not there, a server's problem on a held read and on the last whole read, and a server that is away.

use std::net::TcpListener;
use std::num::NonZeroU32;

use kinegraph_cli_runs::Leaf;
use output::{Asks, Effect, Lasting, ReadResult, ResultSchema};
use serde_json::{Value, json};

use crate::aids::{line_of, timed};
use crate::answering::{Answer, Answering};

/// Returns a run's record numbered `number`, of the run `r1`, which is running.
fn running(number: u64) -> Value {
    let run = json!({"run": "r1", "status": "running", "started_at": "2026-12-26T10:00:00Z"});
    json!({"number": number, "run": run, "firings": [{"node": "refund"}], "tokens": []})
}

/// Returns a run's record numbered `number`, of the run `r1`, which has completed.
fn completed(number: u64) -> Value {
    let mut record = running(number);
    record["run"]["status"] = json!("completed");
    record["run"]["ended_at"] = json!("2026-12-26T10:00:05Z");
    record
}

/// Returns the line of `runs wait r1`, asked of the server at `server` about the space `shop`, described with the time that its description states.
fn waited(server: &str) -> Value {
    let leaf = Leaf::Wait;
    let args = json!({"run": "r1", "server": server, "space": "shop"});
    line_of(leaf, &leaf.description().unwrap(), &args)
}

/// Returns the problem by which a server refuses a call for `reason`, of the class `code`, with `status`.
pub(crate) fn problem(reason: &str, code: &str, status: u16) -> Value {
    json!({
        "type": format!("/v1/reasons/{reason}"),
        "status": status,
        "title": format!("The sentence of {reason}."),
        "code": code,
        "reason": reason,
        "details": {},
        "fix": format!("The fix of {reason}."),
    })
}

/// Returns, of `line`, the refusal's code, reason, message and details and the line's fix, beside the same of `problem`, its title as the message.
fn carried(line: &Value, problem: &Value) -> ([Value; 5], [Value; 5]) {
    let error = &line["error"];
    let of_line = [
        &error["code"],
        &error["reason"],
        &error["message"],
        &error["details"],
        &line["fix"],
    ];
    let of_problem = [
        &problem["code"],
        &problem["reason"],
        &problem["title"],
        &problem["details"],
        &problem["fix"],
    ];
    (of_line.map(Value::clone), of_problem.map(Value::clone))
}

/// Returns the commands of the next actions of `line`.
fn commands(line: &Value) -> Vec<&str> {
    (line["next_actions"].as_array().unwrap().iter())
        .map(|action| action["command"].as_str().unwrap())
        .collect()
}

/// `runs wait` is described as a read of a server that takes 100 seconds at most, whose result, the record as `runs read` gives it, is untrusted.
///
/// Scenario: the description of `runs wait` is read.
///
/// Expected behavior:
/// - its effect is `read`, and its result untrusted;
/// - it asks a server, with the permission `read`;
/// - it finishes, within 100 seconds, its result's schema `runs read`'s;
/// - its template is the run, then `--out`, `--server` and `--space`.
#[test]
fn runs_wait_is_a_read_of_100_seconds_whose_record_is_untrusted() {
    let description = Leaf::Wait.description().unwrap();
    let fields = description.leaf();

    assert_eq!((fields.effect, fields.untrusted), (Effect::Read, true));
    assert_eq!(
        fields.asks,
        Asks::Server {
            permissions: vec![access::Permission::Read]
        }
    );
    assert_eq!(
        fields.lasting,
        Lasting::Finishes {
            result: ResultSchema::of::<ReadResult>(),
            timeout_seconds: NonZeroU32::new(100).unwrap(),
        }
    );
    assert_eq!(
        fields.template,
        "kinegraph runs wait <run> [--out <out>] [--server <server>] [--space <space>]"
    );
}

/// A run that has ended is answered at once, with the record that the first read gives.
///
/// Scenario: a server answers `runs wait r1` with the whole record of a run that has ended, and serves no other call.
///
/// Expected behavior:
/// - the server is asked one call, of `run` alone;
/// - the line is a result, untrusted, whose result is that record;
/// - its one next action describes `runs wait`.
#[test]
fn a_run_that_has_ended_is_answered_at_once() {
    let answering = Answering::each(vec![Answer::Reply(completed(5))]);

    let line = waited(&answering.address);

    assert_eq!(answering.asked_each(), [json!({"run": "r1"})]);
    assert_eq!(
        (&line["ok"], &line["untrusted"], &line["result"]),
        (&json!(true), &json!(true), &completed(5)),
        "{line}"
    );
    assert_eq!(commands(&line), ["kinegraph describe runs wait"]);
}

/// A run that ends while the leaf waits is answered then: the leaf holds a read after the record's number for 60 seconds, and once an update shows the run ended reads the whole record once more and gives it, in one line.
///
/// Scenario: a server answers `runs wait r1` first with the record of a live run, numbered 3; then with an update, numbered 5, that shows the run ended; then with the whole record, numbered 5.
///
/// Expected behavior:
/// - the server is asked `run` alone, then `run`, `after` 3 and `wait_seconds` 60, then `run` alone;
/// - the line is a result whose result is the last whole record, not the update.
#[test]
fn a_run_that_ends_while_the_leaf_waits_is_answered_then() {
    let update = json!({"number": 5, "run": completed(5)["run"], "firings": [], "tokens": []});
    let answering = Answering::each(vec![
        Answer::Reply(running(3)),
        Answer::Reply(update),
        Answer::Reply(completed(5)),
    ]);

    let line = waited(&answering.address);

    assert_eq!(
        answering.asked_each(),
        [
            json!({"run": "r1"}),
            json!({"run": "r1", "after": 3, "wait_seconds": 60}),
            json!({"run": "r1"}),
        ]
    );
    assert_eq!(
        (&line["ok"], &line["result"]),
        (&json!(true), &completed(5)),
        "{line}"
    );
}

/// The leaf asks again where a held read comes back with the run not ended, after the number of each reply.
///
/// Scenario: a server answers `runs wait r1` with the record of a live run, numbered 3; then a held read with nothing new, numbered 3 and with no `run`; then with an update, numbered 4, whose run is live; then with an update, numbered 6, that shows the run ended; then with the whole record, numbered 6.
///
/// Expected behavior:
/// - the held reads are asked after 3, after 3 again, then after 4, each held 60 seconds;
/// - then the whole record is read, and is the line's result.
#[test]
fn a_held_read_that_comes_back_with_the_run_not_ended_is_asked_again() {
    let going_on = json!({"number": 4, "run": running(4)["run"], "firings": []});
    let ending = json!({"number": 6, "run": completed(6)["run"], "firings": []});
    let answering = Answering::each(vec![
        Answer::Reply(running(3)),
        Answer::Reply(json!({"number": 3, "firings": [], "tokens": []})),
        Answer::Reply(going_on),
        Answer::Reply(ending),
        Answer::Reply(completed(6)),
    ]);

    let line = waited(&answering.address);

    let held = |after: u64| json!({"run": "r1", "after": after, "wait_seconds": 60});
    assert_eq!(
        answering.asked_each(),
        [
            json!({"run": "r1"}),
            held(3),
            held(3),
            held(4),
            json!({"run": "r1"})
        ]
    );
    assert_eq!(
        (&line["ok"], &line["result"]),
        (&json!(true), &completed(6)),
        "{line}"
    );
}

/// A leaf whose time is up before the run has ended is refused as `leaf_timed_out`, by the time that its description states.
///
/// Scenario: `runs wait r1` is described with a time of 1 second; its server answers the first read with the record of a live run, and holds the read after it open, unanswered.
///
/// Expected behavior:
/// - the server is asked the whole record, then the read held after 1;
/// - the line is `leaf_timed_out`, its details the 1 second.
#[test]
fn a_leaf_whose_time_is_up_before_the_run_has_ended_is_timed_out() {
    let answering = Answering::each(vec![Answer::Reply(running(1)), Answer::Silent]);
    let args = json!({"run": "r1", "server": answering.address, "space": "shop"});

    let line = line_of(Leaf::Wait, &timed(Leaf::Wait, NonZeroU32::MIN), &args);

    assert_eq!(
        answering.asked_each(),
        [
            json!({"run": "r1"}),
            json!({"run": "r1", "after": 1, "wait_seconds": 60})
        ]
    );
    assert_eq!(
        (&line["error"]["reason"], &line["error"]["details"]),
        (&json!("leaf_timed_out"), &json!({"timeout_seconds": 1})),
        "{line}"
    );
}

/// A run that is not there is the server's problem, carried whole.
///
/// Scenario: a server answers `runs wait r1` with the problem `not_found`.
///
/// Expected behavior:
/// - the server is asked one call, of `run` alone;
/// - the line is a refusal whose code, reason, message, details and fix are the problem's.
#[test]
fn a_run_that_is_not_there_is_refused_as_the_server_says() {
    let not_found = problem("not_found", "not_found", 404);
    let answering = Answering::each(vec![Answer::Problem(not_found.clone())]);

    let line = waited(&answering.address);

    assert_eq!(answering.asked_each(), [json!({"run": "r1"})]);
    let (of_line, of_problem) = carried(&line, &not_found);
    assert_eq!(of_line, of_problem, "{line}");
}

/// A server's problem on a held read is the leaf's refusal, carried whole, and the leaf asks nothing more.
///
/// Scenario: `runs wait r1` is described with a time of 10 seconds; its server answers the first read with the record of a live run, numbered 3, and the read held after it with the problem `unavailable`.
///
/// Expected behavior:
/// - the server is asked the whole record, then the read held after 3;
/// - the line is a refusal whose code, `transient`, reason, message, details and fix are the problem's.
#[test]
fn a_problem_on_a_held_read_is_refused_as_the_server_says() {
    let unavailable = problem("unavailable", "transient", 503);
    let answering = Answering::each(vec![
        Answer::Reply(running(3)),
        Answer::Problem(unavailable.clone()),
    ]);
    let args = json!({"run": "r1", "server": answering.address, "space": "shop"});

    let line = line_of(
        Leaf::Wait,
        &timed(Leaf::Wait, NonZeroU32::new(10).unwrap()),
        &args,
    );

    assert_eq!(
        answering.asked_each(),
        [
            json!({"run": "r1"}),
            json!({"run": "r1", "after": 3, "wait_seconds": 60})
        ]
    );
    assert_eq!(line["error"]["code"], json!("transient"), "{line}");
    let (of_line, of_problem) = carried(&line, &unavailable);
    assert_eq!(of_line, of_problem, "{line}");
}

/// A server's problem on the last whole read, after an update showed the run ended, is the leaf's refusal, carried whole.
///
/// Scenario: a server answers `runs wait r1` with the record of a live run, numbered 3; then with an update, numbered 5, that shows the run ended; then the last whole read with the problem `not_found`.
///
/// Expected behavior:
/// - the server is asked `run` alone, then `run`, `after` 3 and `wait_seconds` 60, then `run` alone;
/// - the line is a refusal whose code, reason, message, details and fix are the problem's.
#[test]
fn a_problem_on_the_last_whole_read_is_refused_as_the_server_says() {
    let not_found = problem("not_found", "not_found", 404);
    let update = json!({"number": 5, "run": completed(5)["run"], "firings": []});
    let answering = Answering::each(vec![
        Answer::Reply(running(3)),
        Answer::Reply(update),
        Answer::Problem(not_found.clone()),
    ]);

    let line = waited(&answering.address);

    assert_eq!(
        answering.asked_each(),
        [
            json!({"run": "r1"}),
            json!({"run": "r1", "after": 3, "wait_seconds": 60}),
            json!({"run": "r1"}),
        ]
    );
    let (of_line, of_problem) = carried(&line, &not_found);
    assert_eq!(of_line, of_problem, "{line}");
}

/// A server that is away is `server_unreachable`, as the connection failed.
///
/// Scenario: `runs wait r1` asks a port of this machine that no one listens on, the listener that found it free let go before the leaf asks.
///
/// Expected behavior:
/// - the line is `server_unreachable`, `connection_failed`, and names that server.
#[test]
fn a_server_that_is_away_is_unreachable() {
    let free = TcpListener::bind("127.0.0.1:0").unwrap();
    let server = format!("http://{}", free.local_addr().unwrap());
    drop(free);

    let line = waited(&server);

    assert_eq!(
        (&line["error"]["reason"], &line["error"]["details"]),
        (
            &json!("server_unreachable"),
            &json!({"server": server, "why": "connection_failed"})
        ),
        "{line}"
    );
}
