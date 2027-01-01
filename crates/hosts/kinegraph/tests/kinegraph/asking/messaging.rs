// SPDX-License-Identifier: Apache-2.0
//! `runs message`, run as its caller runs it against a server that the built program runs: a run that waits is sent messages, the effect after the receive reads what the one that was admitted carries, and the run ends and is read with what became of each; and a message past either of its bounds is refused with its place.

use std::net::SocketAddr;

use serde_json::{Value, json};

use super::{commands, ran};
use crate::running::{A_DAY, DEVELOPMENT, Running, posted, take, thin_big};
use crate::shared::folder;

/// Returns the document of `approving`: a start; after it `hold`, a wait of a second, and `early`, the refund of the event's order; and a receive named `approved` of messages that hold a text `order`, and after it `refund`, the refund of the message's order. So a run that the worker has not refunded the first order of has not ended.
fn approving() -> Value {
    let refund = |id: &str, order: &str| {
        json!({
            "id": id,
            "kind": "shop.refund@1",
            "with": {"order_id": {"$expr": order}},
            "timeout_seconds": A_DAY,
        })
    };
    json!({
        "kinegraph": 1,
        "name": "approving",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "hold", "kind": "wait@1", "with": {"duration_seconds": 1}},
            refund("early", "input.order"),
            {"id": "asked", "kind": "receive@1", "with": {"name": "approved", "data_schema": {
                "type": "object",
                "properties": {"order": {"type": "string"}},
                "required": ["order"],
            }}},
            refund("refund", "steps.asked.output.order"),
        ],
        "edges": [
            {"from": "start", "to": "hold"},
            {"from": "start", "to": "early"},
            {"from": "asked", "to": "refund"},
        ],
    })
}

/// Deploys [`approving`] to the server at `address`, with the manifest of `shop.refund@1` whose `order_id` takes an expression.
fn deploy(address: SocketAddr) {
    let mut refund: Value = serde_json::from_str(thin_big().manifests[0]).unwrap();
    refund["config"]["properties"]["order_id"]["x-takes"] = json!("expression");
    let body = json!({"workflows": [{"document": approving()}], "manifests": [refund]});
    let deployed = posted(address, "releases/deploy", "", body.to_string().as_bytes());
    assert_eq!(deployed.status, 200, "{}", deployed.json());
}

/// Takes the next job that the server at `address` has, settles it with a refund, and returns the order that it is of.
fn refunded(address: SocketAddr) -> Value {
    let taken = posted(address, "runs/take", "", take(5).to_string().as_bytes()).json();
    let job = &taken["jobs"][0];
    let settle = json!({
        "protocol": 1,
        "key": job["key"],
        "attempt": job["attempt"],
        "result": {"refund_id": "r1"},
    });
    let settled = posted(address, "runs/settle", "", settle.to_string().as_bytes());
    assert_eq!(settled.status, 200);
    job["given"]["config"]["order_id"].clone()
}

/// A run that waits is sent a message by `runs message`, whose effect reads it; the run ends, and its record holds each message with who sent it and its verdict.
///
/// Scenario: a server in development holds `approving`; a run of it is started with the order `o-1`; `runs message` is run for `approved` with the id `m-1` and the order `o-2` in a file, then with the same words again, then with the id `m-2` and no order, then for a receive that the workflow does not have; a worker takes each job that there is and settles it; the run is waited for with `runs wait`, and read with the next action of the first message as it is written; then `runs message` is run again with a new id, and to a run that is not there.
///
/// Expected behavior:
/// - the first is `admitted`, the second `duplicate`, the third `violated` at `/order`, and the fourth `no_receive`, each exits 0, and the next action of each reads the run;
/// - the two jobs hold the orders `o-1` and `o-2`;
/// - the run has completed, and its record holds the four messages in their order, each of the development identity and with its verdict;
/// - the message to the run that has ended is `run_ended`, and exits 0;
/// - the one to the run that is not there is `not_found`, and exits 3.
#[test]
fn a_run_that_waits_takes_a_message_and_its_effect_reads_it() {
    let at = folder("asking-message");
    let (_running, address) = Running::ready_in(&at, &DEVELOPMENT);
    deploy(address);
    let server = format!("http://{address}");
    let told = ["--server", server.as_str(), "--space", "shop"];
    let asked = |words: &[&str]| ran(&at, &[words, &told].concat(), &[]);
    let (started, _) = asked(&[
        "runs",
        "start",
        "approving",
        "--event",
        r#"{"order": "o-1"}"#,
    ]);
    let run = started["result"]["run"].as_str().unwrap().to_owned();
    std::fs::write(at.join("approval.json"), r#"{"order": "o-2"}"#).unwrap();
    let sent = |to: &str, id: &str, receive: &str, payload: &str| {
        asked(&[
            "runs",
            "message",
            to,
            "--id",
            id,
            "--receive",
            receive,
            "--payload",
            payload,
        ])
    };

    let lines = [
        sent(&run, "m-1", "approved", "@approval.json"),
        sent(&run, "m-1", "approved", "@approval.json"),
        sent(&run, "m-2", "approved", "{}"),
        sent(&run, "m-3", "refused", "null"),
    ];
    let orders = [refunded(address), refunded(address)];
    let (waited, _) = asked(&["runs", "wait", &run]);
    let next = commands(&lines[0].0).remove(0);
    let words: Vec<&str> = next.split(' ').skip(1).collect();
    let (read, _) = ran(&at, &words, &[]);

    let read_it = format!("kinegraph runs read {run} --server {server} --space shop");
    for ((line, exit), verdict) in
        (lines.iter()).zip(["admitted", "duplicate", "violated", "no_receive"])
    {
        assert_eq!(
            (&line["result"]["verdict"], *exit),
            (&json!(verdict), Some(0))
        );
        assert_eq!(commands(line), [read_it.as_str()]);
    }
    assert_eq!(lines[2].0["result"]["violation"]["at"], "/order");
    assert_eq!(orders, [json!("o-1"), json!("o-2")]);
    assert_eq!(waited["result"]["run"]["status"], "completed");
    let messages: Vec<Value> = (read["result"]["messages"].as_array().unwrap().iter())
        .map(|message| json!([message["id"], message["sender"], message["verdict"]]))
        .collect();
    let dev = json!({"principal": "dev"});
    assert_eq!(
        messages,
        [
            json!(["m-1", dev, "admitted"]),
            json!(["m-1", dev, "duplicate"]),
            json!(["m-2", dev, "violated"]),
            json!(["m-3", dev, "no_receive"]),
        ]
    );
    let (ended, ended_exit) = sent(&run, "m-4", "approved", "@approval.json");
    assert_eq!(
        (&ended["result"], ended_exit),
        (&json!({"verdict": "run_ended"}), Some(0))
    );
    let (missing, missing_exit) = sent("never-started", "m-5", "approved", "@approval.json");
    assert_eq!(
        (&missing["error"]["reason"], missing_exit),
        (&json!("not_found"), Some(3))
    );
}

/// A message past either of its bounds is the line of the server's problem, `malformed`, with its place in the body, whatever the run that it is for.
///
/// Scenario: a server in development, in which nothing was deployed, is sent by `runs message`, for a run that is not there, a message whose id is 129 characters, and one whose payload, in a file, is a text that JSON writes in 1,048,577 bytes.
///
/// Expected behavior:
/// - each is no result but a refusal, `malformed` with the code `invalid_input`, and exits 6;
/// - its details are the server's: at `/id`, in the words of the body's schema, and at `/payload`, a value of at most 1,048,576 bytes, each finding `string`.
#[test]
fn a_message_past_a_bound_is_refused_with_its_place() {
    let at = folder("asking-message-past-a-bound");
    let (_running, address) = Running::ready_in(&at, &DEVELOPMENT);
    let server = format!("http://{address}");
    let long = "m".repeat(129);
    let payload = json!("p".repeat(1_048_575)).to_string();
    std::fs::write(at.join("large.json"), payload).unwrap();

    for (id, payload, details) in [
        (
            long.as_str(),
            "null",
            json!({"at": "/id", "expected": "text of at most 128 characters", "found": "string"}),
        ),
        (
            "m-1",
            "@large.json",
            json!({
                "at": "/payload",
                "expected": "a value of at most 1048576 bytes, written in its canonical form",
                "found": "string",
            }),
        ),
    ] {
        let words = [
            "runs",
            "message",
            "never-started",
            "--id",
            id,
            "--receive",
            "approved",
            "--payload",
            payload,
            "--server",
            server.as_str(),
            "--space",
            "shop",
        ];
        let (line, exit) = ran(&at, &words, &[]);

        assert_eq!(line["ok"], false);
        assert_eq!(
            (&line["error"]["code"], &line["error"]["reason"], exit),
            (&json!("invalid_input"), &json!("malformed"), Some(6))
        );
        assert_eq!(line["error"]["details"], details);
    }
}
