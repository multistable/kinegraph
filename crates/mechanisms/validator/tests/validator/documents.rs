// SPDX-License-Identifier: Apache-2.0
//! The document that a reference names, once it is resolved against the schema's base.

use kinegraph_validator::names_another_document;
use serde_json::json;

/// A reference names another document where, resolved against the base that the root's `$id`
/// gives, its text before `#` differs from that base; where the root states no `$id`, where
/// that text is not empty.
///
/// Scenario: a root whose `$id` ends in `#`, one under a folder, and one with none, each with
/// references written absolute, relative, from `#` alone, and to another file or host.
///
/// Expected behavior:
/// - a reference to the root's own URI, absolute or relative, with any fragment, names no
///   other document, nor does one written from `#`;
/// - one to another file, another folder or another host does, and so does each one that
///   names a file where the root states no `$id`.
#[test]
fn a_reference_names_another_document_once_it_is_resolved() {
    let trailing = json!({"$id": "https://shop.test/c.json#"});
    let folder = json!({"$id": "https://shop.test/a/c.json"});
    let none = json!({"type": "object"});
    let rows = [
        (&trailing, "https://shop.test/c.json#/definitions/n", false),
        (&trailing, "c.json#/definitions/n", false),
        (&trailing, "#/definitions/n", false),
        (&trailing, "#", false),
        (&trailing, "https://shop.test/d.json#/definitions/n", true),
        (&folder, "c.json#/$defs/n", false),
        (&folder, "./c.json", false),
        (&folder, "../a/c.json#/$defs/n", false),
        (&folder, "https://shop.test/a/c.json", false),
        (&folder, "#/$defs/n", false),
        (&folder, "../c.json#/$defs/n", true),
        (&folder, "d.json", true),
        (&folder, "https://other.test/a/c.json#/$defs/n", true),
        (&none, "#/$defs/n", false),
        (&none, "", false),
        (&none, "c.json#/$defs/n", true),
        (&none, "https://json-schema.org/draft/2020-12/schema", true),
    ];
    for (schema, reference, another) in rows {
        assert_eq!(
            names_another_document(schema, reference),
            another,
            "{schema} with {reference}"
        );
    }
}
