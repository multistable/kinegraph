// SPDX-License-Identifier: Apache-2.0
//! A template, worked out over what its reader reads (document §4): the text of its parts, one after another, each text as it stands and each slot as the value at its path prints.

use check::Template;
use runs::VALUE_MOST_BYTES;
use serde_json::Value;
use template::Part;

/// Returns the text that `template` gives over `data`, what its reader reads. It always gives one: a slot whose path finds nothing prints as an empty text, and so nothing here fails.
///
/// A text longer than a value's bound (bounds §1) breaks off after the part that takes it past: a short template of many slots, each of which prints a large value, would else take the memory of them all before anything refuses it. What there is of it is past the bound as the whole text is, so the configuration that holds it is refused with the same violation, which says the bound and nothing of the text.
pub(super) fn printed(template: &Template, data: &Value) -> String {
    let mut printed = String::new();
    for part in template.parts() {
        if printed.len() > VALUE_MOST_BYTES {
            break;
        }
        match part {
            Part::Text(text) => printed.push_str(text),
            Part::Slot(path) => {
                let found = (data.as_object()).and_then(|data| path.evaluate(data));
                printed.push_str(&print(found));
            }
        }
    }
    printed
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

#[cfg(test)]
mod tests {
    use check::{Formed, Shape};
    use graphs::Name;
    use serde_json::json;

    use super::printed;

    /// A template's text breaks off after the part that takes it past a value's bound, so that what a template prints takes no more than the bound and one part, however many slots it has. A run ends alike either way, so the text is looked at here.
    ///
    /// Scenario: the template of an effect after a start is two slots of `input.v`, a full stop and a third such slot, and `v` is a text of 524,288 letters, of which two make the bound of 1,048,576 bytes and no more.
    ///
    /// Expected behavior:
    /// - the text is the two slots and the full stop, of 1,048,577 bytes: at the bound it goes on, and past it the third slot is not printed.
    #[test]
    fn a_template_s_text_breaks_off_past_a_value_s_bound() {
        let lock = json!({"lock": 1, "kinds": [{
            "manifest": 1,
            "kind": "shop.tell",
            "version": "1",
            "shape": "effect",
            "description": "Tell a customer.",
            "config": {"type": "object", "additionalProperties": false, "properties": {
                "note": {"type": "string", "x-takes": "template"}
            }},
            "ports": {"main": {"schema": {}}}
        }]});
        let note = "{{ input.v }}{{ input.v }}.{{ input.v }}";
        let document = json!({
            "kinegraph": 1,
            "name": "tells",
            "nodes": [
                {"id": "start", "kind": "on_start@1"},
                {"id": "tell", "kind": "shop.tell@1", "with": {"note": note}}
            ],
            "edges": [{"from": "start", "to": "tell"}]
        });
        let lock = check::check_lock_file(&check::parse(&lock.to_string(), None).unwrap()).unwrap();
        let graph =
            check::check(&check::parse(&document.to_string(), None).unwrap(), &lock).unwrap();
        let tell = graph.node(&Name("tell".to_owned())).unwrap();
        let Shape::Effect(effect) = tell.shape() else {
            panic!("an effect");
        };
        let Formed::Template(note) = &effect.manifested().configuration()["note"] else {
            panic!("a template");
        };
        let text = printed(note, &json!({"input": {"v": "a".repeat(524_288)}}));
        assert_eq!((text.len(), text.ends_with('.')), (1_048_577, true));
    }
}
