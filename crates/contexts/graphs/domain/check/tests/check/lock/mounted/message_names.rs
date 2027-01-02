// SPDX-License-Identifier: Apache-2.0
//! The name of a message in a mounted process's manifest, which is written as a node's id is
//! (manifest §3, document §2).

use graphs::Rule;
use serde_json::json;

use super::{each_is_refused_where_it_stands, with};
use crate::lock::checked;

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
