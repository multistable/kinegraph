// SPDX-License-Identifier: Apache-2.0
//! What a worker's `beat` is answered (local §4; worker §3, §4): `go_on` while the attempt is the worker's, its instant written; `unknown` where the store holds no such attempt of the space, or the attempt was never handed out; `stop` once the attempt has ended, at any instant after; unavailable where the store did not serve the call and while the limits that came are not read, whatever the cause; and unreadable where the store cannot read back what it holds of the attempt.

use std::fmt::Write as _;
use std::num::NonZeroU32;

use access::Space;
use kept_live_runs::{NotBeaten, NotRead};
use kinegraph_runner::Unavailable;
use kinegraph_runner_local::NotAnswered;
use log::Level;
use runs::{BeatVerdict, Command, JobKey, Settle, SettleReply, Settlement};
use serde_json::json;
use sha2::{Digest as _, Sha256};

use crate::driver::{handed, take};
use crate::limits::{after, beat, made, settle_of, timed};
use crate::plants::{Method, Plant};
use crate::said::{listen, said_with};
use crate::{Server, case, on_one_thread, shop};

/// Returns the key of the job and the number of the attempt that the first step of `server` that asked for one asked for.
fn opened(server: &Server) -> (JobKey, NonZeroU32) {
    let asked = server.store.written().into_iter().find_map(|written| {
        (written.commands.into_iter()).find_map(|command| match command {
            Command::Run(attempt) => Some((attempt.job, attempt.attempt)),
            Command::SetTimer { key: _, at: _ } | Command::Finish { key: _, ended: _ } => None,
        })
    });
    asked.unwrap()
}

/// A `beat` is answered `go_on` while its attempt is the worker's, `unknown` of an attempt that the store does not hold or that was never handed out, and `stop` once the attempt has ended.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents is stepped to its open attempt; a worker beats it before it is handed out, and beats a job that no run has; then the attempt is handed out, beaten, and settled with the refund's result, and beaten again.
///
/// Expected behavior:
/// - before the hand-out, and of the job that no run has, `unknown`;
/// - after it, `go_on`, and `stop` once the attempt is settled and its run has completed.
#[test]
fn a_beat_is_answered_by_what_the_store_holds_of_its_attempt() {
    let server = Server::new();
    on_one_thread(async {
        let (runner, _task) = server.going();
        let _ = server.start(&runner, &case("thin_big")).await;
        let _ = runner.idle().await.unwrap();
        let (job, attempt) = opened(&server);
        let unknown = Ok(BeatVerdict::Unknown);
        assert_eq!(beat(&runner, &job, attempt).await, unknown);
        let other = JobKey("[\"elsewhere\"]".to_owned());
        assert_eq!(beat(&runner, &other, attempt).await, unknown);
        assert_eq!(handed(&runner).await.len(), 1);
        assert_eq!(beat(&runner, &job, attempt).await, Ok(BeatVerdict::GoOn));
        let result = Settlement::Result(json!({"refund_id": "r-1"}));
        let body = Settle {
            key: job.clone(),
            attempt,
            settlement: result,
        };
        assert_eq!(
            runner.settle(&shop(), &body).await,
            Ok(SettleReply::Accepted)
        );
        let _ = runner.idle().await.unwrap();
        assert_eq!(beat(&runner, &job, attempt).await, Ok(BeatVerdict::Stop));
    });
}

/// A `beat` that the store does not serve is answered unavailable, and the worker may beat again.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents is stepped and its attempt handed out; the worker beats it while the store does not serve the beat, and then once more.
///
/// Expected behavior:
/// - the first is answered unavailable, and the second `go_on`.
#[test]
fn a_beat_that_the_store_does_not_serve_is_unavailable() {
    let server = Server::new();
    let plant = Plant::Beaten(NotBeaten::Unavailable);
    server.store.plant(Method::Beat, 1, plant);
    on_one_thread(async {
        let (runner, _task) = server.going();
        let _ = server.start(&runner, &case("thin_big")).await;
        let job = handed(&runner).await.remove(0);
        assert_eq!(
            beat(&runner, &job.key, job.attempt).await,
            Err(NotAnswered::Unavailable)
        );
        assert_eq!(
            beat(&runner, &job.key, job.attempt).await,
            Ok(BeatVerdict::GoOn)
        );
    });
}

/// A `beat` whose attempt the store cannot read back is answered unreadable, and the worker may beat again; each such beat is said at `error`, naming the space, the SHA-256 of the attempt's key in lower-case hexadecimal and the case, and no line writes the key as it is (security §4).
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents is stepped and its attempt handed out; the worker beats it twice while the store cannot read back what it holds of the attempt, and then once more.
///
/// Expected behavior:
/// - the first two are answered unreadable, and the third `go_on`;
/// - two lines are said at `error` that hold the SHA-256 of the attempt's key, each of which names the space `shop` and that the store cannot read back what it holds of the attempt;
/// - no line holds the attempt's key as it is.
#[test]
fn a_beat_whose_attempt_the_store_cannot_read_back_is_unreadable() {
    listen();
    let server = Server::new();
    for number in [1, 2] {
        let plant = Plant::Beaten(NotBeaten::Unreadable);
        server.store.plant(Method::Beat, number, plant);
    }
    let job = on_one_thread(async {
        let (runner, _task) = server.going();
        let _ = server.start(&runner, &case("thin_big")).await;
        let job = handed(&runner).await.remove(0);
        for _ in 0..2 {
            assert_eq!(
                beat(&runner, &job.key, job.attempt).await,
                Err(NotAnswered::Unreadable)
            );
        }
        assert_eq!(
            beat(&runner, &job.key, job.attempt).await,
            Ok(BeatVerdict::GoOn)
        );
        job
    });
    let key = machine::attempt_key(&job.key, job.attempt);
    let hashed = (Sha256::digest(key.0.as_bytes()).iter()).fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    });
    let said: Vec<String> = (said_with(&hashed).into_iter())
        .filter(|(level, _)| *level == Level::Error)
        .map(|(_, line)| line)
        .collect();
    assert_eq!(said.len(), 2, "{said:?}");
    for line in &said {
        assert!(line.contains("of the space shop"), "{line}");
        let case = "the store cannot read back what it holds of the attempt";
        assert!(line.ends_with(case), "{line}");
    }
    assert_eq!(said_with(&key.0), Vec::new());
}

/// While the limits that came are not read, a `beat`, a `settle` and a `take` are answered unavailable, as the port's own answer would be `stop`; the task reads the limits again at most a minute later, and then the attempt has failed.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents, its refund taking 300 seconds, is started and its attempt handed out at once; the store does not serve the read of the limits 90 seconds on, as the attempt's 90 seconds with no beat come, and the worker beats it, settles it and takes; then the clock is moved a minute on and the worker beats it again.
///
/// Expected behavior:
/// - the beat, the settle and the take are each answered unavailable, and nothing is recorded of the attempt;
/// - a minute on, the beat is answered `stop`, and `attempt.lost` is recorded then.
#[test]
fn a_beat_while_the_limits_are_unread_is_unavailable() {
    let server = timed(300);
    let at = server.now();
    let unread = Plant::Unread(NotRead::Unavailable);
    server.store.plant(Method::Limits, 2, unread);
    on_one_thread(async {
        let (runner, _task) = server.going();
        let run = server.start(&runner, &case("thin_big")).await;
        let job = handed(&runner).await.remove(0);
        server.move_to(after(at, 90));
        assert_eq!(
            beat(&runner, &job.key, job.attempt).await,
            Err(NotAnswered::Unavailable)
        );
        let result = Settlement::Result(json!({"refund_id": "r-1"}));
        let answer = runner.settle(&shop(), &settle_of(&job, result)).await;
        assert_eq!(answer, Err(NotAnswered::Unavailable));
        let reply = runner.take(&shop(), &take(None)).await;
        assert_eq!(reply, Err(Unavailable));
        assert_eq!(made(&server, &run), Vec::new());
        server.move_to(after(at, 150));
        assert_eq!(
            beat(&runner, &job.key, job.attempt).await,
            Ok(BeatVerdict::Stop)
        );
        let lost = vec![("attempt.lost".to_owned(), after(at, 150))];
        assert_eq!(made(&server, &run), lost);
    });
}

/// A `beat` at an instant before one that was answered `stop` is answered `stop` too: the attempt has ended, and no instant undoes it.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents, its refund taking 300 seconds, is started and its attempt handed out at once; the worker beats it 90 seconds on, as its 90 seconds with no beat come; then the clock is moved back to 60 seconds on, and it beats again.
///
/// Expected behavior:
/// - both beats are answered `stop`.
#[test]
fn a_beat_with_an_earlier_instant_after_a_stop_is_still_stop() {
    let server = timed(300);
    let at = server.now();
    on_one_thread(async {
        let (runner, _task) = server.going();
        let _ = server.start(&runner, &case("thin_big")).await;
        let job = handed(&runner).await.remove(0);
        server.move_to(after(at, 90));
        assert_eq!(
            beat(&runner, &job.key, job.attempt).await,
            Ok(BeatVerdict::Stop)
        );
        server.move_to(after(at, 60));
        assert_eq!(
            beat(&runner, &job.key, job.attempt).await,
            Ok(BeatVerdict::Stop)
        );
    });
}

/// While the store cannot read back what it holds of the limits, a `take`, a `beat` and a `settle` are answered unavailable, in every space, since the read is of every space, however often the task reads the limits again; the server says so once, at `error`, with no value in the line, and not at `warn`; once a read of the limits answers, the calls are served, and the next such fault is said again.
///
/// Scenario: the store cannot read back what it holds of the limits at its first three reads; a run of the thin workflow with an order of more than 100 cents, its refund taking 300 seconds, is stepped to its open attempt; a worker takes, beats the attempt and settles it with the refund's result as the run starts, a minute on and two minutes on, and a worker of the space `depot` takes too; then, three minutes on, it does the same, at the fourth read, which answers; then the store cannot read back what it holds of the limits at its fifth read, and the worker takes at the instant at which the task next wakes.
///
/// Expected behavior:
/// - as the run starts, a minute on and two minutes on, the take, the beat and the settle are each answered unavailable, and so is the take in `depot`;
/// - three minutes on, the take is handed the attempt, the beat is answered `go_on` and the settle `accepted`;
/// - one line is said, at `error`, that the store cannot read back what it holds of the limits, until the fifth read; then the last take is answered unavailable, and a second such line is said;
/// - no line is said at `warn` that the limits are not read as unreadable.
#[test]
fn a_worker_s_calls_are_unavailable_while_the_limits_cannot_be_read_back() {
    listen();
    let depot: Space = "depot".parse().unwrap();
    let server = timed(300);
    let at = server.now();
    for number in 1..=3 {
        let unreadable = Plant::Unread(NotRead::Unreadable);
        server.store.plant(Method::Limits, number, unreadable);
    }
    on_one_thread(async {
        let (runner, _task) = server.going();
        let _ = server.start(&runner, &case("thin_big")).await;
        let _ = runner.idle().await.unwrap();
        let (job, attempt) = opened(&server);
        let body = Settle {
            key: job.clone(),
            attempt,
            settlement: Settlement::Result(json!({"refund_id": "r-1"})),
        };
        for minutes in 0..3 {
            server.move_to(after(at, 60 * minutes));
            let reply = runner.take(&shop(), &take(None)).await;
            assert_eq!(reply, Err(Unavailable), "{minutes}");
            let elsewhere = runner.take(&depot, &take(None)).await;
            assert_eq!(elsewhere, Err(Unavailable), "{minutes}");
            let beaten = beat(&runner, &job, attempt).await;
            assert_eq!(beaten, Err(NotAnswered::Unavailable), "{minutes}");
            let answer = runner.settle(&shop(), &body).await;
            assert_eq!(answer, Err(NotAnswered::Unavailable), "{minutes}");
        }
        server.move_to(after(at, 180));
        assert_eq!(handed(&runner).await.len(), 1);
        assert_eq!(beat(&runner, &job, attempt).await, Ok(BeatVerdict::GoOn));
        let answer = runner.settle(&shop(), &body).await;
        assert_eq!(answer, Ok(SettleReply::Accepted));
        assert_eq!(said_unreadable(), 1);
        assert_eq!(server.store.calls(Method::Limits), 4);
        let unreadable = Plant::Unread(NotRead::Unreadable);
        server.store.plant(Method::Limits, 5, unreadable);
        let wake = runner.idle().await.unwrap().unwrap();
        server.move_to(wake);
        let reply = runner.take(&shop(), &take(None)).await;
        assert_eq!(reply, Err(Unavailable));
    });
    assert_eq!(said_unreadable(), 2);
    let unread = "the limits of the attempts of the store are not read (Unreadable)";
    let warned = (said_with(unread).into_iter()).filter(|(level, _)| *level == Level::Warn);
    assert_eq!(warned.count(), 0);
}

/// Returns how many lines the server said at `error` that the store cannot read back what it holds of the limits.
fn said_unreadable() -> usize {
    (said_with("what it holds of the limits").into_iter())
        .filter(|(level, _)| *level == Level::Error)
        .count()
}
