// SPDX-License-Identifier: Apache-2.0
//! What a template prints of what its reader reads (document §4): each kind of value, one that is missing or null, and a template inside an object and a list of a configuration; and that the text is held to its position, and to a value's bound, as what an expression gives is (types §2.5, bounds §1).

use graphs::EngineErrorType;
use kinegraph_machine::Step;
use serde_json::{Map, Value, json};

use crate::effects::{failed_with, runs};
use crate::{document, graph_beside, started, step};

/// Returns the manifest of the effect `shop.tell`, whose configuration takes templates: `note` a text, `short` a text of 12 characters at most that opens with `Dear `, and `letter` any value.
fn tell() -> Value {
    json!({
        "manifest": 1,
        "kind": "shop.tell",
        "version": "1",
        "shape": "effect",
        "description": "Tell a customer.",
        "config": {"type": "object", "additionalProperties": false, "properties": {
            "note": {"type": "string", "x-takes": "template"},
            "short": {"type": "string", "maxLength": 12, "pattern": "^Dear ", "x-takes": "template"},
            "letter": {"x-takes": "template"}
        }},
        "ports": {"main": {"schema": {}}}
    })
}

/// Returns the step that starts a run with `input` of a start and the effect `tell` after it, whose node writes `with`.
fn telling(with: &Value, input: Value) -> Step {
    let document = document(
        &json!([
            {"id": "start", "kind": "on_start@1"},
            {"id": "tell", "kind": "shop.tell@1", "with": with}
        ]),
        &json!([{"from": "start", "to": "tell"}]),
        None,
    );
    let graph = graph_beside(&document, &[tell()]);
    step(&graph, None, &started("start", input)).unwrap()
}

/// Returns the configuration that `tell` is asked to run with, in the step of [`telling`].
fn given(with: &Value, input: Value) -> Map<String, Value> {
    let stepped = telling(with, input);
    let [attempt] = runs(&stepped)[..] else {
        panic!("one attempt is asked for: {:?}", stepped.commands);
    };
    attempt.config.clone()
}

/// A slot prints the value at its path: a text itself, and a number, a boolean, a list or an object in its canonical form, where it stands among the template's texts.
///
/// Scenario: runs of `telling` whose `note` is `[{{ input.v }}]`, each started with another `v`: texts, one empty, one with quotes and a slot's own signs, `true`, `false`, whole numbers, one written `1.0`, one `1e17` and one `1e21`, a fraction, a list of a text and a number, and an object whose members are not written by their keys, with another inside it.
///
/// Expected behavior:
/// - each prints between the brackets as written beside it: a text as it is, and not between quotes, nor taken apart again; `1.0` as `1`, `1e17` as its digits and `1e21`, which has more than 21 of them, with its exponent; and the object with its members by their keys and no space.
#[test]
fn a_slot_prints_the_value_at_its_path() {
    let table = [
        (json!("Ann"), "Ann"),
        (json!(""), ""),
        (json!("\"é\" {{ input.v }}"), "\"é\" {{ input.v }}"),
        (json!(true), "true"),
        (json!(false), "false"),
        (json!(3), "3"),
        (json!(-3), "-3"),
        (json!(1.0), "1"),
        (json!(0.5), "0.5"),
        (json!(1e17), "100000000000000000"),
        (json!(1e21), "1e+21"),
        (json!(["b", 1.0, "a"]), r#"["b",1,"a"]"#),
        (
            json!({"b": 1.0, "a": {"d": [], "c": "é"}}),
            r#"{"a":{"c":"é","d":[]},"b":1}"#,
        ),
    ];
    for (value, printed) in table {
        let config = given(&json!({"note": "[{{ input.v }}]"}), json!({"v": value}));
        assert_eq!(config["note"], format!("[{printed}]"), "{value}");
    }
}

/// A slot whose path finds nothing, or a null, prints an empty text, and what holds the template stays: a template always gives a text, where an expression that gives no value leaves out what holds it (types §2.6, T6).
///
/// Scenario: a run of `telling` started with the input `{"name": "Ann", "none": null}`. `note` is a text with a slot of `input.name`, of `input.none`, of `input.gone`, of a key and an index inside each of the last two, and of what the start emitted at a key that it does not hold; and `letter` holds a template whose one slot finds nothing, one whose one slot finds the null, and an expression that finds nothing.
///
/// Expected behavior:
/// - `note` is the text with the name in its place, and nothing in the place of each other slot;
/// - of `letter`, each template is an empty text, and the expression is left out.
#[test]
fn a_slot_prints_what_is_missing_as_empty_text() {
    let with = json!({
        "note": "{{ input.name }}:{{ input.none }}{{ input.gone }},{{ input.none.a }}{{ input.gone[0].b }};{{ steps.start.output.gone }}.",
        "letter": {"a": "{{ input.gone }}", "b": "{{ input.none }}", "c": {"$expr": "input.gone"}}
    });
    let config = given(&with, json!({"name": "Ann", "none": null}));
    assert_eq!(config["note"], "Ann:,;.");
    assert_eq!(config["letter"], json!({"a": "", "b": ""}));
}

/// A template at a position inside an object or a list prints in its place, beside what the literals and the expressions there give.
///
/// Scenario: a run of `telling` started with `{"name": "Ann", "parcels": [{"id": "p1"}, {"id": "p2"}]}`, whose `letter` is an object of a literal, an expression and a list of a template of two slots that touch, one of a key of the second parcel and one of the first parcel whole, and a literal.
///
/// Expected behavior:
/// - `letter` is the object with each in its place, the template as its text.
#[test]
fn a_template_inside_a_value_prints_in_its_place() {
    let letter = json!({
        "copies": 2,
        "to": {"$expr": "input.name"},
        "lines": ["{{ input.parcels[1].id }}{{ input.parcels[0] }}", "Bye"]
    });
    let input = json!({"name": "Ann", "parcels": [{"id": "p1"}, {"id": "p2"}]});
    assert_eq!(
        given(&json!({"letter": letter}), input)["letter"],
        json!({"copies": 2, "to": "Ann", "lines": [r#"p2{"id":"p1"}"#, "Bye"]})
    );
}

/// What a template prints is held to the schema of its position, and to a value's bound, as what an expression gives is: a text that does not pass fails the firing with `config.violated` before any attempt.
///
/// Scenario: runs of `telling` whose `short` is `Dear {{ input.name }}`, started with a name of 7 letters, and of 8; whose `short` is `{{ input.name }}`, started with `Ann`; and whose `note` holds two slots of a text of 524,288 letters.
///
/// Expected behavior:
/// - the text of 12 characters is given;
/// - the one of 13 fails `tell` with `config.violated`, whose `details` say that `/short` is a text of at most 12 characters, and the one that does not open with `Dear ` with `/short` and the pattern;
/// - the two slots fail it with the violation of the whole configuration, which says a value's bound;
/// - no attempt is asked for in any of the three.
#[test]
fn what_a_template_prints_is_held_to_its_position() {
    let dear = json!({"short": "Dear {{ input.name }}"});
    let config = given(&dear, json!({"name": "Annabel"}));
    assert_eq!(config["short"], "Dear Annabel");
    let violated = |with: &Value, input: Value| {
        let stepped = telling(with, input);
        assert!(runs(&stepped).is_empty(), "{:?}", stepped.commands);
        let (error_type, details) = failed_with(&stepped.state, "tell");
        assert_eq!(error_type, EngineErrorType::ConfigViolated.error_type());
        let details = details.unwrap();
        [details["at"].clone(), details["expected"].clone()]
    };
    let long = violated(&dear, json!({"name": "Annabell"}));
    let other = violated(
        &json!({"short": "{{ input.name }}"}),
        json!({"name": "Ann"}),
    );
    let twice = json!({"note": "{{ input.name }}{{ input.name }}"});
    let past = violated(&twice, json!({"name": "a".repeat(524_288)}));
    let bound = "a value of at most 1048576 bytes, written in its canonical form";
    assert_eq!(long, ["/short", "text of at most 12 characters"]);
    assert_eq!(
        other,
        ["/short", "text in which the pattern \"^Dear \" is found"]
    );
    assert_eq!(past, ["", bound]);
}
