// SPDX-License-Identifier: Apache-2.0
//! An effect's `config`, the schema of its port `main` and each failure's `details`, each read by
//! the one validator: each case that it does not read, and each reference that leads outside
//! the schema, is refused in a sentence of ours.

use graphs::Rule;
use serde_json::{Value, json};

use super::{lock_file, refused_with, taken_with};
use crate::document::{changed, found};

/// The place of the effect's configuration.
const CONFIG: &str = "/kinds/0/config";

/// `config` is read by the validator, and each case that it does not read is told where it
/// stands; a reference leads to a position of `config` alone.
///
/// Scenario: in the page's effect's `config`, a field's `$ref` names another document, and then the
/// 2020-12 draft's own schema, and so does a field's `$dynamicRef`; one names a pointer that leads
/// nowhere; the root's `$schema` names Draft 4; a field states `$schema`, and then `$id`; a
/// `pattern` looks ahead, and then is `\w{50000}`, which has no look-around and is larger than the
/// crate builds; a `minimum` is text; and a `$ref` names the document that the root's `$id` names,
/// and then a pointer from `#`; then, in Draft 7, a root whose `$id` ends in `#` has a `$ref` that
/// names it with no `#` of its own before the pointer; and a root whose `$id` stands in a folder
/// has a `$ref` relative to it.
///
/// Expected behavior:
/// - each is refused with one finding, at the keyword, or at `config` where the validator does
///   not say where the reference stands;
/// - the last four are taken: a reference resolves against the root's base before it is called
///   another document's.
#[test]
fn config_is_read_by_the_validator_and_each_case_it_does_not_read_is_told() {
    let schema_unread = |at: &str, message: &str| found(at, Rule::SchemaUnread, message);
    let cents = format!("{CONFIG}/properties/cents");
    for keyword in ["$ref", "$dynamicRef"] {
        let outside = format!(
            "{} leads to a position of \"config\" alone, and this one names another document.",
            json!(keyword)
        );
        for document in [
            "other.json#/a",
            "https://json-schema.org/draft/2020-12/schema",
        ] {
            let place = format!("{cents}/{keyword}");
            let expected = [schema_unread(&place, &outside)];
            let refused = refused_with(&place, Some(json!(document)));
            assert_eq!(refused, expected, "{keyword} {document}");
        }
    }
    let nowhere = "A \"$ref\" or a \"$dynamicRef\" in \"config\" leads nowhere inside it, and \
                   nothing is fetched.";
    let refused = refused_with(&format!("{cents}/$ref"), Some(json!("#/$defs/none")));
    assert_eq!(refused, [schema_unread(CONFIG, nowhere)]);
    let draft = "This build reads a schema in the 2020-12 draft or in Draft 7, and this \
                 \"$schema\" names another.";
    let draft_4 = json!("http://json-schema.org/draft-04/schema#");
    let named_at = format!("{CONFIG}/$schema");
    let refused = refused_with(&named_at, Some(draft_4));
    assert_eq!(refused, [schema_unread(&named_at, draft)]);
    let below =
        "Only the root of \"config\" names its draft, and this \"$schema\" stands below it.";
    let named = json!("https://json-schema.org/draft/2020-12/schema");
    let refused = refused_with(&format!("{cents}/$schema"), Some(named));
    assert_eq!(refused, [schema_unread(&format!("{cents}/$schema"), below)]);
    let embedded = "Only the root of \"config\" states \"$id\", and this one stands below it.";
    let refused = refused_with(&format!("{cents}/$id"), Some(json!("https://shop.test/c")));
    assert_eq!(refused, [schema_unread(&format!("{cents}/$id"), embedded)]);
    let pattern = "A pattern is a regular expression that Rust's \"regex\" crate builds, which \
                   has no look-around and no back-reference and is within the size that the crate \
                   builds, and the crate does not build this one.";
    let order = format!("{CONFIG}/properties/order_id/pattern");
    let refused = refused_with(&order, Some(json!("(?=a)")));
    assert_eq!(refused, [schema_unread(&order, pattern)]);
    let refused = refused_with(&order, Some(json!("\\w{50000}")));
    assert_eq!(refused, [schema_unread(&order, pattern)]);
    let schema = "\"config\" is a schema of its draft, and the draft's own schema refuses it here.";
    let minimum = format!("{cents}/minimum");
    let refused = refused_with(&minimum, Some(json!("one")));
    assert_eq!(refused, [schema_unread(&minimum, schema)]);
    let root = json!({
        "$id": "https://shop.test/refund.json",
        "type": "object",
        "properties": {
            "order_id": {"$ref": "https://shop.test/refund.json#/$defs/id", "x-takes": "expression"},
            "cents": {"$ref": "#/$defs/cents", "x-takes": "expression"}
        },
        "$defs": {"id": {"type": "string"}, "cents": {"type": "integer"}},
        "required": ["order_id", "cents"],
        "additionalProperties": false
    });
    assert!(taken_with(CONFIG, Some(root)));
    let trailing = json!({
        "$schema": "http://json-schema.org/draft-07/schema#",
        "$id": "https://shop.test/c.json#",
        "type": "object",
        "properties": {
            "order_id": {"type": "string"},
            "cents": {"$ref": "https://shop.test/c.json#/definitions/n"}
        },
        "definitions": {"n": {"type": "integer"}},
        "additionalProperties": false
    });
    assert!(taken_with(CONFIG, Some(trailing)));
    let relative = json!({
        "$id": "https://shop.test/a/c.json",
        "type": "object",
        "properties": {"order_id": {"type": "string"}, "cents": {"$ref": "c.json#/$defs/n"}},
        "$defs": {"n": {"type": "integer"}},
        "additionalProperties": false
    });
    assert!(taken_with(CONFIG, Some(relative)));
}

/// A root's `$id` that is no URI reference is told as such, and one that is, which the draft's
/// own schema refuses, as no schema of its draft.
///
/// Scenario: the root of the page's effect's `config` states an `$id` of 5, of `a b`, and of
/// `https://shop.test/c.json#frag`, a URI with a fragment, which the 2020-12 draft's own schema
/// refuses.
///
/// Expected behavior:
/// - each is refused with one finding, at `$id`: the first two as no URI reference, the third as
///   no schema of its draft.
#[test]
fn a_root_s_id_is_told_as_no_uri_reference_or_as_refused_by_its_draft() {
    let at = format!("{CONFIG}/$id");
    let id = "The root's \"$id\" is a URI reference, and this one is not.";
    for not_one in [json!(5), json!("a b")] {
        assert_eq!(
            refused_with(&at, Some(not_one)),
            [found(&at, Rule::SchemaUnread, id)]
        );
    }
    let schema = "\"config\" is a schema of its draft, and the draft's own schema refuses it here.";
    let fragment = json!("https://shop.test/c.json#frag");
    assert_eq!(
        refused_with(&at, Some(fragment)),
        [found(&at, Rule::SchemaUnread, schema)]
    );
}

/// The schema of `main` is read by the validator once, as `config` is, and each case that it
/// does not read is told in the sentence of `config`'s, naming that schema; where it is not
/// read, no example's `output` is held, and its own finding stands alone.
///
/// Scenario: the page's effect's `main` gives `refund_id` a pattern that looks ahead, a `$ref`
/// that leads nowhere, one that names another document, or a `type` of 5; or names Draft 4 in
/// its `$schema`; each time with an example's `output` that it would refuse.
///
/// Expected behavior:
/// - each is refused with one finding, at the keyword, or at the schema where the validator
///   does not say where the reference stands, and none of the `output`.
#[test]
fn the_schema_of_main_is_read_by_the_validator_and_each_case_it_does_not_read_is_told() {
    let schema = "/kinds/0/ports/main/schema";
    let refund_id = format!("{schema}/properties/refund_id");
    let refused = |at: &str, value: Value| {
        let lock_file = changed(lock_file(), at, Some(value));
        let lock_file = changed(lock_file, "/kinds/0/examples/0/output", Some(json!({})));
        super::refused(&lock_file)
    };
    let pattern = "A pattern is a regular expression that Rust's \"regex\" crate builds, which \
                   has no look-around and no back-reference and is within the size that the crate \
                   builds, and the crate does not build this one.";
    let ahead = json!({"type": "string", "pattern": "(?=r)"});
    let at = format!("{refund_id}/pattern");
    assert_eq!(
        refused(&refund_id, ahead),
        [found(&at, Rule::SchemaUnread, pattern)]
    );
    let nowhere = "A \"$ref\" or a \"$dynamicRef\" in the schema of \"main\" leads nowhere inside \
                   it, and nothing is fetched.";
    let none = json!({"$ref": "#/$defs/none"});
    assert_eq!(
        refused(&refund_id, none),
        [found(schema, Rule::SchemaUnread, nowhere)]
    );
    let another = "\"$ref\" leads to a position of the schema of \"main\" alone, and this one \
                   names another document.";
    let outside = json!({"$ref": "https://other.test/refund.json"});
    let at = format!("{refund_id}/$ref");
    assert_eq!(
        refused(&refund_id, outside),
        [found(&at, Rule::SchemaUnread, another)]
    );
    let draft = "The schema of \"main\" is a schema of its draft, and the draft's own schema \
                 refuses it here.";
    let at = format!("{refund_id}/type");
    assert_eq!(
        refused(&refund_id, json!({"type": 5})),
        [found(&at, Rule::SchemaUnread, draft)]
    );
    let four = "This build reads a schema in the 2020-12 draft or in Draft 7, and this \
                \"$schema\" names another.";
    let named = json!("http://json-schema.org/draft-04/schema#");
    let at = format!("{schema}/$schema");
    assert_eq!(refused(&at, named), [found(&at, Rule::SchemaUnread, four)]);
}

/// The `details` of each failure that a kind states are read by the validator, once, as `config`
/// is, and what it does not read is told in the sentence of `config`'s, naming the failure.
///
/// Scenario: the page's effect's failure `shop.busy` gives its details a property `reason` with
/// a pattern that looks ahead, a `type` of 5, a `$ref` that leads nowhere, or one that names
/// another document; or names Draft 4 in its `$schema`; or are of a text, with a pattern that
/// looks ahead; then, in a lock file that is taken, a `$ref` into its own `$defs`.
///
/// Expected behavior:
/// - each is refused with one finding, at the keyword, or at the details where the validator
///   does not say where the reference stands;
/// - details of a text are told as no object's alone: where a finding stands in them, they are
///   not read;
/// - a `$ref` into the details' own `$defs` is taken.
#[test]
fn the_details_of_a_failure_are_read_by_the_validator_and_each_case_it_does_not_read_is_told() {
    let details = "/kinds/0/failures/shop.busy/details";
    let reason = format!("{details}/properties/reason");
    let with_reason = |schema: Value| json!({"type": "object", "properties": {"reason": schema}, "$defs": {"n": {"type": "string"}}});
    let refused = |schema| refused_with(details, Some(with_reason(schema)));
    let pattern = "A pattern is a regular expression that Rust's \"regex\" crate builds, which \
                   has no look-around and no back-reference and is within the size that the crate \
                   builds, and the crate does not build this one.";
    let ahead = json!({"type": "string", "pattern": "(?=r)"});
    assert_eq!(
        refused(ahead),
        [found(
            &format!("{reason}/pattern"),
            Rule::SchemaUnread,
            pattern
        )]
    );
    let draft = "The \"details\" of \"shop.busy\" is a schema of its draft, and the draft's own \
                 schema refuses it here.";
    assert_eq!(
        refused(json!({"type": 5})),
        [found(&format!("{reason}/type"), Rule::SchemaUnread, draft)]
    );
    let nowhere = "A \"$ref\" or a \"$dynamicRef\" in the \"details\" of \"shop.busy\" leads \
                   nowhere inside it, and nothing is fetched.";
    assert_eq!(
        refused(json!({"$ref": "#/$defs/none"})),
        [found(details, Rule::SchemaUnread, nowhere)]
    );
    let another = "\"$ref\" leads to a position of the \"details\" of \"shop.busy\" alone, and \
                   this one names another document.";
    let outside = json!({"$ref": "https://other.test/reason.json"});
    assert_eq!(
        refused(outside),
        [found(
            &format!("{reason}/$ref"),
            Rule::SchemaUnread,
            another
        )]
    );
    let four = "This build reads a schema in the 2020-12 draft or in Draft 7, and this \
                \"$schema\" names another.";
    let named = json!({"$schema": "http://json-schema.org/draft-04/schema#", "type": "object"});
    let at = format!("{details}/$schema");
    assert_eq!(
        refused_with(details, Some(named)),
        [found(&at, Rule::SchemaUnread, four)]
    );
    let text = json!({"type": "string", "pattern": "(?=r)"});
    let no_object = "An error's details are an object, and this schema's \"type\" does not say \
                     \"object\".";
    assert_eq!(
        refused_with(details, Some(text)),
        [found(details, Rule::SchemaNotTaken, no_object)]
    );
    let defined = with_reason(json!({"$ref": "#/$defs/n"}));
    assert!(taken_with(details, Some(defined)));
}
