// SPDX-License-Identifier: Apache-2.0
//! A keyword that a value does not meet, from each case of the package's errors, matched in
//! full, so that a version of the package that adds one does not build here until it has its
//! case.

use jsonschema::ValidationError;
use jsonschema::error::ValidationErrorKind;
use serde_json::Value;

use crate::Found;
use crate::pointer::{below, from_path};

/// A keyword of a schema that a value does not meet. It never holds the value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unmet {
    /// Where in the value, as a pointer (RFC 6901). For a key that `required` names and that is
    /// not there, the pointer is to the key; for a key that `additionalProperties` or
    /// `unevaluatedProperties` does not take, to that key; and under `propertyNames`, to the
    /// object whose key it is.
    pub at: String,
    /// The keyword, as the schema writes it, such as `minimum` or `required`, and `false` for
    /// a schema that is `false`, which takes no value.
    pub keyword: String,
    /// Where the keyword stands in the schema, as a pointer (RFC 6901) from its root, through
    /// `$defs` where a `$ref` led there. Under a `$ref` to a draft's own schema, which the
    /// package holds, the keyword stands in one of the draft's own schemas, and this is a
    /// pointer into that one.
    pub keyword_at: String,
    /// What the schema holds at `keyword_at`: the keyword's own value, such as `3`, `["id"]`
    /// or `false`. Under a `$ref` to a draft's own schema it is null, since the keyword is not
    /// in this schema.
    pub expected: Value,
    /// The kind of value at `at`, or `Missing`. Under `propertyNames`, the kind of the key,
    /// which is a string.
    pub found: Found,
}

/// Returns the keywords that one of the package's errors says that a value does not meet:
/// one for each key where the error names several, and one otherwise. `schema` is the schema
/// that holds the keyword, or none where the keyword stands in a draft's own schema.
pub(crate) fn unmet(schema: Option<&Value>, error: &ValidationError<'_>) -> Vec<Unmet> {
    let at = from_path(error.instance_path().as_str());
    let keyword_at = from_path(error.schema_path().as_str());
    let expected = (schema.and_then(|schema| schema.pointer(&keyword_at)))
        .cloned()
        .unwrap_or(Value::Null);
    let keyword = keyword_at.rsplit('/').next().unwrap_or_default().to_owned();
    let instance = error.instance();
    let one = |at: String, keyword: String, found: Found| Unmet {
        at,
        keyword,
        keyword_at: keyword_at.clone(),
        expected: expected.clone(),
        found,
    };
    match error.kind() {
        ValidationErrorKind::Required { property } => {
            let key = property
                .as_str()
                .map_or_else(|| property.to_string(), str::to_owned);
            vec![one(below(&at, &key), keyword, Found::Missing)]
        }
        ValidationErrorKind::AdditionalProperties { unexpected }
        | ValidationErrorKind::UnevaluatedProperties { unexpected } => (unexpected.iter())
            .map(|key| {
                let found = instance.get(key).map_or(Found::Missing, Found::of);
                one(below(&at, key), keyword.clone(), found)
            })
            .collect(),
        ValidationErrorKind::PropertyNames { error: name } => (unmet(schema, name).into_iter())
            .map(|each| Unmet {
                at: at.clone(),
                ..each
            })
            .collect(),
        ValidationErrorKind::FalseSchema => {
            vec![one(at.clone(), "false".to_owned(), Found::of(instance))]
        }
        ValidationErrorKind::AdditionalItems { limit: _ }
        | ValidationErrorKind::AnyOf { context: _ }
        | ValidationErrorKind::BacktrackLimitExceeded { error: _ }
        | ValidationErrorKind::Constant { expected_value: _ }
        | ValidationErrorKind::Contains
        | ValidationErrorKind::ContentEncoding {
            content_encoding: _,
        }
        | ValidationErrorKind::ContentMediaType {
            content_media_type: _,
        }
        | ValidationErrorKind::Custom {
            keyword: _,
            message: _,
        }
        | ValidationErrorKind::Enum { options: _ }
        | ValidationErrorKind::ExclusiveMaximum { limit: _ }
        | ValidationErrorKind::ExclusiveMinimum { limit: _ }
        | ValidationErrorKind::Format { format: _ }
        | ValidationErrorKind::FromUtf8 { error: _ }
        | ValidationErrorKind::MaxContains { limit: _ }
        | ValidationErrorKind::MaxItems { limit: _ }
        | ValidationErrorKind::Maximum { limit: _ }
        | ValidationErrorKind::MaxLength { limit: _ }
        | ValidationErrorKind::MaxProperties { limit: _ }
        | ValidationErrorKind::MinContains { limit: _ }
        | ValidationErrorKind::MinItems { limit: _ }
        | ValidationErrorKind::Minimum { limit: _ }
        | ValidationErrorKind::MinLength { limit: _ }
        | ValidationErrorKind::MinProperties { limit: _ }
        | ValidationErrorKind::MultipleOf { multiple_of: _ }
        | ValidationErrorKind::Not { schema: _ }
        | ValidationErrorKind::OneOfMultipleValid { context: _ }
        | ValidationErrorKind::OneOfNotValid { context: _ }
        | ValidationErrorKind::Pattern { pattern: _ }
        | ValidationErrorKind::Referencing(_)
        | ValidationErrorKind::Type { kind: _ }
        | ValidationErrorKind::UnevaluatedItems { unexpected: _ }
        | ValidationErrorKind::UniqueItems => {
            vec![one(at.clone(), keyword, Found::of(instance))]
        }
    }
}
