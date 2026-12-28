// SPDX-License-Identifier: Apache-2.0
//! The workers' programs of `kinegraph dev`, as the built program starts, hears and ends them: what their two streams reach, a program that the system cannot start, and a hangup.
//!
//! A project here is [`project`]'s, and each test waits as [`Developing`] does.

use serde_json::json;

use crate::developing::{Developing, END, Workers, alive, project, runs};

/// What a program that `dev` started to work writes, on either of its streams, is in `said` events and nowhere else, and `dev` ends the program before it writes `end` (law W5). The program is started in the project's folder, told `dev`'s server and the space `dev`, and no credential.
///
/// Scenario: `dev` is run, with `KINEGRAPH_CREDENTIAL` and `KINEGRAPH_CREDENTIAL_FILE` set, over a project whose second worker's program writes `to out` with its variables and its folder on its standard output and `to err` on its standard error; once both are told, `dev` is sent `SIGTERM`.
///
/// Expected behavior:
/// - after `ready`, `said` of worker 2 holds `to out`, with `ready`'s `url`, `dev`, `none` twice and the project's folder, on `out`, and `to err` on `err`, each untrusted;
/// - `end`, well, is its last event, and it exits 0;
/// - its standard error is its log, each line of `at`, `level` and `text`, and no text holds either line; the shell script's wait has ended.
#[test]
fn dev_s_two_streams_hold_its_events_and_its_log_alone() {
    let refunds = project("developing-streams", Workers::Saying);

    let planted = [
        ("KINEGRAPH_CREDENTIAL", "planted"),
        ("KINEGRAPH_CREDENTIAL_FILE", "/planted"),
    ];
    let (mut developing, ready) = Developing::ready_with(&refunds, &planted);
    let mut said = Vec::new();
    while said.len() < 2 {
        said.push(developing.until("said").pop().unwrap());
    }
    developing.signal("TERM");
    let (rest, errors, exit) = developing.ended();

    said.sort_by_key(|event| event["stream"].to_string());
    assert_eq!(
        said,
        [
            json!({"event": "said", "untrusted": true, "worker": 2, "stream": "err", "text": "to err"}),
            json!({"event": "said", "untrusted": true, "worker": 2, "stream": "out", "text": format!("to out {} dev none none {}", ready["url"].as_str().unwrap(), refunds.display())}),
        ]
    );
    assert_eq!(
        (rest.last().map(String::as_str), exit),
        (Some(END), Some(0))
    );
    let the_worker_s = ["to out", "to err", "planted"];
    assert!(
        !(errors.iter()).any(|(_, text)| the_worker_s.iter().any(|said| text.contains(said))),
        "{errors:?}"
    );
    assert!(!runs(&refunds.parent().unwrap().join("saying.sh")));
}

/// Where its terminal hangs up, `dev` ends as it does when it is told to end: the hangup does not reach the workers' programs, which stand in groups of their own, and `dev` ends them.
///
/// Scenario: once `dev` is ready over a project whose second worker's program writes its process id to `.saying.id` and a line on each stream, and both lines are told, `dev` is sent `SIGHUP`.
///
/// Expected behavior:
/// - its last line is `end`, and it exits 0;
/// - the second worker's program, by its process id, no longer runs.
#[test]
fn a_hangup_ends_dev_and_its_workers_programs() {
    let refunds = project("developing-hangup", Workers::Saying);

    let (developing, _ready) = Developing::ready(&refunds);
    let _told = (developing.until("said"), developing.until("said"));
    let id = refunds.join(".saying.id");
    let ran = alive(&id);
    developing.signal("HUP");
    let mut developing = developing;
    let (rest, _errors, exit) = developing.ended();

    assert!(ran);
    assert_eq!(
        (rest.last().map(String::as_str), exit),
        (Some(END), Some(0))
    );
    assert!(!alive(&id));
}

/// A worker's program that the system cannot start is told as `worker` with no status, after `ready`, and said in `dev`'s log at `warn` by the kind of the system's error alone.
///
/// Scenario: a project's second worker's program is `gone`, a link beside the project's folder to `/bin/sh`, which no process opens to write, told a script that gives its manifests and then removes the link; once `dev` has told of it, `dev` is sent `SIGTERM`.
///
/// Expected behavior:
/// - after `ready`, a `worker` of 2, untrusted, with no `status`;
/// - `end` is its last event, and it exits 0;
/// - its log holds one line, at `warn`: the system did not start worker 2's program, `not_found`.
#[test]
fn a_program_that_the_system_cannot_start_is_told_and_logged_by_its_kind() {
    let refunds = project("developing-not-started", Workers::Refunds);
    let gone = refunds.parent().unwrap().join("gone");
    std::os::unix::fs::symlink("/bin/sh", &gone).unwrap();
    let script = format!(
        "printf '{{\"lock\":1,\"kinds\":[]}}\\n'; rm -- '{}'",
        gone.display()
    );
    let file = refunds.join("kinegraph.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    let command = json!([gone, "-c", script]);
    std::fs::write(&file, format!("{text}\n[[workers]]\ncommand = {command}\n")).unwrap();

    let (developing, _ready) = Developing::ready(&refunds);
    let told = developing.until("worker");
    developing.signal("TERM");
    let mut developing = developing;
    let (rest, logged, exit) = developing.ended();

    assert_eq!(
        told.last(),
        Some(&json!({"event": "worker", "untrusted": true, "worker": 2}))
    );
    assert_eq!(
        (rest.last().map(String::as_str), exit),
        (Some(END), Some(0))
    );
    assert_eq!(
        logged,
        [(
            "warn".to_owned(),
            "the system did not start worker 2's program: not_found".to_owned()
        )]
    );
}
