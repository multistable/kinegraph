// SPDX-License-Identifier: Apache-2.0
//! The messages that the Temporal runner does not serve (Temporal runner §3), each said at `warn` with nothing of what the message holds: one of a run that has no program, one of a program that has as many updates open as Temporal takes, and one that no worker of Temporal's answers.

use std::time::Duration;

use kinegraph_runner::{NotAnswered, Runner};
use kinegraph_runner_temporal::TemporalRunner;
use kinegraph_runs::RunId;
use log::Level;
use serde_json::json;
use tokio::time::Instant;

use super::{AN_HOUR, LIMIT, given, message, nudged, said_of_messages, sent};
use crate::dev_server::DevServer;
use crate::limits::within;
use crate::said::listen;
use crate::temporal::{carried, graphs};
use crate::{run, shop};

/// How many updates of a program Temporal lets be open at once, as its development server is set.
const MOST_OPEN: usize = 10;

/// Returns the line that says that a message for `run` of `shop` is not served, for `why`, at its level.
fn unserved(run: &RunId, why: &str) -> (Level, String) {
    let line = format!(
        "a message for the run {} of the space shop is not served: {why}",
        run.0
    );
    (Level::Warn, line)
}

/// A message for a run of which Temporal has no program is not served.
///
/// Scenario: the runner hands the message `m-secret`, whose order is `unspoken`, to a run whose program was never started.
///
/// Expected behavior:
/// - it is answered as not served, and not as one of a run that has ended;
/// - one line says so at `warn`, with the run, its space and that Temporal has no program of the run's, and holds neither the message's id nor its order.
///
/// It breaks where what Temporal says of a program that it has not is taken as what it says of one that has ended.
#[test]
fn a_message_for_a_run_with_no_program_is_not_served() {
    listen();
    carried(LIMIT, |rig| async move {
        let of = RunId("0193f0a1-7c2e-7d4a-9b1e-2f6c8d0e4a52".to_owned());
        let secret = message("m-secret", &json!("unspoken"));
        let reply = rig.runner().message(&shop(), &of, secret).await;
        assert_eq!(reply, Err(NotAnswered::Unavailable));
        let why = "Temporal has no program of the run's";
        assert_eq!(said_of_messages(&of), [unserved(&of, why)]);
    });
}

/// A message for a run whose program has as many updates open as Temporal takes is not served, and those that are open are answered once a worker serves.
///
/// Scenario: a run that waits an hour is started, with no worker of Temporal's; its program is sent ten messages, each once Temporal holds the one before, and the runner then hands it `m-secret`, whose order is `unspoken`; the server's worker then serves until the ten are answered.
///
/// Expected behavior:
/// - `m-secret` is answered as not served;
/// - one line says so at `warn`, with the run, its space and the name of the code with which Temporal answers, and holds neither the message's id nor its order;
/// - each of the ten is answered `admitted`.
///
/// It breaks where Temporal's refusal is taken as the end of the run's program.
#[test]
fn a_message_past_the_most_that_are_open_is_not_served() {
    listen();
    carried(LIMIT, |rig| async move {
        let document = nudged(&rig, AN_HOUR);
        let graphs = graphs();
        let run = rig.start_of(&document, &json!({}), &graphs).await;
        let mut open = Vec::new();
        for number in 0..MOST_OPEN {
            let message = message(&format!("m{number}"), &json!("o1"));
            open.push(sent(&rig, &run, &format!("u{number}"), given(&message)).await);
        }
        let secret = message("m-secret", &json!("unspoken"));
        let reply = rig.runner().message(&shop(), &run, secret).await;
        assert_eq!(reply, Err(NotAnswered::Unavailable));
        let why = "Temporal answers ResourceExhausted";
        assert_eq!(said_of_messages(&run), [unserved(&run, why)]);
        let answered = async {
            for caller in open {
                let answer = caller.await.unwrap();
                assert_eq!(answer, Ok(json!({"verdict": "admitted"})));
            }
        };
        rig.serving(&graphs, Box::pin(answered)).await;
    });
}

/// A message that no worker answers is not served once a minute has passed, the longest for which a server holds a request (API §6), whatever Temporal's library waits for.
///
/// Scenario: on one thread, a run's program is started on a development server, with no worker of Temporal's; the runner hands the run the message `m-secret`, whose order is `unspoken`, while tokio's clock moves to the next wait's end wherever nothing else is to be done.
///
/// Expected behavior:
/// - it is answered as not served, 60 seconds after it was handed over, and not sooner or later;
/// - one line says so at `warn`, with the run, its space and the 60 seconds, and holds neither the message's id nor its order.
///
/// It breaks where the wait has no limit of its own: the runner then waits for as long as Temporal's library does.
#[test]
fn a_message_that_no_worker_answers_is_not_served_after_a_minute() {
    listen();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let (of, reply, took) = runtime.block_on(async {
        let (_server, client) = DevServer::answering().await;
        let runner = TemporalRunner::over(client, "kinegraph".to_owned());
        runner.carry_out(&shop(), &run()).await.unwrap();
        let secret = message("m-secret", &json!("unspoken"));
        tokio::time::pause();
        let from = Instant::now();
        let handed = async { runner.message(&shop(), &run(), secret).await };
        let reply = within(LIMIT * 2, "the test", handed).await;
        (run(), reply, from.elapsed())
    });
    assert_eq!(reply, Err(NotAnswered::Unavailable));
    assert_eq!(took.as_secs(), Duration::from_mins(1).as_secs());
    let why = "the run's program did not answer within 60 s";
    assert_eq!(said_of_messages(&of), [unserved(&of, why)]);
}
