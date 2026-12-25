// SPDX-License-Identifier: Apache-2.0
//! A member that is there, as [`kinegraph_runs::present`] reads it for a field that may be left out: null is the value null where the member's type takes it and is refused where it does not, and a member that is left out is none.

use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::literals::read;

/// Two members that may be left out, each read through [`kinegraph_runs::present`]: one of any value, null among them, and one of an object alone.
#[derive(Debug, PartialEq, Deserialize)]
struct Held {
    /// A member of any value.
    #[serde(default, deserialize_with = "kinegraph_runs::present")]
    value: Option<Value>,
    /// A member of an object alone.
    #[serde(default, deserialize_with = "kinegraph_runs::present")]
    object: Option<Map<String, Value>>,
}

/// A member of any value that is written null is the null, and one that is left out is none.
///
/// Scenario: `value` is read written null, written `1`, and left out.
///
/// Expected behavior:
/// - written null, it is the null;
/// - written `1`, it is `1`;
/// - left out, it is none.
#[test]
fn a_member_of_any_value_written_null_is_the_null_and_one_left_out_is_none() {
    let value = |given: &Value| read::<Held>(given).map(|held| held.value);
    assert_eq!(value(&json!({"value": null})), Some(Some(Value::Null)));
    assert_eq!(value(&json!({"value": 1})), Some(Some(json!(1))));
    assert_eq!(value(&json!({})), Some(None));
}

/// A member whose type refuses null is refused where it is written null, and is none only where it is left out.
///
/// Scenario: `object` is read written null, written `{}`, and left out.
///
/// Expected behavior:
/// - written null, the whole is refused;
/// - written `{}`, it is the empty object;
/// - left out, it is none.
#[test]
fn a_member_written_null_is_refused_where_its_type_refuses_null() {
    let object = |given: &Value| read::<Held>(given).map(|held| held.object);
    assert_eq!(object(&json!({"object": null})), None);
    assert_eq!(object(&json!({"object": {}})), Some(Some(Map::new())));
    assert_eq!(object(&json!({})), Some(None));
}
