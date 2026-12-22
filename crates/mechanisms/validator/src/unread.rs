// SPDX-License-Identifier: Apache-2.0
//! Why a schema cannot be read: each case of the package's errors at a build, matched in full,
//! so that a version of the package that adds one does not build here until it has its case.

use jsonschema::ReferencingError;
use jsonschema::ValidationError;
use jsonschema::error::ValidationErrorKind;
use pointer::Pointer;

/// Why a schema cannot be read, with a pointer (RFC 6901) into the schema where one is known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unread {
    /// A draft that is not read: the root's `$schema` names one other than the 2020-12 draft
    /// and Draft 7, or a subschema below the root states `$schema`, which would bring in a
    /// draft of its own there.
    Draft {
        /// Where the `$schema` stands in the schema.
        at: Pointer,
    },
    /// A subschema below the root states `$id`, which would start a schema of its own there, so
    /// that a pointer from the root no longer reaches its keywords. Only the root may state it.
    Embedded {
        /// Where the `$id` stands in the schema.
        at: Pointer,
    },
    /// A `$ref` or a `$dynamicRef` does not resolve inside the schema: it names another
    /// document, which is never fetched, or a pointer or an anchor that leads nowhere in the
    /// schema. It carries no pointer, since the package does not say where the reference
    /// stands. A reference to a draft's own schema resolves, since the package holds those
    /// schemas; what a schema may reference is the caller's to refuse.
    Reference,
    /// A pattern that the package compiles and that the `regex` crate does not build, at `at`,
    /// since it does not read it or finds it too large: a `pattern`, or a key of
    /// `patternProperties`. The package compiles a pattern where a
    /// value can meet it, and not, for one, in `$defs` where no `$ref` names it, or in an `if`
    /// with neither `then` nor `else`.
    Pattern {
        /// Where the pattern stands in the schema.
        at: Pointer,
    },
    /// The root states an `$id` that is no URI reference: no text, or text that is not read as
    /// one, so that the schema has no base to resolve its references against.
    Id {
        /// Where the `$id` stands in the schema, `/$id`.
        at: Pointer,
    },
    /// The schema is no schema of its draft: the draft's own schema refuses it at `at`.
    Schema {
        /// Where in the schema the draft's own schema finds it wrong.
        at: Pointer,
    },
}

impl Unread {
    /// Returns why the package could not build a validator of a schema, from its error.
    pub(crate) fn of(error: &ValidationError<'_>) -> Self {
        let at = Pointer::read_leniently(error.instance_path().as_str());
        match error.kind() {
            ValidationErrorKind::Referencing(reference) => match reference {
                ReferencingError::UnknownSpecification { specification: _ }
                | ReferencingError::CircularMetaschema { uri: _ } => Self::Draft {
                    at: Pointer::root().key("$schema"),
                },
                ReferencingError::Unretrievable { uri: _, source: _ }
                | ReferencingError::PointerToNowhere { pointer: _ }
                | ReferencingError::InvalidPercentEncoding {
                    pointer: _,
                    source: _,
                }
                | ReferencingError::InvalidArrayIndex {
                    pointer: _,
                    index: _,
                    source: _,
                }
                | ReferencingError::NoSuchAnchor { anchor: _ }
                | ReferencingError::InvalidAnchor { anchor: _ }
                | ReferencingError::InvalidUri(_) => Self::Reference,
            },
            ValidationErrorKind::Format { format } if format == "regex" => Self::Pattern { at },
            ValidationErrorKind::BacktrackLimitExceeded { error: _ } => Self::Pattern { at },
            ValidationErrorKind::AdditionalItems { limit: _ }
            | ValidationErrorKind::AdditionalProperties { unexpected: _ }
            | ValidationErrorKind::AnyOf { context: _ }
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
            | ValidationErrorKind::FalseSchema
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
            | ValidationErrorKind::PropertyNames { error: _ }
            | ValidationErrorKind::Required { property: _ }
            | ValidationErrorKind::Type { kind: _ }
            | ValidationErrorKind::UnevaluatedItems { unexpected: _ }
            | ValidationErrorKind::UnevaluatedProperties { unexpected: _ }
            | ValidationErrorKind::UniqueItems => Self::Schema { at },
        }
    }
}
