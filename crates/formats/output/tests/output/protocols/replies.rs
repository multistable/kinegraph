// SPDX-License-Identifier: Apache-2.0
//! What `beat` and `settle` answer, against the published schema of the worker's calls: the reader of each reply reads what its definition takes, and refuses what it refuses, row by row of one table. Both are written by hand, the reader of `settle`'s reply and its definition, so the table is where they are held to one another.

use access::Space;
use kinegraph_runs::{BeatReplyRead, SettleReplyRead};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::planting::as_list;
use crate::schemas::{complaints_of_at, with};
use crate::values::written;
use crate::worker::planted_replies;
use crate::worker_values as calls;

/// The published schema of the worker's calls.
const WORKER: &str = "contracts/schemas/worker.v1.json";

/// Returns whether the definition `name` of the published schema, read alone beside the definitions that it names, takes `value`.
///
/// # Panics
///
/// Where the schema cannot be read, so that a schema that is not there is never taken for one that refuses.
fn takes(name: &str, value: &Value) -> bool {
    let complaints = complaints_of_at(WORKER, name, value);
    assert!(complaints.is_ok(), "{complaints:?}");
    complaints == Ok(Vec::new())
}

/// Returns whether serde reads `value` as a `T`.
fn reads<T: DeserializeOwned>(value: &Value) -> bool {
    serde_json::from_value::<T>(value.clone()).is_ok()
}

/// Returns whether the reader of the reply that the definition `name` states reads `value`.
///
/// # Panics
///
/// Where `name` states no reply of `beat` or `settle`.
fn read(name: &str, value: &Value) -> bool {
    match name {
        "BeatReply" => reads::<BeatReplyRead>(value),
        "SettleReply" => reads::<SettleReplyRead>(value),
        _ => panic!("{name} is no reply of `beat` or `settle`"),
    }
}

/// Returns the replies of the table, each by the definition that states it, and whether it is taken: what the types write, a later verdict, a member more, a later kind of value found, and a reply out of its form: one whose verdict is known and that is not in that verdict's form, one whose `verdict` is no text, and one written as a list.
fn rows() -> Vec<(&'static str, Value, bool)> {
    let violation = written(&calls::settle_replies()[3])["violation"].clone();
    let mut rows: Vec<(&'static str, Value, bool)> = Vec::new();
    rows.extend(calls::beat_replies().map(|reply| ("BeatReply", written(&reply), true)));
    rows.extend(calls::settle_replies().map(|reply| ("SettleReply", written(&reply), true)));
    for verdict in ["go_on", "stop", "unknown"] {
        let more = json!({"verdict": verdict, "later": {"a": 1}});
        rows.push(("BeatReply", more, true));
    }
    for verdict in ["accepted", "ended", "unknown"] {
        let more = json!({"verdict": verdict, "later": {"a": 1}});
        rows.push(("SettleReply", more, true));
    }
    let violated = json!({"verdict": "violated", "violation": violation, "later": {"a": 1}});
    let later_found = with(&violated, "/violation", "found", Some(json!("date")));
    rows.extend([
        ("BeatReply", json!({"verdict": "pause"}), true),
        ("SettleReply", json!({"verdict": "pause"}), true),
        (
            "SettleReply",
            json!({"verdict": "pause", "violation": violation}),
            true,
        ),
        ("SettleReply", violated.clone(), true),
        (
            "SettleReply",
            with(&later_found, "/violation", "later", Some(json!(1))),
            true,
        ),
        ("SettleReply", json!({"verdict": "violated"}), false),
        (
            "SettleReply",
            with(&violated, "/violation", "at", Some(json!("key"))),
            false,
        ),
        (
            "SettleReply",
            with(&violated, "/violation", "found", None),
            false,
        ),
        (
            "SettleReply",
            with(&violated, "/violation", "found", Some(json!(3))),
            false,
        ),
        (
            "SettleReply",
            with(&violated, "", "violation", Some(json!("a text"))),
            false,
        ),
        ("SettleReply", as_list(&violated), false),
    ]);
    for name in ["BeatReply", "SettleReply"] {
        for verdict in [json!(1), Value::Null, json!(["stop"])] {
            rows.push((name, json!({"verdict": verdict}), false));
        }
        rows.push((name, json!({"later": 1}), false));
        rows.push((name, json!(["stop"]), false));
    }
    rows
}

/// The reader of each reply of `beat` and `settle` and its published definition agree, on every row of one table.
///
/// Scenario: each row of the table is read by its reply's reader and judged by its definition in `contracts/schemas/worker.v1.json`, read alone: what the types write, each known verdict with a member more, `pause` for both replies and beside a violation, `violated` with a member more at the reply and in its violation and a kind of value found `date`; then `violated` with no violation, with one whose place is no pointer, with no `found`, with `found` 3, and with a violation that is a text; `verdict` 1, null and a list, no `verdict` at all, and a whole reply written as a list, for both; and the replies that the schema's own test plants.
///
/// Expected behavior:
/// - each row that is taken passes its definition and is read;
/// - each other row fails its definition and is refused by its reader.
#[test]
fn the_reader_of_a_reply_and_its_definition_agree_on_every_row() {
    let space: Space = "team-a".parse().unwrap();
    let planted = planted_replies(&space)
        .into_iter()
        .filter(|(name, _)| matches!(*name, "BeatReply" | "SettleReply"))
        .map(|(name, reply)| (name, reply, false));

    for (name, reply, taken) in rows().into_iter().chain(planted) {
        assert_eq!(takes(name, &reply), taken, "{name} judges {reply}");
        assert_eq!(read(name, &reply), taken, "{name}'s reader reads {reply}");
    }
}
