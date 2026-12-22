// SPDX-License-Identifier: Apache-2.0
//! A keyword that a value does not meet, from each case of the package's errors, matched in
//! full, so that a version of the package that adds one does not build here until it has its
//! case.

use found::Found;
use jsonschema::error::ValidationErrorKind;
use jsonschema::{Draft, ValidationError};
use pointer::Pointer;
use serde_json::Value;

use crate::subschemas::is_subschema;

/// A keyword of a schema that a value does not meet. It never holds the value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unmet {
    /// Where in the value, as a pointer (RFC 6901). For a key that `required` names and that is
    /// not there, the pointer is to the key; for a key that `additionalProperties` or
    /// `unevaluatedProperties` does not take, to that key; and under `propertyNames`, to the
    /// object whose key it is.
    pub at: Pointer,
    /// The keyword, as the schema writes it, such as `minimum` or `required`, and `false` for
    /// a schema that is `false`, which takes no value.
    pub keyword: String,
    /// Where the keyword stands in the schema, as a pointer (RFC 6901) from its root, through
    /// `$defs` where a `$ref` led there. Under a `$ref` to a draft's own schema, which the
    /// package holds, the keyword stands in one of the draft's own schemas, and this is a
    /// pointer into that one.
    pub keyword_at: Pointer,
    /// What the schema holds at `keyword_at`: the keyword's own value, such as `3`, `["id"]`,
    /// `false` or null. It is `None` under a `$ref` to a draft's own schema, since the keyword
    /// is not in this schema.
    pub expected: Option<Value>,
    /// The kind of the value at `at`, or `Missing` where no value stands there. It is read
    /// from the value at `at` for every keyword alike.
    pub found: Found,
    /// Whether a key of the object at `at` does not meet the keyword, rather than the value
    /// there: so under `propertyNames`, through every `$ref` within it, and no other keyword.
    pub of_a_key: bool,
}

/// Returns the keywords that one of the package's errors says that `value` does not meet:
/// one for each key where the error names several, and one otherwise. `schema` is the schema
/// that holds the keyword, read in `draft`, or none where the keyword stands in a draft's own
/// schema. Each arm gives only where the keyword does not hold, and what is found is read
/// there. An unmet is of a key under `propertyNames`: inside it, which the package gives as
/// the error of the key, or where it is `false`, which the package gives as a `false` schema at
/// the object, standing at `propertyNames` in a subschema.
pub(crate) fn unmet(
    draft: Draft,
    schema: Option<&Value>,
    error: &ValidationError<'_>,
    value: &Value,
) -> Vec<Unmet> {
    let at = Pointer::read_leniently(error.instance_path().as_str());
    let keyword_at = Pointer::read_leniently(error.schema_path().as_str());
    let expected = (schema.and_then(|schema| schema.pointer(keyword_at.as_str()))).cloned();
    let keyword = keyword_at.steps().last().unwrap_or_default();
    let one = |at: Pointer, keyword: String| Unmet {
        found: value.pointer(at.as_str()).map_or(Found::Missing, Found::of),
        at,
        keyword,
        keyword_at: keyword_at.clone(),
        expected: expected.clone(),
        of_a_key: false,
    };
    match error.kind() {
        ValidationErrorKind::Required { property } => {
            let key = property
                .as_str()
                .map_or_else(|| property.to_string(), str::to_owned);
            vec![one(at.key(&key), keyword)]
        }
        ValidationErrorKind::AdditionalProperties { unexpected }
        | ValidationErrorKind::UnevaluatedProperties { unexpected } => (unexpected.iter())
            .map(|key| one(at.key(key), keyword.clone()))
            .collect(),
        ValidationErrorKind::PropertyNames { error: name } => (unmet(draft, schema, name, value))
            .into_iter()
            .map(|of_a_key| Unmet {
                of_a_key: true,
                ..of_a_key
            })
            .collect(),
        ValidationErrorKind::FalseSchema => vec![Unmet {
            of_a_key: names(draft, schema, &keyword_at),
            ..one(at.clone(), "false".to_owned())
        }],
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
            vec![one(at.clone(), keyword)]
        }
    }
}

/// Returns whether `keyword_at`, where a `false` schema stands in `schema`, read in `draft`, is
/// `propertyNames` of a subschema, which refuses every key, rather than a schema that some
/// other keyword holds, such as a property named `propertyNames`.
fn names(draft: Draft, schema: Option<&Value>, keyword_at: &Pointer) -> bool {
    let holder = (keyword_at.as_str().strip_suffix("/propertyNames"))
        .zip(schema)
        .and_then(|(holder, schema)| Some((schema.pointer(holder)?, schema)));
    holder.is_some_and(|(holder, schema)| is_subschema(draft, schema, holder))
}
