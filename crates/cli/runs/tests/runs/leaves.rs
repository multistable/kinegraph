// SPDX-License-Identifier: Apache-2.0
//! The leaves of runs, run as the program runs them: given the client that it makes, against a server that answers one call, or one that never answers.

use std::net::TcpListener;
use std::num::NonZeroU32;
use std::time::Duration;

use cli_client::{Files, Leaf as _, Met};
use cli_runtime::Expected;
use kinegraph_cli_runs::{Forms, Leaf};
use output::{
    Lasting, Leaf as Fields, LeafDescription, ProgramRefusal, ServerUnreachable, UnreachableWhy,
};
use serde_json::json;

use crate::aids::{Answering, client, line_of, members};

/// Returns `leaf`'s description, with its time `seconds` in place of the time that it states.
fn timed(leaf: Leaf, seconds: NonZeroU32) -> LeafDescription {
    let mut fields: Fields = leaf.description().unwrap().leaf().clone();
    if let Lasting::Finishes {
        result: _,
        timeout_seconds,
    } = &mut fields.lasting
    {
        *timeout_seconds = seconds;
    }
    LeafDescription::new(fields).unwrap()
}

/// `--wait-seconds` is judged by its form as its word is read: a whole number of seconds within the 60 of a held read.
///
/// Scenario: `runs read`'s `--wait-seconds` is read as `60`, then as `61`.
///
/// Expected behavior:
/// - `60` is the number 60;
/// - `61` is refused, saying a whole number of seconds from 0 to 60.
#[test]
fn wait_seconds_is_judged_within_the_bound_of_a_held_read() {
    let mut forms = Forms::default();

    let judged = ["60", "61"].map(|seconds| forms.judged(Leaf::Read, "wait_seconds", seconds));

    assert_eq!(
        judged,
        [
            Ok(json!(60)),
            Err(Expected(
                "a whole number of seconds, from 0 to 60".to_owned()
            ))
        ]
    );
}

/// A reply of 200 that holds no run, to a start, or no record's number, to a read, is `reply_unread` with the status 200.
///
/// Scenario: a server answers `runs start wf` with a verdict and no `run`; another `runs read r1` with a record that holds no `number`.
///
/// Expected behavior:
/// - each line is `reply_unread`, its details the status 200, and names its server.
#[test]
fn a_reply_with_no_run_or_no_number_is_unread() {
    let asked = |leaf: Leaf, reply: serde_json::Value, args: serde_json::Value| {
        let answering = Answering::with(&reply);
        let mut args = members(&args);
        args.insert("server".to_owned(), json!(answering.address));
        args.insert("space".to_owned(), json!("shop"));
        let line = line_of(leaf, &leaf.description().unwrap(), &args.into());
        (line, answering.address.clone(), answering.asked())
    };

    let lines = [
        asked(
            Leaf::Start,
            json!({"verdict": "started"}),
            json!({"workflow": "wf"}),
        ),
        asked(
            Leaf::Read,
            json!({"run": {"run": "r1"}}),
            json!({"run": "r1"}),
        ),
    ];

    for (line, server, _) in lines {
        assert_eq!(
            (&line["error"]["reason"], &line["error"]["details"]),
            (&json!("reply_unread"), &json!({"status": 200})),
            "{line}"
        );
        assert_eq!(line["server"]["value"], json!(server));
    }
}

/// A leaf whose time is up before its reply comes is `leaf_timed_out`, by the time that its description states.
///
/// Scenario: `runs read r1` is described with a time of 1 second, and asks a server that takes its connection and never answers.
///
/// Expected behavior:
/// - the line is `leaf_timed_out`, its details the 1 second.
#[test]
fn a_leaf_whose_time_is_up_is_timed_out() {
    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    let server = format!("http://{}", silent.local_addr().unwrap());

    let line = line_of(
        Leaf::Read,
        &timed(Leaf::Read, NonZeroU32::MIN),
        &json!({"run": "r1", "server": server, "space": "shop"}),
    );

    assert_eq!(
        (&line["error"]["reason"], &line["error"]["details"]),
        (&json!("leaf_timed_out"), &json!({"timeout_seconds": 1}))
    );
}

/// A held read asks the server to hold it for `--wait-seconds`, and waits for its reply that time and 60 seconds more.
///
/// Scenario: `runs read r1 --after 1 --wait-seconds 1` is asked of a server that answers; then, with the clock stopped so that time passes only while the leaf waits, of a server that takes its connection and never answers.
///
/// Expected behavior:
/// - the first is asked with `wait_seconds` 1 in the body, beside `run` and `after`;
/// - the silent server's read is `server_unreachable`, `no_reply`, after 61 seconds of the stopped clock.
#[test]
fn a_held_read_waits_its_hold_and_60_seconds_more() {
    let answering = Answering::with(&json!({"number": 2}));
    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    let words = members(&json!({"run": "r1", "after": 1, "wait_seconds": 1}));
    let ran = |server: &str, paused: bool| {
        let client = client(server);
        let mut files = Files {
            folder: &|| None,
            input: None,
        };
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .start_paused(paused)
            .build()
            .unwrap();
        runtime.block_on(async {
            let started = tokio::time::Instant::now();
            let ran = Leaf::Read.ran(&words, &client, &mut files).await;
            (started.elapsed(), ran.map(|passed| passed.result))
        })
    };

    let (_, answered) = ran(&answering.address, false);
    let (waited, unanswered) = ran(&format!("http://{}", silent.local_addr().unwrap()), true);

    assert_eq!(answered, Ok(json!({"number": 2})));
    assert_eq!(
        answering.asked(),
        json!({"run": "r1", "after": 1, "wait_seconds": 1})
    );
    assert_eq!(waited, Duration::from_secs(61));
    assert_eq!(
        unanswered.map_err(|met| *met),
        Err(Met::Program(ProgramRefusal::ServerUnreachable(
            ServerUnreachable {
                server: format!("http://{}", silent.local_addr().unwrap()),
                why: UnreachableWhy::NoReply,
            }
        )))
    );
}
