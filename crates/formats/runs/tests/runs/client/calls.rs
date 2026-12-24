// SPDX-License-Identifier: Apache-2.0
//! The two calls that a client makes of runs, `start` and `read`, against API §1 and §7.1 and starts §1 to §3: what each body and each reply writes, and each body read as a server reads it.

use kinegraph_runs::{Read, ReadReply, Start, StartReply};
use serde_json::{Value, json};

use crate::worker::values::written;
use crate::client::values::{self, RUN};
use crate::literals::read;

/// A `start` writes what its caller gives and leaves out what it does not, and is read back as it was written.
///
/// Scenario: a `start` that names its workflow alone, and one with an event, a key, two labels and a trigger, are written as JSON and read back.
///
/// Expected behavior:
/// - the first is exactly `{"workflow": "refunds"}`;
/// - the second writes each member, the labels in the order of their names;
/// - each is read back as itself.
#[test]
fn a_start_writes_what_its_caller_gives_and_is_read_back() {
    let bare = written(&values::bare_start());
    let whole = written(&values::start());

    assert_eq!(bare, json!({"workflow": "refunds"}));
    assert_eq!(
        whole,
        json!({
            "workflow": "refunds",
            "event": {"order": "A-1", "cents": 150},
            "key": "order-42",
            "labels": {"region": "eu-1", "team": "billing"},
            "trigger": "by_hand",
        })
    );
    assert_eq!(read::<Start>(&bare), Some(values::bare_start()));
    assert_eq!(read::<Start>(&whole), Some(values::start()));
}

/// A `start` is refused where it holds a member that the call does not take, lacks its workflow, or holds a member in another form than its page gives, null among them.
///
/// Scenario: the whole `start` is planted with one fault at a time and read: a member `labels2`; no `workflow`; a workflow `Refunds`; an event that is a list; an event, a key, labels and a trigger each null; an empty key; a label named `Team`; a label whose text is a number; and a trigger `by hand`.
///
/// Expected behavior:
/// - each is refused.
#[test]
fn a_start_is_refused_where_a_member_is_not_as_its_page_gives_it() {
    let whole = written(&values::start());
    let planted = [
        ("labels2", Some(json!({}))),
        ("workflow", None),
        ("workflow", Some(json!("Refunds"))),
        ("event", Some(json!([]))),
        ("event", Some(Value::Null)),
        ("key", Some(Value::Null)),
        ("labels", Some(Value::Null)),
        ("trigger", Some(Value::Null)),
        ("key", Some(json!(""))),
        ("labels", Some(json!({"Team": "billing"}))),
        ("labels", Some(json!({"team": 1}))),
        ("trigger", Some(json!("by hand"))),
    ];

    for (member, to) in planted {
        let mut body = whole.clone();
        match to {
            Some(to) => body[member] = to,
            None => {
                body.as_object_mut().unwrap().remove(member);
            }
        }
        assert_eq!(read::<Start>(&body), None, "{body}");
    }
}

/// What `start` answers writes its verdict and the run's id, and is read as a client reads it: past a member that it does not know, and not past a verdict that it does not know.
///
/// Scenario: the reply of each verdict is written and read back; then a reply with a member more, and one whose verdict is `refused`, are read.
///
/// Expected behavior:
/// - the replies write `{"verdict": "started", "run": …}` and `{"verdict": "duplicate", "run": …}`, and each is read back as itself;
/// - the reply with a member more is read as the reply without it;
/// - the verdict `refused` is refused.
#[test]
fn a_start_s_reply_writes_its_verdict_and_its_run() {
    let [started, duplicate] = values::start_replies();

    assert_eq!(
        (written(&started), written(&duplicate)),
        (
            json!({"verdict": "started", "run": RUN}),
            json!({"verdict": "duplicate", "run": RUN})
        )
    );
    assert_eq!(
        read::<StartReply>(&written(&started)),
        Some(started.clone())
    );
    assert_eq!(read::<StartReply>(&written(&duplicate)), Some(duplicate));
    assert_eq!(
        read::<StartReply>(&json!({"verdict": "started", "run": RUN, "later": 1})),
        Some(started)
    );
    assert_eq!(
        read::<StartReply>(&json!({"verdict": "refused", "run": RUN})),
        None
    );
}

/// A `read` writes its run, and `after` and `wait_seconds` where it gives them, and is read back as it was written.
///
/// Scenario: a `read` of the whole record, of the update after 3, and of that update held for 60 seconds, are written as JSON and read back.
///
/// Expected behavior:
/// - they write `{"run": …}`, `{"run": …, "after": 3}` and `{"run": …, "after": 3, "wait_seconds": 60}`;
/// - each is read back as itself.
#[test]
fn a_read_writes_its_run_and_what_it_waits_for() {
    let reads = values::reads();
    let written_reads = reads.clone().map(|asked| written(&asked));

    assert_eq!(
        written_reads,
        [
            json!({"run": RUN}),
            json!({"run": RUN, "after": 3}),
            json!({"run": RUN, "after": 3, "wait_seconds": 60}),
        ]
    );
    for (text, asked) in written_reads.iter().zip(reads) {
        assert_eq!(read::<Read>(text), Some(asked));
    }
}

/// A `read` is refused where it asks to be held with no `after`, past 60 seconds, after the number 0, with a member in another form, null among them, or with a member that the call does not take (API §6, §7.1).
///
/// Scenario: bodies of `read` are read: a wait of 60 with no `after`; a wait of 61 after 3; `after` 0; `after` null; a wait null after 3; a run that is a number; a member `follow`; and no `run`.
///
/// Expected behavior:
/// - each is refused.
#[test]
fn a_read_that_the_server_finds_malformed_is_refused() {
    for refused in [
        json!({"run": RUN, "wait_seconds": 60}),
        json!({"run": RUN, "after": 3, "wait_seconds": 61}),
        json!({"run": RUN, "after": 0}),
        json!({"run": RUN, "after": null}),
        json!({"run": RUN, "after": 3, "wait_seconds": null}),
        json!({"run": 7}),
        json!({"run": RUN, "follow": true}),
        json!({"after": 3}),
    ] {
        assert_eq!(read::<Read>(&refused), None, "{refused}");
    }
}

/// What `read` answers writes the record's number, the run's own fields where it holds them, and each of the seven lists of API §7.1, an empty one as `[]`.
///
/// Scenario: what `read` answers with a whole record, and with an update in which nothing changed, is written as JSON.
///
/// Expected behavior:
/// - the whole record writes `number`, `run`, `firings` and `tokens` with their parts, and `messages`, `receipts`, `asked_jobs`, `asked_approvals` and `turn_summaries` as `[]`;
/// - the update writes `number` and the seven lists, each `[]`, and no member `run`.
#[test]
fn a_read_s_reply_writes_the_seven_lists_each_where_it_is_empty() {
    let [whole, nothing] = values::read_replies();
    let whole = written::<ReadReply>(&whole);
    let nothing = written::<ReadReply>(&nothing);
    let lists = [
        "firings",
        "tokens",
        "messages",
        "receipts",
        "asked_jobs",
        "asked_approvals",
        "turn_summaries",
    ];

    assert_eq!(
        (
            &whole["number"],
            whole["run"]["status"].as_str(),
            whole["firings"].as_array().map(Vec::len),
            whole["tokens"].as_array().map(Vec::len)
        ),
        (&json!(3), Some("running"), Some(1), Some(1))
    );
    for list in &lists[2..] {
        assert_eq!(whole[list], json!([]), "{list}");
    }
    let mut members: Vec<&str> = (nothing.as_object().unwrap().keys())
        .map(String::as_str)
        .collect();
    members.sort_unstable();
    let mut expected = lists.to_vec();
    expected.push("number");
    expected.sort_unstable();
    assert_eq!(members, expected);
    for list in lists {
        assert_eq!(nothing[list], json!([]), "{list}");
    }
}
