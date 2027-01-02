// SPDX-License-Identifier: Apache-2.0
//! Where an `x-takes` stands in a kind's `config` (manifest §2, §7, 4): one that this build does not
//! read is refused where it stands, what only looks like one is none, and one in another schema of
//! the manifest says nothing.

use graphs::Rule;
use serde_json::{Value, json};

use super::{checked, lock_file, pack, refused};
use crate::document::{Found, changed, found};

/// The place of the field `to` of the effect's configuration.
const TO: &str = "/kinds/0/config/properties/to";

/// The 2020-12 draft, as a schema's root names it.
const LATEST: &str = "https://json-schema.org/draft/2020-12/schema";

/// Draft 7, as a schema's root names it.
const DRAFT_7: &str = "http://json-schema.org/draft-07/schema#";

/// What a finding asks of the position of a template or of a secret.
const TYPED: &str = "a \"type\" of its own that text fits, as [\"string\", \"null\"], and none of \
                     \"$ref\", \"$dynamicRef\", \"anyOf\" and \"oneOf\" beside it";

/// Returns the lock file whose effect's `config`, which names `draft`, declares the field `to` as
/// `to`.
fn declared(draft: &str, to: &Value) -> Value {
    let drafted = changed(lock_file(), "/kinds/0/config/$schema", Some(json!(draft)));
    changed(drafted, TO, Some(to.clone()))
}

/// Returns the finding of an `x-takes` of the schema at `at`, beneath `way`, which the walk of
/// `config` does not come by, where it says neither `template` nor `secret`.
fn beneath(at: &str, way: &str) -> Found {
    let message = format!(
        "This build does not read an \"x-takes\" beneath {way}: say it at the field of \"config\" \
         that holds this position, where it covers each one inside, or declare this position \
         itself by \"properties\", \"additionalProperties\" or \"items\" from the root of \
         \"config\", and say it there."
    );
    found(&format!("{at}/x-takes"), Rule::NotChecked, &message)
}

/// Returns the finding of an `x-takes` of the schema at `at`, beneath `way`, which the walk of
/// `config` does not come by, where it says `template` or `secret`.
fn text_beneath(at: &str, way: &str) -> Found {
    let message = format!(
        "This build does not read an \"x-takes\" beneath {way}: declare this position itself by \
         \"properties\", \"additionalProperties\" or \"items\" from the root of \"config\", with \
         {TYPED}, and say it there."
    );
    found(&format!("{at}/x-takes"), Rule::NotChecked, &message)
}

/// Returns the finding of an `x-takes` that says `template` or `secret`, of the schema at `at` in
/// an `additionalProperties` beside `patternProperties`.
fn text_beside_patterns(at: &str) -> Found {
    let message = format!(
        "This build does not read an \"x-takes\" beneath \"additionalProperties\" beside \
         \"patternProperties\": declare the member by its name in \"properties\", or write the \
         object without \"patternProperties\", give this position {TYPED}, and say it there."
    );
    found(&format!("{at}/x-takes"), Rule::NotChecked, &message)
}

/// An `x-takes` at a position that the walk of `config` does not come to is refused once, where it
/// stands, as what this build does not read, by the keyword that the walk does not come by and with
/// where to declare the position, whatever the `x-takes` says.
///
/// Scenario: the field `to` holds a schema that says `x-takes: template` beneath each keyword by
/// which the walk does not come, in the 2020-12 draft and in Draft 7, a keyword that no draft names
/// among them; beneath `additionalProperties` beside `patternProperties`; two levels beneath an
/// `allOf`; in two branches of an `anyOf`; where its type is an integer, which takes no template;
/// and where it is `bogus`, which is none of the three words. Then it stands in a list of `items`,
/// which Draft 7 alone takes, and beneath `properties` there, where `config` names the 2020-12
/// draft, and where it names none.
///
/// Expected behavior:
/// - each is refused with one finding for each `x-takes`, at it, which names the first keyword by
///   which the walk does not come, and no other finding;
/// - each in the list has no finding of its own: the one finding is at the list, which the draft's
///   own schema refuses.
#[test]
fn an_x_takes_that_the_walk_of_config_does_not_come_to_is_refused_where_it_stands() {
    let marked = || json!({"x-takes": "template"});
    let both = [
        ("allOf", json!([marked()]), "/0"),
        ("anyOf", json!([marked()]), "/0"),
        ("oneOf", json!([marked()]), "/0"),
        ("not", marked(), ""),
        ("if", marked(), ""),
        ("then", marked(), ""),
        ("else", marked(), ""),
        ("contains", marked(), ""),
        ("propertyNames", marked(), ""),
        ("patternProperties", json!({"^a": marked()}), "/^a"),
        ("dependencies", json!({"a": marked()}), "/a"),
        ("x-ours", json!({"a": [marked()]}), "/a/0"),
    ];
    let latest = [
        ("$defs", json!({"Address": marked()}), "/Address"),
        ("dependentSchemas", json!({"a": marked()}), "/a"),
        ("unevaluatedProperties", marked(), ""),
        ("unevaluatedItems", marked(), ""),
        ("additionalItems", marked(), ""),
        ("contentSchema", marked(), ""),
    ];
    let seventh = [
        ("definitions", json!({"Address": marked()}), "/Address"),
        ("prefixItems", json!([marked()]), "/0"),
        ("additionalItems", marked(), ""),
    ];
    let drafts = [
        (LATEST, both.iter().chain(&latest)),
        (DRAFT_7, both.iter().chain(&seventh)),
    ];
    for (draft, cases) in drafts {
        for (keyword, holds, inside) in cases {
            let to = json!({*keyword: holds});
            let way = json!(keyword).to_string();
            assert_eq!(
                refused(&declared(draft, &to)),
                [text_beneath(&format!("{TO}/{keyword}{inside}"), &way)],
                "{draft} {to}"
            );
        }
    }

    let loose = json!({"patternProperties": {}, "additionalProperties": marked()});
    assert_eq!(
        refused(&declared(LATEST, &loose)),
        [text_beside_patterns(&format!("{TO}/additionalProperties"))]
    );
    let deep = json!({"items": {"allOf": [{"properties": {"a": {"items": marked()}}}]}});
    assert_eq!(
        refused(&declared(LATEST, &deep)),
        [text_beneath(
            &format!("{TO}/items/allOf/0/properties/a/items"),
            "\"allOf\""
        )]
    );
    let branches = json!({"anyOf": [
        {"type": "integer", "x-takes": "template"},
        {"type": "string", "x-takes": "bogus"}
    ]});
    let way = "\"anyOf\"";
    assert_eq!(
        refused(&declared(LATEST, &branches)),
        [
            text_beneath(&format!("{TO}/anyOf/0"), way),
            beneath(&format!("{TO}/anyOf/1"), way)
        ]
    );
    let listed = json!({"items": [marked(), {"properties": {"a": marked()}}]});
    let message =
        "\"config\" is a schema of its draft, and the draft's own schema refuses it here.";
    let unread = [found(&format!("{TO}/items"), Rule::SchemaUnread, message)];
    assert_eq!(refused(&declared(LATEST, &listed)), unread);
    assert_eq!(refused(&changed(lock_file(), TO, Some(listed))), unread);
}

/// The kind of a model within a model, whose field's mark stands in a definition, is refused where
/// the mark stands, and is taken once the position is declared where the walk comes.
///
/// Scenario: `to` is a `$ref` to the definition `Address` of `config`, whose `city` says `x-takes:
/// expression`. In place of that mark, `to` says it; and then `to` declares `city` beside the
/// `$ref`, with the mark.
///
/// Expected behavior:
/// - the first is refused with one finding, at the mark in the definition, which names `$defs`;
/// - each of the two others is taken.
#[test]
fn a_mark_in_a_definition_is_refused_and_taken_where_the_field_says_it() {
    let referring = |beside: Value, city: Value| {
        let to = changed(beside, "/$ref", Some(json!("#/$defs/Address")));
        let defined = json!({"Address": {"type": "object", "properties": {"city": city}}});
        changed(
            declared(LATEST, &to),
            "/kinds/0/config/$defs",
            Some(defined),
        )
    };
    let marked = json!({"type": "string", "x-takes": "expression"});
    let plain = json!({"type": "string"});
    let city = "/kinds/0/config/$defs/Address/properties/city";
    assert_eq!(
        refused(&referring(json!({}), marked.clone())),
        [beneath(city, "\"$defs\"")]
    );
    for beside in [
        json!({"x-takes": "expression"}),
        json!({"properties": {"city": marked}}),
    ] {
        let taken = checked(&referring(beside.clone(), plain.clone()));
        assert!(taken.is_ok(), "{beside}: {taken:?}");
    }
}

/// A `template` and a `secret` that the walk does not come to are each refused with a way that the
/// check takes, since the field that holds the position may not say what a text alone takes.
///
/// Scenario: `to` is text or null by an `anyOf`, and by a `oneOf`, whose text says `x-takes`; it is
/// an object of the definition `Address`, whose `city` says it; and it is a list of them. Then each
/// does what its finding says: `to` has the `type` `["string", "null"]` and the mark; it declares
/// `city` as that, beside the `$ref` and with none; and its items declare it. Then `to` has
/// `patternProperties`, and the mark stands in the `additionalProperties` beside it, itself and one
/// level deeper, and each is mended in the two ways that its finding gives. Last, in Draft 7, `city`
/// is declared beside the `$ref`, and then with none. The mark says `template`, and then `secret`.
///
/// Expected behavior:
/// - each of the first four is refused with one finding, at the mark, which says to declare the
///   position with a `type` of its own;
/// - each beside `patternProperties` is refused so too, and is told to declare the member by its
///   name, or to write the object without `patternProperties`;
/// - in Draft 7 the one beside the `$ref` is refused so too, and is told to write the schema without
///   the `$ref`;
/// - each that does what its finding says is taken.
#[test]
fn an_unread_template_or_secret_is_refused_with_a_way_that_is_taken() {
    let referred = || json!({"$ref": "#/$defs/Address"});
    for says in ["template", "secret"] {
        let marked = json!({"type": "string", "x-takes": says});
        let declared_with = |draft: &str, to: &Value, city: &Value| {
            let defined = json!({"Address": {"type": "object", "properties": {"city": city}}});
            let defs = "/kinds/0/config/$defs";
            changed(declared(draft, to), defs, Some(defined))
        };
        for either in ["anyOf", "oneOf"] {
            let to = json!({either: [marked, {"type": "null"}]});
            let way = text_beneath(&format!("{TO}/{either}/0"), &format!("\"{either}\""));
            assert_eq!(refused(&declared(LATEST, &to)), [way], "{says}");
        }
        let city = "/kinds/0/config/$defs/Address/properties/city";
        for to in [referred(), json!({"type": "array", "items": referred()})] {
            let refused = refused(&declared_with(LATEST, &to, &marked));
            assert_eq!(refused, [text_beneath(city, "\"$defs\"")], "{says} {to}");
        }
        let message = format!(
            "This build does not read an \"x-takes\" beside a \"$ref\" in Draft 7, which reads no \
             keyword there: write the schema without the \"$ref\", give this position {TYPED}, and \
             say it there."
        );
        let text = json!({"type": ["string", "null"], "x-takes": says});
        let held = json!({"properties": {"city": text}});
        for (member, inside) in [(&text, ""), (&held, "/properties/city")] {
            let patterns = json!({"^a": {"type": "integer"}});
            let loose = json!({"patternProperties": patterns, "additionalProperties": member});
            let at = format!("{TO}/additionalProperties{inside}");
            assert_eq!(
                refused(&declared(LATEST, &loose)),
                [text_beside_patterns(&at)],
                "{loose}"
            );
            for to in [
                json!({"patternProperties": patterns, "properties": {"note": member}}),
                json!({"additionalProperties": member}),
            ] {
                let taken = checked(&declared(LATEST, &to));
                assert!(taken.is_ok(), "{to}: {taken:?}");
            }
        }
        let beside = changed(held.clone(), "/$ref", Some(json!("#/$defs/Address")));
        let at = format!("{TO}/properties/city/x-takes");
        let plain = json!({"type": "string"});
        assert_eq!(
            refused(&declared_with(DRAFT_7, &beside, &plain)),
            [found(&at, Rule::NotChecked, &message)]
        );
        for (draft, to) in [
            (LATEST, text.clone()),
            (LATEST, beside),
            (LATEST, held.clone()),
            (LATEST, json!({"type": "array", "items": held})),
            (DRAFT_7, held),
            (DRAFT_7, text),
        ] {
            let taken = checked(&declared_with(draft, &to, &plain));
            assert!(taken.is_ok(), "{draft} {to}: {taken:?}");
        }
    }
}

/// In Draft 7, which reads no keyword beside a `$ref`, an `x-takes` there is refused where it
/// stands, and so is one of a position that is declared there.
///
/// Scenario: in Draft 7, `to` is a `$ref` beside an `x-takes`, and then beside `properties` whose
/// `a` says `x-takes`.
///
/// Expected behavior:
/// - each is refused with one finding, at the `x-takes`, which says to write the schema without the
///   `$ref`.
#[test]
fn an_x_takes_beside_a_ref_in_draft_7_is_refused() {
    let message = "This build does not read an \"x-takes\" beside a \"$ref\" in Draft 7, which \
                   reads no keyword there: write the schema without the \"$ref\", and say there \
                   what the position takes.";
    for (beside, at) in [
        (json!({"x-takes": "expression"}), ""),
        (
            json!({"properties": {"a": {"x-takes": "expression"}}}),
            "/properties/a",
        ),
    ] {
        let to = changed(beside, "/$ref", Some(json!("#")));
        assert_eq!(
            refused(&declared(DRAFT_7, &to)),
            [found(
                &format!("{TO}{at}/x-takes"),
                Rule::NotChecked,
                message
            )],
            "{to}"
        );
    }
}

/// An `x-takes` at each position that the walk of `config` comes to is taken, and so is what is
/// named `x-takes` and is none: a property, a member of a value, and the keyword in the schema of a
/// port or of a message, where it says nothing.
///
/// Scenario: `to` says `x-takes: template` itself, beneath `properties`, `additionalProperties`,
/// `items` and, in the 2020-12 draft, `prefixItems` and, in Draft 7, a list of `items` and
/// `additionalItems`, one inside another; beneath `properties` beside an `allOf`; `to` declares a
/// property named `x-takes`, there and in a definition, and `dependentRequired` names it; and
/// `const`, `enum`, `default` and `examples` each hold an object with the member `x-takes`. Then the
/// keyword stands in the schema of an effect's port, and, beneath an `anyOf`, in that of a mounted
/// process's message.
///
/// Expected behavior:
/// - each is taken.
#[test]
fn an_x_takes_that_is_read_and_what_is_none_are_taken() {
    let marked = || json!({"x-takes": "template"});
    let named = || json!({"properties": {"x-takes": {"type": "string"}}});
    let value = || json!({"x-takes": "template"});
    let both = [
        marked(),
        json!({"properties": {"a": {"additionalProperties": {"items": marked()}}}}),
        json!({"properties": {"a": marked()}, "allOf": [{"properties": {"a": {}}}]}),
        named(),
        json!({"const": value()}),
        json!({"enum": [value()]}),
        json!({"default": value()}),
        json!({"examples": [value()]}),
    ];
    let latest = [
        json!({"prefixItems": [{}, marked()], "items": marked()}),
        json!({"$defs": {"Address": named()}}),
        json!({"dependentRequired": {"x-takes": ["a"]}}),
    ];
    let seventh = [
        json!({"items": [{}, marked()], "additionalItems": marked()}),
        json!({"definitions": {"Address": named()}}),
    ];
    let drafts = [
        (LATEST, both.iter().chain(&latest)),
        (DRAFT_7, both.iter().chain(&seventh)),
    ];
    for (draft, cases) in drafts {
        for to in cases {
            let taken = checked(&declared(draft, to));
            assert!(taken.is_ok(), "{draft} {to}: {taken:?}");
        }
    }
    let port = "/kinds/0/ports/main/schema/properties/refund_id/x-takes";
    let taken = checked(&changed(lock_file(), port, Some(json!("expression"))));
    assert!(taken.is_ok(), "{port}: {taken:?}");
    let by = "/messages/hurry/properties/by";
    let message = changed(pack(), by, Some(json!({"anyOf": [marked()]})));
    let taken = checked(&json!({"lock": 1, "kinds": [message]}));
    assert!(taken.is_ok(), "{by}: {taken:?}");
}
