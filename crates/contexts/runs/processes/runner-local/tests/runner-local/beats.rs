// SPDX-License-Identifier: Apache-2.0
//! What a worker's `beat` is answered (local §4; worker §3, §4): `go_on` while the attempt is the worker's, its instant written; `unknown` where the store holds no such attempt of the space, or the attempt was never handed out; `stop` once the attempt has ended, at any instant after; unavailable where the store did not serve the call, and where the limits that came are not read at the call, whatever the cause; and unreadable where the store cannot read back what it holds of the attempt.

use std::thread;

use access::Space;
use kept_live_runs::NotBeaten;
use kept_runs::NotRead;
use kinegraph_runner::Unavailable;
use kinegraph_runner_local::NotAnswered;
use log::Level;
use runs::{BeatVerdict, JobKey, SettleReply, Settlement};
use serde_json::json;

use crate::driver::{asked, handed, said_unreadable_attempt, settle_of, take};
use crate::limits::{after, beat, made, refused_for_the_limits, timed};
use crate::plants::{Method, Plant};
use crate::said::{listen, said_by, said_with};
use crate::{Server, case, on_one_thread, shop};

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
        let run = server.start(&runner, &case("thin_big")).await;
        let _ = runner.idle().await.unwrap();
        let opened = asked(&server, &run).remove(0);
        let (job, attempt) = (opened.job, opened.attempt);
        let unknown = Ok(BeatVerdict::Unknown);
        assert_eq!(beat(&runner, &job, attempt).await, unknown);
        let other = JobKey("[\"elsewhere\"]".to_owned());
        assert_eq!(beat(&runner, &other, attempt).await, unknown);
        assert_eq!(handed(&runner).await.len(), 1);
        assert_eq!(beat(&runner, &job, attempt).await, Ok(BeatVerdict::GoOn));
        let result = Settlement::Result(json!({"refund_id": "r-1"}));
        let body = settle_of(&job, attempt, result);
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
/// - the first is answered unavailable, and the second `go_on`;
/// - the server says at `warn`, naming the space `shop`, that it is not known whether the beat is written.
#[test]
fn a_beat_that_the_store_does_not_serve_is_unavailable() {
    listen();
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
    let line = "did not serve a beat of an attempt of the space shop: it is not known whether the beat is written";
    let warned = said_with(line);
    assert!(warned.iter().any(|(level, _)| *level == Level::Warn));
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
    said_unreadable_attempt(&job.key, job.attempt);
}

/// While the store does not serve the read of the limits that came, a `beat`, a `settle` and a `take` each read them again first, and are answered unavailable where they are not read that time too, as the port's own answer would be `stop`; once they are read, the next call is served, and the attempt has failed; and where no worker calls, the task reads them a minute after they were last not read.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents, its refund taking 300 seconds, is started and its attempt handed out at once; 90 seconds on, as the attempt's 90 seconds with no beat come, the worker beats it, settles it and takes, while the store does not serve the read of the limits, as the limit comes and at each of the three calls; then the store serves, and the worker beats again, once at that instant and, apart, only a minute on, after the task has woken of itself.
///
/// Expected behavior:
/// - the beat, the settle and the take are each answered unavailable, each after one read of the limits, and nothing is recorded of the attempt;
/// - one line is said at `warn` that the limits are not read, as the limit comes, and none at the three calls;
/// - the task next wakes a minute on;
/// - the beat that follows is answered `stop`, and `attempt.lost` is recorded, with the instant of that beat 90 seconds on, and with the task's own a minute on, before the worker beats.
#[test]
fn a_beat_while_the_limits_are_unread_is_unavailable() {
    listen();
    for seconds in [90, 150] {
        let server = timed(300);
        let at = server.now();
        for number in 2..=5 {
            let unread = Plant::Unread(NotRead::Unavailable);
            server.store.plant(Method::Limits, number, unread);
        }
        on_one_thread(async {
            let (runner, _task) = server.going();
            let run = server.start(&runner, &case("thin_big")).await;
            let job = handed(&runner).await.remove(0);
            let said = said_unread_limits();
            server.move_to(after(at, 90));
            refused_for_the_limits(&runner, &job).await;
            assert_eq!(server.store.calls(Method::Limits), 5);
            assert_eq!(said_unread_limits(), said + 1);
            assert_eq!(made(&server, &run), Vec::new());
            assert_eq!(runner.idle().await.unwrap(), Some(after(at, 150)));
            let lost = vec![("attempt.lost".to_owned(), after(at, seconds))];
            if seconds == 150 {
                server.move_to(after(at, seconds));
                let _ = runner.idle().await.unwrap();
                assert_eq!(made(&server, &run), lost, "before a call");
            }
            let answer = beat(&runner, &job.key, job.attempt).await;
            assert_eq!(answer, Ok(BeatVerdict::Stop), "{seconds}");
            assert_eq!(made(&server, &run), lost);
        });
    }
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

/// While the store cannot read back what it holds of the limits, a `take`, a `beat` and a `settle` are answered unavailable, in every space, since the read is of every space, however often the limits are read again, by the task and at each such call; the server says so once, at `error`, with no value in the line, and not at `warn`; once a read of the limits answers, the calls are served, and the next such fault is said again.
///
/// Scenario: the store cannot read back what it holds of the limits until three minutes on, at each read of them: as the task starts and as it wakes a minute on and two minutes on, and at each worker's call; a run of the thin workflow with an order of more than 100 cents, its refund taking 300 seconds, is stepped to its open attempt; a worker takes, beats the attempt and settles it with the refund's result as the run starts, a minute on and two minutes on, and a worker of the space `depot` takes too; then, three minutes on, it does the same, and the read answers; then the store cannot read back what it holds of the limits, and the worker takes at the instant at which the task next wakes.
///
/// Expected behavior:
/// - as the run starts, a minute on and two minutes on, the take, the beat and the settle are each answered unavailable, and so is the take in `depot`;
/// - three minutes on, the take is handed the attempt, the beat is answered `go_on` and the settle `accepted`, with one read of the limits for the three;
/// - one line is said, at `error`, that the store cannot read back what it holds of the limits, until a read has answered; then the last take is answered unavailable, and a second such line is said;
/// - no line is said at `warn` that the limits are not read as unreadable.
#[test]
fn a_worker_s_calls_are_unavailable_while_the_limits_cannot_be_read_back() {
    listen();
    let depot: Space = "depot".parse().unwrap();
    let server = timed(300);
    let at = server.now();
    // At each of the three minutes the task reads the limits once of itself, and each of the four calls once.
    let unread = 3 * (1 + 4);
    for number in 1..=unread {
        let unreadable = Plant::Unread(NotRead::Unreadable);
        server.store.plant(Method::Limits, number, unreadable);
    }
    on_one_thread(async {
        let (runner, _task) = server.going();
        let run = server.start(&runner, &case("thin_big")).await;
        let _ = runner.idle().await.unwrap();
        let opened = asked(&server, &run).remove(0);
        let (job, attempt) = (opened.job, opened.attempt);
        let body = settle_of(
            &job,
            attempt,
            Settlement::Result(json!({"refund_id": "r-1"})),
        );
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
        assert_eq!(said_unreadable_limits(), 1);
        assert_eq!(server.store.calls(Method::Limits), unread + 1);
        for number in [unread + 2, unread + 3] {
            let unreadable = Plant::Unread(NotRead::Unreadable);
            server.store.plant(Method::Limits, number, unreadable);
        }
        let wake = runner.idle().await.unwrap().unwrap();
        server.move_to(wake);
        let reply = runner.take(&shop(), &take(None)).await;
        assert_eq!(reply, Err(Unavailable));
    });
    assert_eq!(said_unreadable_limits(), 2);
    let unread = "the limits of the attempts of the store are not read (Unreadable)";
    let warned = (said_with(unread).into_iter()).filter(|(level, _)| *level == Level::Warn);
    assert_eq!(warned.count(), 0);
}

/// Returns how many lines were said at `warn`, by the thread that asks, on which its server's task runs, that the store did not serve a read of the limits.
fn said_unread_limits() -> usize {
    let unread = "the limits of the attempts of the store are not read (Unavailable)";
    (said_by(Some(thread::current().id()), unread).into_iter())
        .filter(|(level, _)| *level == Level::Warn)
        .count()
}

/// Returns how many lines the server said at `error` that the store cannot read back what it holds of the limits.
fn said_unreadable_limits() -> usize {
    (said_with("what it holds of the limits").into_iter())
        .filter(|(level, _)| *level == Level::Error)
        .count()
}
