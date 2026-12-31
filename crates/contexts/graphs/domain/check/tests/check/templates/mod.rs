// SPDX-License-Identifier: Apache-2.0
//! The checks of a template (document §4; manifest §2): the form that each value takes at a
//! position whose `x-takes` says `template`, what a graph gives of a template, and, in `slots`,
//! what a slot may hold and may read; and what they share: an effect with a field of each kind, and
//! the graph or the findings of a node of it.

mod slots;

use graphs::Name;
use graphs::Rule;
use kinegraph_check::{Formed, Graph, Node, Shape};
use pointer::Pointer;
use serde_json::{Value, json};

use crate::document::{Found, NO_EXPRESSION, changed, checked, effect, form, found, pinged, steps};
use crate::reads::{after_a_start, edge, expr, transform};

/// Returns the graph, or the findings, of a start and the effect `ping` whose field `field` holds
/// `value`. `note` takes a template of 12 characters at most. `letter` takes one too, of any type,
/// and so does each position inside it, `to`, a text, `copies`, a whole number, and an item; but
/// `about` in it takes an expression. `subject` takes an expression, and `code` a literal.
fn telling(field: &str, value: &Value) -> Result<Graph, Vec<Found>> {
    let config = json!({
        "type": "object",
        "additionalProperties": false,
        "properties": {
            "note": {"type": "string", "maxLength": 12, "x-takes": "template"},
            "letter": {
                "x-takes": "template",
                "properties": {
                    "to": {"type": "string"},
                    "copies": {"type": "integer"},
                    "about": {"type": "string", "x-takes": "expression"}
                }
            },
            "subject": {"type": "string", "x-takes": "expression"},
            "code": {"type": "string"}
        }
    });
    pinged(&json!({"with": {field: value}}), &json!({"config": config}))
}

/// Returns the form of the field `field` of the effect `ping` in `graph`.
fn told<'g>(graph: &'g Graph, field: &str) -> &'g Formed {
    let mut fields = effect(graph, "ping").manifested().configuration().iter();
    fields.find(|(name, _)| *name == field).unwrap().1
}

/// A value at a position that takes a template is taken by the form in which it is written: a text
/// with a slot is a template, one with none a literal, and any other value what it is where an
/// expression is taken; and so at each position inside it. At a position that takes an expression
/// or a literal, a text with `{{` is plain text.
///
/// Scenario: `note` holds a text with no slot, one with a slot, longer than the 12 characters that
/// `note` takes, one that is a slot between `$.` and nothing, and an expression. `letter` holds a
/// number, a text with no slot, an object of a template, a literal and an expression, a list of a
/// template, a literal and an expression, an object in which no template stands, and one whose
/// `about`, which takes an expression, holds a text with `{{`. `subject` and `code` hold such a
/// text too.
///
/// Expected behavior:
/// - a text with a slot is the template of its parts, each slot by its path, and a template is held
///   to none of its position's bounds;
/// - an object or a list is given member by member, or item by item, where a template or an
///   expression stands in it, and else it is a literal whole;
/// - the text with `{{` is a literal at `about`, at `subject` and at `code`.
#[test]
fn a_value_at_a_position_that_takes_a_template_is_taken_by_its_form() {
    let slotted = "Hi {{ input.name }}, bye";
    let name = json!({"slot": "input.name"});
    let literal = |value: &Value| json!({"literal": value});
    let table = [
        ("note", json!("Hi"), literal(&json!("Hi"))),
        (
            "note",
            json!(slotted),
            json!({"template": ["Hi ", name, ", bye"]}),
        ),
        (
            "note",
            json!("$.{{input.name}}"),
            json!({"template": ["$.", name]}),
        ),
        (
            "note",
            expr("input.name"),
            json!({"expression": "input.name"}),
        ),
        ("letter", json!(5), literal(&json!(5))),
        ("letter", json!("}} Hi {"), literal(&json!("}} Hi {"))),
        (
            "letter",
            json!({"to": "{{ input.name }}", "copies": 2, "at": expr("now")}),
            json!({"object": [
                ["at", {"expression": "now"}],
                ["copies", literal(&json!(2))],
                ["to", {"template": [name]}],
            ]}),
        ),
        (
            "letter",
            json!(["{{ input.name }}{{ input.of[0] }}", "Hi", expr("now")]),
            json!({"list": [
                {"template": [name, {"slot": "input.of.[0]"}]},
                literal(&json!("Hi")),
                {"expression": "now"},
            ]}),
        ),
        (
            "letter",
            json!({"to": "Ann", "copies": 2}),
            literal(&json!({"to": "Ann", "copies": 2})),
        ),
        (
            "letter",
            json!({"about": slotted}),
            literal(&json!({"about": slotted})),
        ),
        ("subject", json!(slotted), literal(&json!(slotted))),
        ("code", json!(slotted), literal(&json!(slotted))),
    ];
    for (field, value, expected) in table {
        let graph = telling(field, &value).unwrap();
        assert_eq!(form(told(&graph, field)), expected, "{field}: {value}");
    }
}

/// A value at a position that takes a template is refused where it is no value of the document, or
/// a literal that is not what its position holds, as at a position that takes an expression.
///
/// Scenario: `note` holds an object with the key `$expr` that is no expression, a path from a
/// source written as text, and a text of 13 characters with no slot. `letter` holds an object whose
/// `to` is such a path and whose `copies`, which takes a whole number, is a text; and then one whose
/// `to` is a template and whose `copies` is that text.
///
/// Expected behavior:
/// - of `note`, each is refused at it: the first as no expression, the path with the expression
///   meant, and the text by the schema of its position;
/// - of the first `letter`, the path at `to` alone is refused, as at `note`, since a value of which
///   a part is refused is not held to `config`;
/// - of the second, `copies` is refused by the schema of its own position, beside the template.
#[test]
fn a_value_at_a_position_that_takes_a_template_is_refused_as_where_an_expression_is_taken() {
    let note = "/nodes/1/with/note";
    let meant = "A text is never read as an expression, and this one is a path from a source: \
                 write the expression {\"$expr\": \"input.name\"}.";
    let places = |field: &str, value: &Value| -> Vec<(String, Rule)> {
        let findings = telling(field, value).unwrap_err();
        (findings.into_iter())
            .map(|(at, rule, _)| (at, rule))
            .collect()
    };
    assert_eq!(
        telling("note", &json!({"$expr": 5})).unwrap_err(),
        [found(note, Rule::WrongForm, NO_EXPRESSION)]
    );
    assert_eq!(
        telling("note", &json!("$.input.name")).unwrap_err(),
        [found(note, Rule::PathAsText, meant)]
    );
    assert_eq!(
        places("note", &json!("Good evening.")),
        [(note.to_owned(), Rule::DoesNotPass)]
    );
    assert_eq!(
        places("letter", &json!({"to": "$.input.name", "copies": "two"})),
        [("/nodes/1/with/letter/to".to_owned(), Rule::PathAsText)]
    );
    assert_eq!(
        places(
            "letter",
            &json!({"to": "{{ input.name }}", "copies": "two"})
        ),
        [("/nodes/1/with/letter/copies".to_owned(), Rule::DoesNotPass)]
    );
}

/// A text with a slot is plain in each field that takes an expression whatever its kind: a trigger's
/// `input_mapping`, a transform's `value` and the document's output take no template (document §4).
///
/// Scenario: each of the three holds `{{ input.a }}`: the mapping and the transform's value as the
/// whole of the field, and the output at a key of an object.
///
/// Expected behavior:
/// - each is a literal whole, with its braces.
#[test]
fn a_text_with_a_slot_is_plain_in_a_field_that_takes_an_expression_whatever_its_kind() {
    let slotted = json!("{{ input.a }}");
    let output = json!({"told": slotted});
    let said = transform("said", &slotted);
    let document = after_a_start(&[said], &[edge("start", "said")], Some(output.clone()));
    let mapping = json!({"input_mapping": slotted});
    let graph = checked(&changed(document, "/nodes/0/with", Some(mapping))).unwrap();
    let shape = |id: &str| graph.node(&Name(id.to_owned())).map(Node::shape);
    let (Some(Shape::Trigger(start)), Some(Shape::Transform(said))) =
        (shape("start"), shape("said"))
    else {
        panic!("a trigger and a transform");
    };
    let literal = |value: &Value| Some(json!({"literal": value}));
    assert_eq!(
        [
            start.input_mapping().map(form),
            Some(form(said.value())),
            graph.output().map(form)
        ],
        [literal(&slotted), literal(&slotted), literal(&output)]
    );
}

/// A graph gives each template of a value at its position, apart from the value's expressions, its
/// text as written and the path of each slot; and the value written back is the one that the
/// document holds.
///
/// Scenario: `letter` holds an object with a template of two slots, whose white space differs, a
/// list of a template and an expression, and a literal.
///
/// Expected behavior:
/// - the two templates are given at their positions, by the keys, each with its text as written and
///   the paths of its slots in the order in which they stand, and the expression alone among the
///   expressions;
/// - the value written back is the document's.
#[test]
fn a_graph_gives_each_template_of_a_value_at_its_position() {
    let value = json!({
        "of": ["{{ steps.start.output.event }}", expr("now")],
        "copies": 2,
        "to": "{{input.name}} of {{\tinput.of[1].town }}"
    });
    let graph = telling("letter", &value).unwrap();
    let letter = told(&graph, "letter");
    let at: Pointer = "/letter".parse().unwrap();
    let templates: Vec<Value> = (letter.templates(&at))
        .map(|(at, template)| {
            let slots: Vec<String> = template.slots().map(steps).collect();
            json!([at.to_string(), template.text(), slots])
        })
        .collect();
    let start = "steps.start.output.event";
    assert_eq!(
        templates,
        [
            json!(["/letter/of/0", value["of"][0], [start]]),
            json!([
                "/letter/to",
                value["to"],
                ["input.name", "input.of.[1].town"]
            ]),
        ]
    );
    let expressions: Vec<(String, &str)> = (letter.expressions(&at))
        .map(|(at, expression)| (at.to_string(), expression.text()))
        .collect();
    assert_eq!(expressions, [("/letter/of/1".to_owned(), "now")]);
    assert_eq!(letter.written(), value);
}

/// A text with `{{`, where a keyword of the schema that holds its position may give the position one
/// that the walk of `config` does not reach, is refused as what this build does not read, whatever
/// the position that holds it takes, naming the keyword and what to write; and it is judged by what
/// the position takes where it is declared beside the keyword with an `x-takes` of its own, or where
/// no such keyword stands.
///
/// Scenario: `note` holds `{"a": "{{ input.x }}"}`, where an `allOf` may give `a` a schema: with
/// nothing more; where `note` takes an expression; and where it takes a template. In place of the
/// `allOf`, `patternProperties` may give `a` a schema; a `$ref` may, to a schema whose `a` takes a
/// template; and `dependencies` lists keys alone, which gives none. `a` is then declared beside the
/// `$ref` as one that takes a template, and, in a `note` that takes one, beside the `allOf` as one
/// that takes an expression. In Draft 7, `note` is a `$ref`; and `a` is one, declared beside an
/// `allOf`. Beside the `allOf`, `a` holds a text whose slot is never closed, and one with no `{{`.
///
/// Expected behavior:
/// - under `allOf`, whatever `note` takes, under `patternProperties` and under the `$ref`, the text
///   is refused at `a` as not checked, with the keyword and both ways to have it read: `a` declared
///   beside the keyword with an `x-takes` of its own, and its schema written without the keyword;
///   and so is the slot never closed;
/// - in Draft 7, under the `$ref` and where `a` is one, the text is refused by the `$ref`, beside
///   which that draft reads no `x-takes`, with the second way alone;
/// - declared beside the `$ref`, the text is a template, and beside the `allOf` a literal; where
///   `dependencies` lists keys, and where the text holds no `{{`, it is a literal.
#[test]
fn a_text_with_a_slot_where_this_build_does_not_read_x_takes_is_refused_as_such() {
    let slotted = "{{ input.x }}";
    let drafted = |draft: &str, note: Value, text: &str| {
        let config = json!({
            "$schema": draft,
            "type": "object",
            "additionalProperties": false,
            "properties": {"note": note}
        });
        let with = json!({"with": {"note": {"a": text}}});
        pinged(&with, &json!({"config": config})).map(|graph| form(told(&graph, "note")))
    };
    let formed = |note: Value, text: &str| {
        drafted("https://json-schema.org/draft/2020-12/schema", note, text)
    };
    let told_to = |mend: &str, way: &str| {
        let message = format!(
            "This build does not read whether this position takes a template, where {way} may \
             give it a schema, and this text holds \"{{{{\", which opens a slot in one: {mend}"
        );
        Err(vec![found(
            "/nodes/1/with/note/a",
            Rule::NotChecked,
            &message,
        )])
    };
    let refused = |way: &str| {
        let mend = format!(
            "in the kind's manifest, declare the position beside {way} with an \"x-takes\" of its \
             own, or write its schema without {way}."
        );
        told_to(&mend, way)
    };
    let literal = |text: &str| Ok(json!({"literal": {"a": text}}));
    let all = json!([{"properties": {"a": {"x-takes": "template"}}}]);
    let joined = |own: Value| changed(own, "/allOf", Some(all.clone()));
    let patterned = json!({"patternProperties": {"^a": {"x-takes": "template"}}});
    let keys = json!({"properties": {"a": {}}, "dependencies": {"b": ["a"]}});
    let all_of = "\"allOf\"";
    assert_eq!(formed(joined(json!({})), slotted), refused(all_of));
    for note in ["expression", "template"] {
        let note = joined(json!({"x-takes": note}));
        assert_eq!(formed(note, slotted), refused(all_of));
    }
    assert_eq!(formed(joined(json!({})), "{{ input.x"), refused(all_of));
    assert_eq!(formed(patterned, slotted), refused("\"patternProperties\""));
    let takes = |word: &str| json!({"a": {"x-takes": word}});
    let inner = json!({"$ref": "#/properties/note/$defs/n", "$defs": {"n": {"properties": takes("template")}}});
    assert_eq!(formed(inner.clone(), slotted), refused("\"$ref\""));
    let declared = changed(inner, "/properties", Some(takes("template")));
    let template = json!({"object": [["a", {"template": [{"slot": "input.x"}]}]]});
    assert_eq!(formed(declared, slotted), Ok(template));
    let plain = joined(json!({"x-takes": "template", "properties": takes("expression")}));
    assert_eq!(formed(plain, slotted), literal(slotted));
    let to = "#/properties/note/definitions/n";
    let referred = json!({"$ref": to, "definitions": {"n": {}}});
    let own = joined(json!({"properties": {"a": {"$ref": to}}, "definitions": {"n": {}}}));
    let without =
        "write the position's schema in the kind's manifest without a \"$ref\" in Draft 7.";
    for note in [referred, own] {
        assert_eq!(
            drafted("http://json-schema.org/draft-07/schema#", note, slotted),
            told_to(without, "a \"$ref\" in Draft 7")
        );
    }
    assert_eq!(formed(keys, slotted), literal(slotted));
    assert_eq!(formed(joined(json!({})), "}} x"), literal("}} x"));
}
