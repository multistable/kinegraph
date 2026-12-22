// SPDX-License-Identifier: Apache-2.0
//! The draft that a schema is read in, and the document that it is: the base that its root's
//! `$id` gives, against which a reference written in it is resolved.

use serde_json::Value;

/// A draft that a schema is read in: the two that a validator reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Draft {
    /// Draft 7, which a schema names by its `$schema`. It ignores every keyword beside a `$ref`,
    /// writes a list of `items` with `additionalItems` after it, and has no `prefixItems`.
    V7,
    /// The 2020-12 draft, which a schema names by its `$schema` or by naming none.
    V202012,
}

/// The URI under which a schema whose root states no `$id` is held, while a reference in it is
/// resolved or a validator of one of its subschemas is read.
pub(crate) const WHOLE: &str = "urn:kinegraph:validator:whole";

/// Returns the draft that `schema` is read in, by the `$schema` of its root: Draft 7, or the
/// 2020-12 draft where it names that one or none; none where it names another.
///
/// # Examples
///
/// ```
/// use kinegraph_validator::{Draft, draft};
/// use serde_json::json;
///
/// assert_eq!(draft(&json!({"type": "integer"})), Some(Draft::V202012));
/// let seven = json!({"$schema": "http://json-schema.org/draft-07/schema#"});
/// assert_eq!(draft(&seven), Some(Draft::V7));
/// assert_eq!(draft(&json!({"$schema": "http://json-schema.org/draft-04/schema#"})), None);
/// ```
#[must_use]
pub fn draft(schema: &Value) -> Option<Draft> {
    let read = package(schema);
    if read == jsonschema::Draft::Draft7 {
        Some(Draft::V7)
    } else if read == jsonschema::Draft::Draft202012 {
        Some(Draft::V202012)
    } else {
        None
    }
}

/// Returns whether `reference`, the text of a `$ref` or a `$dynamicRef` written in `schema`,
/// names a document other than `schema` once it is resolved against the base that the root's
/// `$id` gives, as the package resolves it: by its text before `#`, relative to that base, and
/// whatever fragment either holds. A reference that is no URI reference names another.
/// Where the root states no `$id`, a reference whose text before `#` is empty alone names
/// `schema`.
///
/// # Examples
///
/// ```
/// use kinegraph_validator::names_another_document;
/// use serde_json::json;
///
/// let schema = json!({"$id": "https://shop.test/a/c.json#"});
/// assert!(!names_another_document(&schema, "c.json#/$defs/n"));
/// assert!(!names_another_document(&schema, "https://shop.test/a/c.json#/$defs/n"));
/// assert!(names_another_document(&schema, "d.json#/$defs/n"));
/// assert!(names_another_document(&json!({}), "https://json-schema.org/draft/2020-12/schema"));
/// ```
#[must_use]
pub fn names_another_document(schema: &Value, reference: &str) -> bool {
    let Ok(Some(base)) = base(schema) else {
        return !without_fragment(reference).is_empty();
    };
    let resolved = jsonschema::uri::from_str(&base)
        .and_then(|uri| jsonschema::uri::resolve_against(&uri.borrow(), reference));
    !resolved.is_ok_and(|resolved| without_fragment(resolved.as_str()) == base)
}

/// Returns the URI that the root's `$id` gives `schema`, with no fragment; none where it
/// states no `$id`. Refused where its `$id` is no URI reference: no text, or text that is not
/// read as one.
pub(crate) fn base(schema: &Value) -> Result<Option<String>, ()> {
    if schema.get("$id").is_some_and(|id| !id.is_string()) {
        return Err(());
    }
    match package(schema).create_resource_ref(schema).id() {
        Some(id) => jsonschema::uri::from_str(id)
            .map(|uri| Some(without_fragment(uri.as_str()).to_owned()))
            .map_err(|_| ()),
        None => Ok(None),
    }
}

/// Returns the package's draft of `schema`, by its root's `$schema`.
pub(crate) fn package(schema: &Value) -> jsonschema::Draft {
    jsonschema::Draft::default().detect(schema)
}

/// Returns `uri` without its fragment.
pub(crate) fn without_fragment(uri: &str) -> &str {
    uri.split_once('#').map_or(uri, |(base, _)| base)
}
