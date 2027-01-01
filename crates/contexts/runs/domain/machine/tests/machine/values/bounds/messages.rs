// SPDX-License-Identifier: Apache-2.0
//! A value's bound where a message enters a run (bounds §1, types §2.5): its payload, whatever the receive's schema says.

use runs::MessageReply;
use serde_json::{Value, json};

use super::{DEEPER, LARGER, list, past, text};
use crate::messages::message;
use crate::{graph, started, step};

/// A message's payload is held to the bound of a value before its receive's schema, and one past it is violated as a whole, whether the schema passes it or not; and a message for a receive that the run does not have is that first, whatever its payload (foundations §2.5).
///
/// Scenario: for a receive with no `data_schema`, and for one that takes an object, a message arrives with a text whose canonical form is 1,048,576 bytes, with one a byte larger, with a list that nests 128 deep, and with one 129 deep; and the larger text arrives for a receive that the document does not have.
///
/// Expected behavior:
/// - the text and the list at the bound are admitted by the first, and are violated at their type by the second;
/// - the larger text is violated by each as larger than the bound, and the deeper list as deeper than it, each at the whole value;
/// - the one for no receive is `no_receive`.
#[test]
fn a_message_s_payload_is_held_to_the_bound_before_its_schema() {
    for (schema, admits) in [(None, true), (Some(json!({"type": "object"})), false)] {
        let mut with = json!({"name": "nudge"});
        if let Some(schema) = schema {
            with["data_schema"] = schema;
        }
        let graph = graph(&json!({
            "kinegraph": 1,
            "name": "bound",
            "nodes": [
                {"id": "start", "kind": "on_start@1"},
                {"id": "hold", "kind": "wait@1", "with": {"duration_seconds": 60}},
                {"id": "asked", "kind": "receive@1", "with": with}
            ],
            "edges": [{"from": "start", "to": "hold"}]
        }));
        let state = step(&graph, None, &started("start", json!({})))
            .unwrap()
            .state;
        let sent = |receive: &str, payload: Value| {
            step(&graph, Some(&state), &message("m1", receive, payload))
                .unwrap()
                .message
                .unwrap()
        };
        let reply = |payload: Value| sent("nudge", payload);
        let not_its_type = |found: &str| MessageReply::Violated {
            violation: past("an object", found),
        };
        for (payload, found) in [(text(1_048_574), "string"), (list(128), "array")] {
            let expected = if admits {
                MessageReply::Admitted
            } else {
                not_its_type(found)
            };
            assert_eq!(reply(payload), expected, "{found}");
        }
        for (payload, violation) in [
            (text(1_048_575), past(LARGER, "string")),
            (list(129), past(DEEPER, "array")),
        ] {
            assert_eq!(reply(payload), MessageReply::Violated { violation });
        }
        assert_eq!(sent("nobody", text(1_048_575)), MessageReply::NoReceive);
    }
}
