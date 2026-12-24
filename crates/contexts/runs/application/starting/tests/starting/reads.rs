// SPDX-License-Identifier: Apache-2.0
//! `read` answers a run's record whole, or what changed in it after a number, written from the texts that what keeps the runs keeps (API §7.1, record §7), and says why it answers none.

use access::Space;
use kinegraph_starting::NotReplied;
use serde_json::{Value, json};

use crate::keeping_runs::{Fault, Keeping};
use crate::planted::{Runs, RunsFault};
use crate::{Server, shop};

/// Returns the seven lists of a record, each empty.
fn no_lists() -> [(&'static str, Value); 7] {
    [
        "firings",
        "tokens",
        "messages",
        "receipts",
        "asked_jobs",
        "asked_approvals",
        "turn_summaries",
    ]
    .map(|list| (list, json!([])))
}

/// A run's record is read whole with no `after`, and as what changed after `after` where it is given: nothing that the record's number has not passed (record §7).
///
/// Scenario: in `shop`, `orders` is started, and its run is read with no `after`, after 1, and after 5, past the record's number.
///
/// Expected behavior:
/// - with no `after`, the reply holds the number 1, the run's own fields and the seven lists, each empty;
/// - after 1 and after 5, it holds the number 1 and the seven lists, each empty, and no `run`.
#[test]
fn a_run_s_record_is_read_whole_and_after_a_number() {
    let (server, _) = Server::shop();
    let run = server.started();
    let whole = server.read_now(&shop(), json!({"run": run})).unwrap();
    let after = [1, 5]
        .map(|after| (server.read_now(&shop(), json!({"run": run, "after": after}))).unwrap());

    let mut members: Vec<&str> = whole
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    members.sort_unstable();
    assert_eq!(
        members,
        [
            "asked_approvals",
            "asked_jobs",
            "firings",
            "messages",
            "number",
            "receipts",
            "run",
            "tokens",
            "turn_summaries"
        ]
    );
    assert_eq!(whole["run"]["run"], json!(run));
    let mut nothing_new =
        serde_json::Map::from_iter(no_lists().map(|(list, empty)| (list.to_owned(), empty)));
    nothing_new.insert("number".to_owned(), json!(1));
    for after in after {
        assert_eq!(after, Value::Object(nothing_new.clone()));
    }
}

/// A run that is not kept in the space is not found, whether or not the read asks to wait.
///
/// Scenario: in `shop`, `orders` is started; a run of an id that no start made is read in `shop`, and the run that was made is read in `depot`, each with no `after` and with a wait of 30 seconds after 1.
///
/// Expected behavior:
/// - each is `NotFound`, at once.
#[test]
fn a_run_not_kept_in_the_space_is_not_found() {
    let (server, _) = Server::shop();
    let run = server.started();
    let depot: Space = "depot".parse().unwrap();
    let unknown = "01a29d16-16ba-7dd3-bce3-196a4c5ea485";
    for (space, run) in [(shop(), json!(unknown)), (depot, json!(run))] {
        for body in [
            json!({"run": run}),
            json!({"run": run, "after": 1, "wait_seconds": 30}),
        ] {
            assert_eq!(
                server.read_now(&space, body.clone()),
                Err(NotReplied::NotFound),
                "{body}"
            );
        }
    }
}

/// What keeps the runs answers a read as its fault says, whether or not the read asks to wait: one that did not serve the call is `Unavailable`, and one whose holding cannot be read back, or that gives a part's text from which no reply is written, is `Unreadable`.
///
/// Scenario: a run is read with no `after` and with a wait of 30 seconds after 1, over the adapter in memory unavailable, and unreadable, at every call; and in `shop`, `orders` is started and its run read with no `after`, over what keeps the runs planted to give each part's text back as a JSON array.
///
/// Expected behavior:
/// - each is answered at once, as the list in the test says.
#[test]
fn a_fault_of_what_keeps_the_runs_answers_the_read_as_unavailable_or_unreadable() {
    let run = "01a29d16-16ba-7dd3-bce3-196a4c5ea485";
    for (fault, answered) in [
        (Fault::Unavailable, NotReplied::Unavailable),
        (Fault::Unreadable, NotReplied::Unreadable),
    ] {
        let server = Server {
            runs: Runs::over(Keeping::with(fault)),
            ..Server::default()
        };
        for body in [
            json!({"run": run}),
            json!({"run": run, "after": 1, "wait_seconds": 30}),
        ] {
            assert_eq!(
                server.read_now(&shop(), body.clone()),
                Err(answered),
                "{fault:?} {body}"
            );
        }
    }
    let (server, _) = Server::shop();
    let run = server.started();
    server.runs.plant(RunsFault::NoObjects);
    assert_eq!(
        server.read_now(&shop(), json!({"run": run})),
        Err(NotReplied::Unreadable)
    );
}
