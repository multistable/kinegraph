// SPDX-License-Identifier: Apache-2.0
//! The name of a message in a mounted process's manifest, which is written as a node's id is
//! (manifest §3, document §2) and is no other message's, the case of letters ignored (manifest §7,
//! 8).

use graphs::Rule;
use serde_json::{Value, json};

use super::{at, each_is_refused_where_it_stands, with};
use crate::lock::{checked, refused};

/// A mounted process gives each of its messages a name, written as a node's id is, as it gives a
/// port one.
///
/// Scenario: a message is named `pick up`, then with the empty text, and then with 64 letters, each
/// with a schema; and then with 63 letters.
///
/// Expected behavior:
/// - each of the first three is refused with its one finding, at the message;
/// - the one of 63 letters is taken.
#[test]
fn a_message_of_a_mounted_process_is_named_as_a_node_s_id_is() {
    let no_name = "This is not a name, which is 1 to 63 of letters, digits, `_` and `-`.";
    let schema = json!({"type": "object"});
    let long = |letters: usize| format!("/messages/{}", "m".repeat(letters));
    for place in ["/messages/pick up", "/messages/", &long(64)] {
        each_is_refused_where_it_stands(&[(place, schema.clone(), Rule::NotAName, no_name)]);
    }
    assert!(checked(&with(&long(63), Some(schema))).is_ok());
}

/// No two messages of a mounted process share a name, the case of letters ignored, and each after
/// the first is refused at its name, which is judged for the rest as any other message is.
///
/// Scenario: the manifest takes `pick` and then `Pick`; `pick` and then `picked`; and `pick`,
/// `PICK` and then `Pick`, whose schema is the number 5.
///
/// Expected behavior:
/// - `Pick` is refused at its name, which names `pick`;
/// - `picked` is taken;
/// - of the three of one name, the second and the third are each refused, and name the first, and
///   the schema of the third is refused too.
#[test]
fn no_two_messages_of_a_mounted_process_share_a_name() {
    let of = |messages: Value| with("/messages", Some(messages));
    let schema = || json!({"type": "object"});
    let shared = |name: &str| {
        let message = "Another message has the name \"pick\", and no two messages of a process \
                       share a name, the case of letters ignored.";
        at(&format!("/messages/{name}"), Rule::StatedTwice, message)
    };
    assert_eq!(
        refused(&of(json!({"pick": schema(), "Pick": schema()}))),
        [shared("Pick")]
    );
    assert!(checked(&of(json!({"pick": schema(), "picked": schema()}))).is_ok());
    let three = refused(&of(json!({"pick": schema(), "PICK": schema(), "Pick": 5})));
    let form = "This field holds a schema, which is an object, and this value is not one.";
    assert_eq!(
        three,
        [
            shared("PICK"),
            shared("Pick"),
            at("/messages/Pick", Rule::WrongForm, form)
        ]
    );
}
