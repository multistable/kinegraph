// SPDX-License-Identifier: Apache-2.0
//! A request's wait against API §6: from 0 to 60 seconds, as `take` and `read` take it, one type for both.

use std::time::Duration;

use kinegraph_runs::{Take, WaitSeconds};
use serde_json::{Value, json};

use crate::literals::read;

/// A wait is read from 0 to 60 seconds and refused past them, and its schema, in `take`'s, says the same bounds in place.
///
/// Scenario: the integers 0, 60 and 61, a negative one and a text are read as a wait; then `take`'s schema is read at `wait_seconds`.
///
/// Expected behavior:
/// - 0 and 60 are read, each as its seconds and as a duration of as many seconds, and written back as the same integer;
/// - 61, -1 and `"60"` are refused;
/// - `take`'s schema states `wait_seconds` in place, an integer from 0 to 60, with no reference to a definition.
#[test]
fn a_wait_is_read_from_0_to_60_seconds_and_no_more() {
    for seconds in [0, 60] {
        let wait = read::<WaitSeconds>(&json!(seconds));
        assert_eq!(wait.map(WaitSeconds::seconds), Some(seconds));
        let duration = Duration::from_secs(u64::from(seconds));
        assert_eq!(wait.map(WaitSeconds::duration), Some(duration));
        assert_eq!(wait.map(|wait| json!(wait)), Some(json!(seconds)));
    }
    for refused in [json!(61), json!(-1), json!("60")] {
        assert_eq!(read::<WaitSeconds>(&refused), None, "{refused}");
    }

    let schema = serde_json::to_value(schemars::schema_for!(Take)).unwrap();
    let wait = &schema["properties"]["wait_seconds"];
    assert_eq!(
        (
            &wait["type"],
            &wait["minimum"],
            &wait["maximum"],
            &wait["$ref"]
        ),
        (
            &json!(["integer", "null"]),
            &json!(0),
            &json!(60),
            &Value::Null
        )
    );
}
