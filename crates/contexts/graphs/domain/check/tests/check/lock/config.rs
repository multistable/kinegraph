// SPDX-License-Identifier: Apache-2.0
//! An effect's `config`, read by the one validator: each case that it does not read, and each
//! reference that leads outside `config`, is refused in a sentence of ours.

use serde_json::json;

use super::{refused_with, taken_with};
use crate::document::found;

/// The place of the effect's configuration.
const CONFIG: &str = "/kinds/0/config";

/// `config` is read by the validator, and each case that it does not read is told where it
/// stands; a reference leads to a position of `config` alone.
///
/// Scenario: in the page's effect's `config`, a field's `$ref` names another document, and
/// then the 2020-12 draft's own schema; one names a pointer that leads nowhere; the root's
/// `$schema` names Draft 4; a field states `$schema`, and then `$id`; a `pattern` looks ahead;
/// a `minimum` is text; the root's `$id` is a number; and a `$ref` names the document that the
/// root's `$id` names, and then a pointer from `#`.
///
/// Expected behavior:
/// - each is refused with one finding, at the keyword, or at `config` where the validator does
///   not say where the reference stands;
/// - the last two are taken.
#[test]
fn config_is_read_by_the_validator_and_each_case_it_does_not_read_is_told() {
    let cents = format!("{CONFIG}/properties/cents");
    let outside = "\"$ref\" leads to a position of \"config\" alone, written from \"#\", and this \
                   one names another document.";
    for document in [
        "other.json#/a",
        "https://json-schema.org/draft/2020-12/schema",
    ] {
        let refused = refused_with(&format!("{cents}/$ref"), Some(json!(document)));
        assert_eq!(
            refused,
            [found(&format!("{cents}/$ref"), outside)],
            "{document}"
        );
    }
    let nowhere = "A \"$ref\" or a \"$dynamicRef\" in \"config\" leads nowhere inside it, and \
                   nothing is fetched.";
    let refused = refused_with(&format!("{cents}/$ref"), Some(json!("#/$defs/none")));
    assert_eq!(refused, [found(CONFIG, nowhere)]);
    let draft = "This build reads a schema in the 2020-12 draft or in Draft 7, and this \
                 \"$schema\" names another.";
    let draft_4 = json!("http://json-schema.org/draft-04/schema#");
    let refused = refused_with(&format!("{CONFIG}/$schema"), Some(draft_4));
    assert_eq!(refused, [found(&format!("{CONFIG}/$schema"), draft)]);
    let below =
        "Only the root of \"config\" names its draft, and this \"$schema\" stands below it.";
    let named = json!("https://json-schema.org/draft/2020-12/schema");
    let refused = refused_with(&format!("{cents}/$schema"), Some(named));
    assert_eq!(refused, [found(&format!("{cents}/$schema"), below)]);
    let embedded = "Only the root of \"config\" states \"$id\", and this one stands below it.";
    let refused = refused_with(&format!("{cents}/$id"), Some(json!("https://shop.test/c")));
    assert_eq!(refused, [found(&format!("{cents}/$id"), embedded)]);
    let pattern = "A pattern is a regular expression as Rust's \"regex\" crate reads one, which \
                   has no look-around and no back-reference, and this one is not.";
    let order = format!("{CONFIG}/properties/order_id/pattern");
    let refused = refused_with(&order, Some(json!("(?=a)")));
    assert_eq!(refused, [found(&order, pattern)]);
    let schema = "\"config\" is a schema of its draft, and the draft's own schema refuses it here.";
    let refused = refused_with(&format!("{cents}/minimum"), Some(json!("one")));
    assert_eq!(refused, [found(&format!("{cents}/minimum"), schema)]);
    let id = "The root's \"$id\" is a URI, and this one is not.";
    let refused = refused_with(&format!("{CONFIG}/$id"), Some(json!(5)));
    assert_eq!(refused, [found(&format!("{CONFIG}/$id"), id)]);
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
}
