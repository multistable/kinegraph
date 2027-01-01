// SPDX-License-Identifier: Apache-2.0
//! Each message that a run took, as its record writes it (record §2.5), and the work of a firing under each message's tag (record §2.2, §2.3).

use check::Graph;
use kinegraph_machine::root_tag;
use runs::record::{Phase, Record};
use serde_json::{Value, json};

use super::{Definitions, attempt, hour, records, seen};
use crate::messages::{asking, message, paying, tag};
use crate::{graph, started, wait_timer};

/// Returns the graph of a start, a wait of a minute after it, a receive `asked`, named `nudge`, which takes one message, an object, and `told`, a transform of its payload; and a receive `other`, named `twice`, which takes two messages, and which no edge leaves.
fn nudged() -> Graph {
    graph(&json!({
        "kinegraph": 1,
        "name": "nudged",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "hold", "kind": "wait@1", "with": {"duration_seconds": 60}},
            {"id": "asked", "kind": "receive@1", "with": {"name": "nudge", "cap": 1, "data_schema": {"type": "object"}}},
            {"id": "other", "kind": "receive@1", "with": {"name": "twice", "cap": 2}},
            {"id": "told", "kind": "transform@1", "with": {"value": {"$expr": "steps.asked.output"}}}
        ],
        "edges": [{"from": "start", "to": "hold"}, {"from": "asked", "to": "told"}]
    }))
}

/// Returns the messages of `record`, written as JSON.
fn written(record: &Record) -> Vec<Value> {
    (record.messages.iter())
        .map(|message| serde_json::to_value(message).unwrap())
        .collect()
}

/// A run's record holds each message that arrived while the run was live, with its verdict, as a part of its own, in the order in which they were taken; one that a receive admitted has no payload, since the token that the receive emitted holds it; and one that arrives after the run's end is not in the record (record §2.5).
///
/// Scenario: eight messages arrive for a run, an hour apart, from 10:30: `m1` for `nudge` with a text, then with an object; `m1` again; `m2` for `nudge`; `m3` for `nowhere`; and `n1`, `n2` and `n3` for `twice`, whose cap is 2. Then the wait's timer fires, which ends the run, and `m4` arrives for `twice`.
///
/// Expected behavior:
/// - the record holds eight messages: `violated` with its text, `admitted` with no payload, `duplicate`, `taken` and `no_receive` each with its payload, `admitted` twice, and `full` with its payload, which is null; each with what it is for, its sender, the instant of its step, and the number of the write that added it, one after another from 3;
/// - each passes its definition in the published schema;
/// - the token of `m1` holds its object, and `told`, under its tag, succeeded at the instant of its step;
/// - the message after the run's end leaves the record as it was.
#[test]
fn a_record_holds_a_part_for_each_message_of_a_live_run() {
    let occurrences = [
        started("start", json!({})),
        message("m1", "nudge", json!("now")),
        message("m1", "nudge", json!({"by": "Ann"})),
        message("m1", "nudge", json!({"by": "Bo"})),
        message("m2", "nudge", json!({"by": "Cy"})),
        message("m3", "nowhere", json!(1)),
        message("n1", "twice", json!(1)),
        message("n2", "twice", json!(2)),
        message("n3", "twice", Value::Null),
        runs::Occurrence::TimerFired {
            key: wait_timer("hold"),
        },
        message("m4", "twice", json!(3)),
    ];
    let records = records(&nudged(), &occurrences, &seen());
    let expected = [
        ("m1", "nudge", "violated", Some(json!("now"))),
        ("m1", "nudge", "admitted", None),
        ("m1", "nudge", "duplicate", Some(json!({"by": "Bo"}))),
        ("m2", "nudge", "taken", Some(json!({"by": "Cy"}))),
        ("m3", "nowhere", "no_receive", Some(json!(1))),
        ("n1", "twice", "admitted", None),
        ("n2", "twice", "admitted", None),
        ("n3", "twice", "full", Some(Value::Null)),
    ];
    let expected: Vec<Value> = (1_u64..)
        .zip(expected)
        .map(|(place, (id, receive, verdict, payload))| {
            let mut message = json!({
                "id": id,
                "for": {"receive": receive},
                "sender": {"principal": "ana"},
                "verdict": verdict,
                "at": hour(place),
                "changed": place + 2,
            });
            if let Some(payload) = payload {
                message["payload"] = payload;
            }
            message
        })
        .collect();
    assert_eq!(written(&records[8]), expected);
    assert_eq!(Definitions::published().unmet(&records[8]), []);

    let token = &records[2].tokens[1];
    let under = tag("asked", "m1");
    assert_eq!(
        (&token.node.0, &token.tag, &token.payload, token.at),
        (&"asked".to_owned(), &under, &json!({"by": "Ann"}), hour(2))
    );
    let told = records[2].firing(&graphs::Name("told".to_owned()), &under);
    assert_eq!(
        told.map(|firing| &firing.phase),
        Some(&Phase::Succeeded {
            ports: super::ports(&["main"]),
            started_at: hour(2),
            ended_at: hour(2),
        })
    );
    assert!(
        !(records[2].firings.iter())
            .any(|firing| firing.node.0 == "told" && firing.tag == root_tag())
    );
    assert_eq!(records[10], records[9]);
    assert_eq!(written(&records[9]), expected);
}

/// A firing of a node under each message's tag holds its own work in the record: the configuration that it was given, and the attempts at it, and nothing of the node's firing under another tag (record §2.2, §2.3).
///
/// Scenario: in a run of [`paying`], an hour apart, a message `m1` of the order `o1` and 5 cents arrives, and then `m2` of `o2` and 7, while no worker has taken the work of `paid` for the first.
///
/// Expected behavior:
/// - under `m1`'s tag, `paid` holds the configuration of `o1` and 5 cents and one attempt, ready at the instant of `m1`'s step;
/// - under `m2`'s, that of `o2` and 7 and one attempt, ready at the instant of `m2`'s.
#[test]
fn a_record_holds_each_tag_s_own_work_of_a_node() {
    let occurrences = [
        started("start", json!({})),
        asking("m1", "o1", 5),
        asking("m2", "o2", 7),
    ];
    let records = records(&paying(&[], &[]), &occurrences, &seen());
    let work = |id: &str| {
        let firing = records[2].firing(&graphs::Name("paid".to_owned()), &tag("asked", id));
        let work = firing.unwrap().work.clone().unwrap();
        (Value::Object(work.config), work.attempts)
    };
    let given = |order: &str, cents: u32| json!({"order_id": order, "cents": cents});
    let ready = |hours| vec![attempt(1, hour(hours), None, None)];

    assert_eq!(work("m1"), (given("o1", 5), ready(1)));
    assert_eq!(work("m2"), (given("o2", 7), ready(2)));
}
