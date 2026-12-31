// SPDX-License-Identifier: Apache-2.0
//! A template, worked out over what its reader reads (document §4): the text of its parts, one after another, each text as it stands and each slot as the value at its path prints.

use check::Template;
use serde_json::Value;
use template::Part;

/// Returns the text that `template` gives over `data`, what its reader reads. It always gives one: a slot whose path finds nothing prints as an empty text, and so nothing here fails.
pub(super) fn printed(template: &Template, data: &Value) -> String {
    (template.parts().iter())
        .map(|part| match part {
            Part::Text(text) => text.clone(),
            Part::Slot(path) => print((data.as_object()).and_then(|data| path.evaluate(data))),
        })
        .collect()
}

/// Returns what the value `found`, that of a slot, prints: a text itself; null, and nothing found, an empty text; and any other value its canonical form (types §4), in which a whole number has no fraction and an object's members stand by their keys.
fn print(found: Option<Value>) -> String {
    match found {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(text)) => text,
        Some(value @ (Value::Bool(_) | Value::Number(_) | Value::Array(_) | Value::Object(_))) => {
            canonical_text(&value)
        }
    }
}

/// Returns the canonical form of `value` as text.
#[expect(
    clippy::expect_used,
    reason = "a value holds no number that no finite double holds, since no build switches on serde_json's arbitrary_precision, and a canonical form is UTF-8"
)]
fn canonical_text(value: &Value) -> String {
    let form =
        canonical::canonical(value).expect("a value holds no number that no finite double holds");
    String::from_utf8(form).expect("a canonical form is UTF-8")
}
