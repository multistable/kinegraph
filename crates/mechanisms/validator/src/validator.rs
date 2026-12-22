// SPDX-License-Identifier: Apache-2.0
//! A schema read once, and the keywords of it that a value does not meet.

use jsonschema::{Draft, PatternOptions, PatternSyntax};
use pointer::Pointer;
use serde_json::{Value, json};

use crate::pointer::in_order;
use crate::subschemas::{is_subschema, stated_below_the_root};
use crate::unmet::unmet;
use crate::{Unmet, Unread};

/// The media types whose `contentMediaType` the package checks unless it is told not to.
const MEDIA_TYPES: [&str; 1] = ["application/json"];

/// The encodings whose `contentEncoding` the package checks unless it is told not to.
const ENCODINGS: [&str; 5] = ["base64", "base64url", "base32", "base32hex", "base16"];

/// A schema, read once, against which values are validated.
#[derive(Clone, Debug)]
pub struct Validator {
    /// The schema as it was given, which each [`Unmet`] quotes the keyword's value from.
    schema: Value,
    /// The URI that the root's `$id` gives the schema, with no fragment, or none where the
    /// root states no `$id`.
    base: Option<String>,
    /// The draft that the schema is read in.
    draft: Draft,
    /// The schema as the package built it.
    built: jsonschema::Validator,
}

impl Validator {
    /// Reads `schema`, in the draft that its `$schema` names, or the 2020-12 draft where it
    /// names none.
    ///
    /// `format` is never asserted, and `contentMediaType` and `contentEncoding` refuse no value
    /// in either draft. A pattern that the package compiles, where a value can meet it, is read
    /// as the `regex` crate reads one, which has no look-around and no back-reference. Nothing
    /// is fetched. The schema is judged against its draft's own schema as it is read, and the
    /// root's `$id`, where it states one, is read as a URI.
    ///
    /// # Errors
    ///
    /// Returns [`Unread`] where `schema` names a draft other than the 2020-12 draft and Draft 7,
    /// states `$schema` or `$id` below its root, holds a `$ref` or a `$dynamicRef` that does not
    /// resolve inside it, holds a pattern that the package compiles and the `regex` crate does
    /// not read, states at its root an `$id` that is no URI, or is no schema of its draft.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_validator::{Unread, Validator};
    /// use serde_json::json;
    ///
    /// assert!(Validator::new(&json!({"type": "integer"})).is_ok());
    /// let draft_4 = json!({"$schema": "http://json-schema.org/draft-04/schema#"});
    /// let unread = Validator::new(&draft_4).err();
    /// assert!(matches!(unread, Some(Unread::Draft { at }) if at.as_str() == "/$schema"));
    /// ```
    pub fn new(schema: &Value) -> Result<Self, Unread> {
        let draft = Draft::default().detect(schema);
        if draft != Draft::Draft202012 && draft != Draft::Draft7 {
            return Err(Unread::Draft {
                at: Pointer::root().key("$schema"),
            });
        }
        let base = match draft.create_resource_ref(schema).id() {
            Some(id) => match jsonschema::uri::from_str(id) {
                Ok(uri) => Some(without_fragment(uri.as_str()).to_owned()),
                Err(_) => {
                    return Err(Unread::Schema {
                        at: Pointer::root().key("$id"),
                    });
                }
            },
            None => None,
        };
        if let Some(unread) = stated_below_the_root(draft, schema) {
            return Err(unread);
        }
        let built = options()
            .build(schema)
            .map_err(|error| Unread::of(&error))?;
        Ok(Self {
            schema: schema.clone(),
            base,
            draft,
            built,
        })
    }

    /// Returns the validator of the subschema at `at`, read within the whole schema: a value is
    /// judged by the keywords of that subschema alone, each `$ref` in it resolves as it does in
    /// the whole, and each [`Unmet`] points into the whole. None where `at` leads to no
    /// subschema: to nothing, or to a value that holds schemas without being one, such as the
    /// value of `properties`.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_validator::Validator;
    /// use serde_json::json;
    ///
    /// let schema = json!({
    ///     "required": ["id"],
    ///     "properties": {"count": {"$ref": "#/$defs/whole"}},
    ///     "$defs": {"whole": {"type": "integer"}}
    /// });
    /// let count = Validator::new(&schema).unwrap().at(&"/properties/count".parse().unwrap());
    /// let unmet = count.unwrap().unmet(&json!(1.5));
    /// assert_eq!(unmet[0].keyword_at.as_str(), "/$defs/whole/type");
    /// assert!(Validator::new(&schema).unwrap().at(&"/properties".parse().unwrap()).is_none());
    /// ```
    #[must_use]
    pub fn at(&self, at: &Pointer) -> Option<Self> {
        let position = self.schema.pointer(at.as_str())?;
        if !is_subschema(self.draft, &self.schema, position) {
            return None;
        }
        let base = self.base.clone().unwrap_or_else(|| WHOLE.to_owned());
        let resource = self.draft.create_resource(self.schema.clone());
        let registry = jsonschema::Registry::new()
            .add(&base, resource)
            .ok()?
            .prepare()
            .ok()?;
        let reference = json!({
            "$schema": meta_schema(self.draft),
            "$ref": format!("{base}#{}", fragment(at)),
        });
        let built = options().with_registry(&registry).build(&reference).ok()?;
        Some(Self {
            schema: self.schema.clone(),
            base: Some(base),
            draft: self.draft,
            built,
        })
    }

    /// Returns every keyword of the schema that `value` does not meet, in one order: by `at`,
    /// then by `keyword_at`, each compared step by step: a step written as a whole number with
    /// no leading zero, a list's index or an object's key alike, is read as that number and
    /// comes before every other step, and the rest come by their text; then by `keyword`'s
    /// text, and then a keyword that this schema writes before one that a draft's own schema
    /// writes. Two unmets that tie there are equal, since `found` is read from the value at
    /// `at`, and no order of keys changes the list. An empty list means that `value` passes.
    ///
    /// # Examples
    ///
    /// ```
    /// use found::Found;
    /// use kinegraph_validator::Validator;
    /// use serde_json::json;
    ///
    /// let validator = Validator::new(&json!({"required": ["id"]})).unwrap();
    /// let unmet = validator.unmet(&json!({}));
    /// assert_eq!((unmet[0].at.as_str(), unmet[0].found), ("/id", Found::Missing));
    /// assert!(validator.unmet(&json!({"id": null})).is_empty());
    /// ```
    #[must_use]
    pub fn unmet(&self, value: &Value) -> Vec<Unmet> {
        let mut unmet: Vec<Unmet> = (self.built.iter_errors(value))
            .flat_map(|error| {
                let held = (error.absolute_keyword_location())
                    .map(|uri| without_fragment(uri.as_str()))
                    .is_none_or(|uri| Some(uri) == self.base.as_deref());
                unmet(held.then_some(&self.schema), &error, value)
            })
            .collect();
        unmet.sort_by(in_order);
        unmet
    }
}

/// The URI under which a schema that states no `$id` is held, while a validator of one of its
/// subschemas is read.
const WHOLE: &str = "urn:kinegraph:validator:whole";

/// Returns the options with which the package reads a schema: `format` never asserted, no
/// media type and no encoding checked, and a pattern read by the `regex` crate.
fn options<'i>() -> jsonschema::ValidationOptions<'i> {
    let options = (MEDIA_TYPES.into_iter()).fold(jsonschema::options(), |options, media_type| {
        options.without_content_media_type_support(media_type)
    });
    (ENCODINGS.into_iter())
        .fold(options, |options, encoding| {
            options.without_content_encoding_support(encoding)
        })
        .should_validate_formats(false)
        .with_pattern_options(PatternOptions::regex().syntax(PatternSyntax::Engine))
}

/// Returns the URI of `draft`'s own schema, by which a schema names it: Draft 7's, or else the
/// 2020-12 draft's, the two that a validator reads.
fn meta_schema(draft: Draft) -> &'static str {
    if draft == Draft::Draft7 {
        "http://json-schema.org/draft-07/schema#"
    } else {
        "https://json-schema.org/draft/2020-12/schema"
    }
}

/// Returns `at` as the fragment of a URI: each byte that a fragment does not take as it is,
/// percent-encoded (RFC 3986, §3.5).
fn fragment(at: &Pointer) -> String {
    let mut written = String::new();
    for byte in at.as_str().bytes() {
        let taken = byte.is_ascii_alphanumeric() || b"-._~!$&'()*+,;=:@/?".contains(&byte);
        if taken {
            written.push(char::from(byte));
        } else {
            written.push('%');
            for half in [byte >> 4, byte & 0xF] {
                let digit = char::from_digit(u32::from(half), 16).unwrap_or('0');
                written.push(digit.to_ascii_uppercase());
            }
        }
    }
    written
}

/// Returns `uri` without its fragment.
fn without_fragment(uri: &str) -> &str {
    uri.split_once('#').map_or(uri, |(base, _)| base)
}
