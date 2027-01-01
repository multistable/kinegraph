// SPDX-License-Identifier: Apache-2.0
//! Values of the three calls that a client makes of runs, `start`, `read` and `message`, each body with what may be left out left out and with every member given, and each reply, built once for the two crates whose tests write them: the runs crate asserts their JSON and reads the bodies back, and the output crate the schema's verdict on them.

use std::collections::BTreeMap;
use std::num::NonZeroU64;

use found::Found;
use graphs::{Name, WorkflowName};
use kinegraph_runs::record::Status;
use kinegraph_runs::{
    ArrivalId, Labels, MessageBody, MessageReply, NotYetWritten, Read, ReadReply, RunId, Start,
    StartKey, StartReply, StartVerdict, Violation, WaitSeconds,
};
use pointer::Pointer;
use serde_json::{Value, json};

use crate::record_values;

/// The id of the run that the values name, written as a server makes one (starts §2).
pub(crate) const RUN: &str = "0194b0a8-6c1e-7cc2-9b44-5a1f0f6b2e3d";

/// Returns a `start` that names its workflow alone.
pub(crate) fn bare_start() -> Start {
    Start {
        workflow: WorkflowName::written("refunds").unwrap(),
        event: None,
        key: None,
        labels: None,
        trigger: None,
    }
}

/// Returns a `start` with every member given: an event, a key, two labels and a trigger.
pub(crate) fn start() -> Start {
    Start {
        event: json!({"order": "A-1", "cents": 150}).as_object().cloned(),
        key: StartKey::new("order-42".to_owned()),
        labels: Labels::new(BTreeMap::from([
            ("team".parse().unwrap(), "billing".to_owned()),
            ("region".parse().unwrap(), "eu-1".to_owned()),
        ])),
        trigger: Some(Name("by_hand".to_owned())),
        ..bare_start()
    }
}

/// Returns what `start` answers with each verdict, `started` and `duplicate`, of the run [`RUN`].
pub(crate) fn start_replies() -> [StartReply; 2] {
    [StartVerdict::Started, StartVerdict::Duplicate].map(|verdict| StartReply {
        verdict,
        run: RunId(RUN.to_owned()),
    })
}

/// Returns a `read` of the whole record, one of the update after 3, and one of the update after 3 held for 60 seconds at most.
pub(crate) fn reads() -> [Read; 3] {
    let whole = Read {
        run: RunId(RUN.to_owned()),
        after: None,
        wait_seconds: None,
    };
    let after = NonZeroU64::new(3);
    [
        whole.clone(),
        Read {
            after,
            ..whole.clone()
        },
        Read {
            after,
            wait_seconds: Some(WaitSeconds::MOST),
            ..whole
        },
    ]
}

/// Returns what `read` answers with a whole record, numbered 3: the run's own fields, the firing that succeeded after an attempt that failed, a token, and the message whose payload does not pass, and the four lists of what this build writes none of, empty; and an update after 3 in which nothing changed, with no run's own fields.
pub(crate) fn read_replies() -> [ReadReply; 2] {
    let number = NonZeroU64::new(3).unwrap();
    let [_, _, succeeded, ..] = record_values::firings();
    let [_, _, violated, ..] = record_values::messages();
    let whole = ReadReply {
        number,
        run: Some(record_values::run(Status::Running, Vec::new())),
        firings: vec![succeeded],
        tokens: vec![record_values::token()],
        messages: vec![violated],
        receipts: NotYetWritten,
        asked_jobs: NotYetWritten,
        asked_approvals: NotYetWritten,
        turn_summaries: NotYetWritten,
    };
    let nothing = ReadReply {
        number,
        run: None,
        firings: Vec::new(),
        tokens: Vec::new(),
        messages: Vec::new(),
        ..whole.clone()
    };
    [whole, nothing]
}

/// Returns what a message may carry, one of each form of a JSON value that a payload is read as: an object, a list, a text, a number and null.
pub(crate) fn payloads() -> [Value; 5] {
    [
        json!({"cents": 150}),
        json!([1, 2]),
        json!("paid"),
        json!(1.5),
        Value::Null,
    ]
}

/// Returns a `message` `m-1` to the run [`RUN`], for the receive `payment`, that carries `payload`.
pub(crate) fn message(payload: Value) -> MessageBody {
    MessageBody {
        run: RunId(RUN.to_owned()),
        id: ArrivalId("m-1".to_owned()),
        receive: Name("payment".to_owned()),
        payload,
    }
}

/// Returns what `message` answers with each verdict, in the order of foundations §2.5, `violated` with the violation of a payload that holds no `cents`.
pub(crate) fn message_replies() -> [MessageReply; 7] {
    let violation = Violation {
        at: Pointer::root().key("cents"),
        expected: "\"type\": \"integer\"".to_owned(),
        found: Found::Missing,
    };
    [
        MessageReply::RunEnded,
        MessageReply::NoReceive,
        MessageReply::Violated { violation },
        MessageReply::Duplicate,
        MessageReply::Taken,
        MessageReply::Full,
        MessageReply::Admitted,
    ]
}
