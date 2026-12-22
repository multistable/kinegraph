// SPDX-License-Identifier: Apache-2.0
//! A value held to a schema at a point of entry (types §2.5), and the violation that describes one that does not pass (errors §1).

use runs::Violation;
use serde_json::{Map, Value};
use validator::{Unmet, Unread, Validator};

/// Returns the violation that describes a value through `unmet`, a keyword of a schema that it does not meet (errors §1). It is the one place where the machine writes a violation, for every point of entry that validates a value.
///
/// `at` and `found` are the unmet keyword's. `expected` is the keyword with its value as the schema writes it, as in `"type": "integer"`, or the keyword alone, as in `"minimum"`, where the validator gives no value, since the keyword stands in a draft's own schema. Errors §1 says that `expected` is text and fixes no form, so nothing may read it for meaning: it is for a person.
///
/// # Examples
///
/// ```
/// use kinegraph_machine::violation;
/// use serde_json::json;
/// use validator::Validator;
///
/// let validator = Validator::new(&json!({"properties": {"cents": {"type": "integer"}}}))?;
/// let unmet = validator.unmet(&json!({"cents": "ten"}));
/// let described = violation(&unmet[0]);
/// assert_eq!(described.at.as_str(), "/cents");
/// assert_eq!(described.expected, r#""type": "integer""#);
/// assert_eq!(described.found.to_string(), "string");
/// # Ok::<(), validator::Unread>(())
/// ```
#[must_use]
pub fn violation(unmet: &Unmet) -> Violation {
    let keyword = Value::String(unmet.keyword.clone());
    Violation {
        at: unmet.at.clone(),
        expected: unmet.expected.as_ref().map_or_else(
            || keyword.to_string(),
            |value| format!("{keyword}: {value}"),
        ),
        found: unmet.found,
    }
}

/// Returns nothing where `value` passes `schema`, or the violation that describes it: of the keywords that it does not meet, the first in the validator's order, by the place in the value, then by the keyword's place in the schema, then by the keyword (types §2.5). That order is the validator's own and reads no order of keys, so the same value and schema always give the same violation.
///
/// # Errors
///
/// Returns why the validator cannot read `schema`.
pub(crate) fn held(
    schema: &Map<String, Value>,
    value: &Value,
) -> Result<Option<Violation>, Unread> {
    let validator = Validator::new(&Value::Object(schema.clone()))?;
    Ok(validator.unmet(value).first().map(violation))
}

/// Returns whether the validator can read `schema`.
pub(crate) fn is_read(schema: &Map<String, Value>) -> bool {
    Validator::new(&Value::Object(schema.clone())).is_ok()
}
