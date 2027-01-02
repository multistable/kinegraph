// SPDX-License-Identifier: Apache-2.0
//! Each keyword by which the schema at a position may give a position inside it a schema that the
//! walk of `config` does not come to (manifest §2, types §2.1): a member of an object by some, an
//! item of a list by others, and by a few of each in the 2020-12 draft alone.

use graphs::Rule;
use serde_json::{Value, json};

use crate::document::{Found, effect, form, found, pinged};

/// The 2020-12 draft, as a schema's root names it.
const LATEST: &str = "https://json-schema.org/draft/2020-12/schema";

/// Draft 7, as a schema's root names it.
const DRAFT_7: &str = "http://json-schema.org/draft-07/schema#";

/// A position inside one of a node's configuration.
#[derive(Clone, Copy, Debug)]
enum Inside {
    /// The member `a` of an object.
    Member,
    /// The first item of a list.
    Item,
}

impl Inside {
    /// Returns where the position stands in the document.
    const fn at(self) -> &'static str {
        match self {
            Self::Member => "/nodes/1/with/note/a",
            Self::Item => "/nodes/1/with/note/0",
        }
    }

    /// Returns the object or the list that holds `value` at the position.
    fn holding(self, value: &Value) -> Value {
        match self {
            Self::Member => json!({"a": value}),
            Self::Item => json!([value]),
        }
    }

    /// Returns each keyword that may give the position a schema in either draft, with a value of it.
    fn ways(self) -> Vec<(&'static str, Value)> {
        let mut ways = vec![
            ("$ref", json!("#")),
            ("allOf", json!([{}])),
            ("anyOf", json!([{}, {"type": "null"}])),
            ("oneOf", json!([{}])),
            ("if", json!({})),
            ("then", json!({})),
            ("else", json!({})),
        ];
        ways.extend(match self {
            Self::Member => vec![
                ("patternProperties", json!({"^a": {}})),
                ("dependencies", json!({"b": {}})),
            ],
            Self::Item => vec![("contains", json!({}))],
        });
        ways
    }

    /// Returns each keyword that may give the position a schema in the 2020-12 draft alone, with a
    /// value of it.
    fn latest_ways(self) -> Vec<(&'static str, Value)> {
        let own = match self {
            Self::Member => vec![
                ("dependentSchemas", json!({"b": {}})),
                ("unevaluatedProperties", json!({})),
            ],
            Self::Item => vec![("unevaluatedItems", json!({}))],
        };
        [vec![("$dynamicRef", json!("#"))], own].concat()
    }
}

/// Returns the form of the field `note`, which holds `value` at the position `inside` it, of a node
/// whose kind's `config`, of `draft`, gives `note` the one keyword `way`; or the node's findings.
fn noted(
    draft: &str,
    (keyword, given): &(&str, Value),
    inside: Inside,
    value: &Value,
) -> Result<Value, Vec<Found>> {
    let config = json!({
        "$schema": draft,
        "type": "object",
        "additionalProperties": false,
        "properties": {"note": {*keyword: given}}
    });
    let node = json!({"with": {"note": inside.holding(value)}});
    pinged(&node, &json!({"config": config})).map(|graph| {
        let fields = effect(&graph, "ping").manifested().configuration();
        form(&fields["note"])
    })
}

/// An expression at a position that takes a literal is refused as what this build does not read
/// beside each keyword that may give the position a schema, and in Draft 7 as a position that takes
/// none beside one that the draft does not name.
///
/// Scenario: `note`, with no `x-takes`, holds an expression as a member, and then as an item. Its
/// schema holds, one at a time, each keyword that may give that position a schema in the 2020-12
/// draft; and then, in Draft 7, each of those that the 2020-12 draft alone has.
///
/// Expected behavior:
/// - in the 2020-12 draft each is refused at the expression, as not checked, and names its keyword;
/// - in Draft 7 each is refused there as a position that takes no expression.
#[test]
fn an_expression_beside_each_keyword_that_may_give_its_position_a_schema_is_not_checked() {
    let expression = json!({"$expr": "input.x"});
    let takes_none = "This position takes no expression, as the kind's manifest leaves it without \
                      \"x-takes\", and this value is one: write a literal.";
    for inside in [Inside::Member, Inside::Item] {
        for way in [inside.ways(), inside.latest_ways()].concat() {
            let unread = format!(
                "This build does not read whether this position takes an expression, where \"{}\" \
                 may give it a schema, and this value is one.",
                way.0
            );
            assert_eq!(
                noted(LATEST, &way, inside, &expression),
                Err(vec![found(inside.at(), Rule::NotChecked, &unread)]),
                "{inside:?} {way:?}"
            );
        }
        for way in inside.latest_ways() {
            assert_eq!(
                noted(DRAFT_7, &way, inside, &expression),
                Err(vec![found(
                    inside.at(),
                    Rule::ExpressionNotTaken,
                    takes_none
                )]),
                "{inside:?} {way:?}"
            );
        }
    }
}

/// A text with a slot is refused as what this build does not read beside each keyword that may give
/// its position a schema, and in Draft 7 is plain text beside one that the draft does not name.
///
/// Scenario: `note`, with no `x-takes`, holds `{{ input.x }}` as a member, and then as an item. Its
/// schema holds, one at a time, each keyword that may give that position a schema in the 2020-12
/// draft; and then, in Draft 7, each of those that the 2020-12 draft alone has.
///
/// Expected behavior:
/// - in the 2020-12 draft each is refused at the text, as not checked, and names its keyword;
/// - in Draft 7 each is the literal that was written.
#[test]
fn a_text_with_a_slot_beside_each_keyword_that_may_give_its_position_a_schema_is_not_checked() {
    let slotted = json!("{{ input.x }}");
    for inside in [Inside::Member, Inside::Item] {
        for way in [inside.ways(), inside.latest_ways()].concat() {
            let keyword = format!("\"{}\"", way.0);
            let unread = format!(
                "This build does not read whether this position takes a template, where {keyword} \
                 may give it a schema, and this text holds \"{{{{\", which opens a slot in one: in \
                 the kind's manifest, declare the position beside {keyword} with an \"x-takes\" of \
                 its own, or write its schema without {keyword}."
            );
            assert_eq!(
                noted(LATEST, &way, inside, &slotted),
                Err(vec![found(inside.at(), Rule::NotChecked, &unread)]),
                "{inside:?} {way:?}"
            );
        }
        for way in inside.latest_ways() {
            assert_eq!(
                noted(DRAFT_7, &way, inside, &slotted),
                Ok(json!({"literal": inside.holding(&slotted)})),
                "{inside:?} {way:?}"
            );
        }
    }
}
