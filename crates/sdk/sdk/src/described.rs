// SPDX-License-Identifier: Apache-2.0
//! The judgment that every field of a schema has a description, which a manifest states and an author writes as a doc comment: of the root, of a type in `$defs`, of a variant of an enum, or at any other depth.
//!
//! serde writes an enum in one of four representations, and schemars writes each in its own shape:
//! - externally tagged, the default: `oneOf`, each variant that holds a value an object of one property, the variant's name, which it requires, and whose description is the variant's doc comment; the object says `additionalProperties: false`, save where a struct flattens the enum;
//! - internally tagged, `#[serde(tag = "…")]`: `oneOf`, each variant an object whose property of the tag is `{"type": "string", "const": <the variant>}`, which it requires, beside the variant's fields;
//! - adjacently tagged, `#[serde(tag = "…", content = "…")]`: as internally tagged, with the variant's value under one property more, the content, which every variant that holds a value requires, and whose description is the variant's object's; a variant's value is never at the variant's own level, as an internally tagged newtype variant's `$ref` is;
//! - untagged, `#[serde(untagged)]`: `anyOf`, each variant written as its value alone.
//!
//! The variant's name, the tag and the content are properties that serde writes and an author has no place to document, so their descriptions are not asked; every other property's is. One shape is not told apart: an internally tagged enum whose every variant that holds fields holds one field alone, of one name, is written as an adjacently tagged one whose content stands under that name, so that field's description is not asked.

use serde_json::{Map, Value};

use crate::NotAnEffect;

/// The keywords whose values are JSON values and no schemas, which a walk of a schema does not read as schemas.
const VALUES: [&str; 4] = ["const", "default", "enum", "examples"];

/// The keywords whose values are objects of schemas by a name, a field's or a type's, which a walk reads each of as a schema and not the object as one.
const NAMED: [&str; 4] = [
    "$defs",
    "dependentSchemas",
    "patternProperties",
    "properties",
];

/// Refuses a schema, the schema of the type `name`, that holds at any position the schema of an object with a property that has no description, other than one that serde writes for an enum's representation.
pub(crate) fn described(name: &str, schema: &Map<String, Value>) -> Result<(), NotAnEffect> {
    judged(name, schema, &[])
}

/// Refuses a schema that holds at any position a property with no description; `written` are the properties of this schema that serde writes for an enum's representation, whose description is not asked.
fn judged(name: &str, schema: &Map<String, Value>, written: &[&str]) -> Result<(), NotAnEffect> {
    if let Some(Value::Object(properties)) = schema.get("properties") {
        for (field, position) in properties {
            let has =
                matches!(position, Value::Object(position) if position.contains_key("description"));
            if !(has || written.contains(&field.as_str())) {
                return Err(NotAnEffect::because(format!(
                    "{name}: every field has a description, a doc comment, and `{field}` has none"
                )));
            }
        }
    }
    for (keyword, member) in schema {
        match (keyword.as_str(), member) {
            (keyword, _) if VALUES.contains(&keyword) => {}
            (keyword, Value::Object(named)) if NAMED.contains(&keyword) => {
                (named.values()).try_for_each(|each| judged_within(name, each))?;
            }
            ("oneOf", Value::Array(variants)) => {
                let tag = tag_of(variants);
                let content = tag.and_then(|tag| content_of(variants, tag));
                for variant in variants {
                    let Value::Object(variant) = variant else {
                        judged_within(name, variant)?;
                        continue;
                    };
                    let written: Vec<&str> = match tag {
                        Some(tag) => [Some(tag), content].into_iter().flatten().collect(),
                        None => wrapper(variant).into_iter().collect(),
                    };
                    judged(name, variant, &written)?;
                }
            }
            (_, member) => judged_within(name, member)?,
        }
    }
    Ok(())
}

/// Refuses a value of a schema's keyword that holds, at any depth, the schema of an object with a property that has no description.
fn judged_within(name: &str, value: &Value) -> Result<(), NotAnEffect> {
    match value {
        Value::Object(schema) => judged(name, schema, &[]),
        Value::Array(items) => (items.iter()).try_for_each(|item| judged_within(name, item)),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => Ok(()),
    }
}

/// Returns a schema's properties, or none.
fn properties(schema: &Map<String, Value>) -> Option<&Map<String, Value>> {
    schema.get("properties").and_then(Value::as_object)
}

/// Returns whether a schema requires a property.
fn requires(schema: &Map<String, Value>, field: &str) -> bool {
    (schema.get("required").and_then(Value::as_array))
        .is_some_and(|required| required.iter().any(|each| each.as_str() == Some(field)))
}

/// Returns the variant's name that an externally tagged variant is wrapped in: the one property of an object that requires it, closed or not, and whose description is the variant's doc comment.
fn wrapper(variant: &Map<String, Value>) -> Option<&str> {
    let mut fields = properties(variant)?.keys();
    let (Some(field), None) = (fields.next(), fields.next()) else {
        return None;
    };
    (requires(variant, field) && variant.contains_key("description")).then_some(field.as_str())
}

/// Returns the tag of an internally or adjacently tagged enum: the property that every variant requires and writes as its own name, a schema of `"type": "string"` whose `const` is a text. What else that schema holds is not judged.
fn tag_of(variants: &[Value]) -> Option<&str> {
    let first = variants.first()?.as_object()?;
    properties(first)?.keys().map(String::as_str).find(|tag| {
        variants.iter().all(|variant| {
            variant.as_object().is_some_and(|variant| {
                let named = (properties(variant).and_then(|fields| fields.get(*tag)))
                    .and_then(Value::as_object)
                    .is_some_and(|schema| {
                        schema.get("type").and_then(Value::as_str) == Some("string")
                            && schema.get("const").is_some_and(Value::is_string)
                    });
                named && requires(variant, tag)
            })
        })
    })
}

/// Returns the content of an adjacently tagged enum: the one property beside the tag, of one name, that every variant that holds a value requires. An enum of a variant that holds its value at its own level, by `$ref` or `allOf` beside the tag, is internally tagged, and has none.
fn content_of<'v>(variants: &'v [Value], tag: &str) -> Option<&'v str> {
    let mut content = None;
    for variant in variants.iter().filter_map(Value::as_object) {
        if variant.contains_key("$ref") || variant.contains_key("allOf") {
            return None;
        }
        let mut beside = properties(variant)?.keys().filter(|field| *field != tag);
        match (beside.next(), beside.next()) {
            (None, _) => {}
            (Some(field), None) if requires(variant, field) => match content {
                None => content = Some(field.as_str()),
                Some(named) if named == field => {}
                Some(_) => return None,
            },
            (Some(_), _) => return None,
        }
    }
    content
}
