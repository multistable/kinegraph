// SPDX-License-Identifier: Apache-2.0
//! A value validated against a schema at a point of entry (types §2.5), and the violation that describes one that does not pass (errors §1); and a value held to a value's bound (bounds §1), which each point of entry asks before the schema.

use found::Found;
use pointer::Pointer;
use runs::Violation;
use runs::{VALUE_DEEPEST, VALUE_MOST_BYTES};
use serde_json::Value;
use validator::{Unmet, Validator};

/// Returns the violation that describes a value through `unmet`, a keyword of a schema that it does not meet (errors §1). It is the one place where a violation is written from an unmet keyword: the machine writes each of its own here, for every point of entry that validates a value, and every reader above the machine that describes a value as a violation reads it here; a call's body that its definition refuses is said as `malformed` by access's reader of a body, from the same keyword's `at`, `expectation` and `found`.
///
/// `at` and `found` are the unmet keyword's. `expected` is what the keyword expected, in the validator's words ([`Unmet::expectation`]), as in `an integer`: the one text that describes an unmet keyword wherever a value is validated. Errors §1 says that `expected` is text and fixes no form, so nothing may read it for meaning: it is for a person.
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
/// assert_eq!(described.expected, "an integer");
/// assert_eq!(described.found.to_string(), "string");
/// # Ok::<(), validator::Unread>(())
/// ```
#[must_use]
pub fn violation(unmet: &Unmet) -> Violation {
    Violation {
        at: unmet.at.clone(),
        expected: unmet.expectation(),
        found: unmet.found,
    }
}

/// Returns nothing where `value` passes what `validator` read, or the violation that describes it: of the keywords that it does not meet, the first in the validator's order, by the place in the value, then by the keyword's place in the schema, then by the keyword (types §2.5). That order is the validator's own and reads no order of keys, so the same value and schema always give the same violation.
///
/// # Examples
///
/// ```
/// use kinegraph_machine::violated;
/// use serde_json::json;
/// use validator::Validator;
///
/// let validator = Validator::new(&json!({"properties": {"cents": {"type": "integer"}}}))?;
/// assert_eq!(violated(&validator, &json!({"cents": 10})), None);
/// let described = violated(&validator, &json!({"cents": "ten"}));
/// assert_eq!(described.map(|violation| violation.at.to_string()), Some("/cents".to_owned()));
/// # Ok::<(), validator::Unread>(())
/// ```
#[must_use]
pub fn violated(validator: &Validator, value: &Value) -> Option<Violation> {
    validator.unmet(value).first().map(violation)
}

/// Returns nothing where `value`, as it enters at a point of entry (types §2.5), is within a value's bound and passes `schema`, where there is one; or the violation that describes it: the bound's ([`past_the_bound`]), whatever the schema says, and else the schema's ([`violated`]). A value past the bound is not validated.
///
/// # Examples
///
/// ```
/// use kinegraph_machine::entered;
/// use serde_json::json;
/// use validator::Validator;
///
/// let validator = Validator::new(&json!({"properties": {"cents": {"type": "integer"}}}))?;
/// assert_eq!(entered(Some(&validator), &json!({"cents": 10})), None);
/// assert_eq!(entered(None, &json!({"cents": "ten"})), None);
/// let past = json!("a".repeat(1_048_575));
/// let described = entered(Some(&validator), &past);
/// assert_eq!(described.map(|violation| violation.at.to_string()), Some(String::new()));
/// # Ok::<(), validator::Unread>(())
/// ```
#[must_use]
pub fn entered(schema: Option<&Validator>, value: &Value) -> Option<Violation> {
    past_the_bound(value).or_else(|| schema.and_then(|schema| violated(schema, value)))
}

/// Returns nothing where `value` is within a value's bound (bounds §1), or the violation that describes it: at the whole value, with the value's kind as found, and as expected the bound that it does not pass. How deep it nests is asked first, so that its canonical form is written only of a value that nests within the bound, which the writer of the form needs; a value past both is described by its depth.
///
/// A value with no canonical form, which holds a number that no finite double holds, has no size within the bound, and is described by its size. Only `serde_json`'s feature `arbitrary_precision` makes such a value, and no crate of the workspace turns it on.
///
/// # Examples
///
/// ```
/// use kinegraph_machine::past_the_bound;
/// use serde_json::json;
///
/// assert_eq!(past_the_bound(&json!("a".repeat(1_048_574))), None);
/// let described = past_the_bound(&json!("a".repeat(1_048_575)));
/// assert_eq!(described.map(|violation| violation.found.to_string()), Some("string".to_owned()));
/// ```
#[must_use]
pub fn past_the_bound(value: &Value) -> Option<Violation> {
    let found = Found::of(value);
    if deeper_than(value, VALUE_DEEPEST) {
        return Some(Violation {
            at: Pointer::root(),
            expected: format!("a value that nests no deeper than {VALUE_DEEPEST}"),
            found,
        });
    }
    let within = canonical::canonical(value).is_ok_and(|form| form.len() <= VALUE_MOST_BYTES);
    (!within).then(|| too_large(found))
}

/// Returns the violation of a whole value, of the kind `found`, that is larger than a value's bound (bounds §1).
pub(crate) fn too_large(found: Found) -> Violation {
    Violation {
        at: Pointer::root(),
        expected: format!(
            "a value of at most {VALUE_MOST_BYTES} bytes, written in its canonical form"
        ),
        found,
    }
}

/// Returns whether `value` nests deeper than `most`: a value that is no object and no list nests 0 deep, and an object or a list one deeper than the deepest value that it holds, and 1 deep where it holds none (bounds §7). The walk goes no deeper than one level past `most`, however deep the value nests.
fn deeper_than(value: &Value, most: usize) -> bool {
    match value {
        Value::Array(items) => most == 0 || items.iter().any(|item| deeper_than(item, most - 1)),
        Value::Object(members) => {
            most == 0 || members.values().any(|member| deeper_than(member, most - 1))
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => false,
    }
}
