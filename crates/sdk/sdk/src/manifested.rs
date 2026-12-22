// SPDX-License-Identifier: Apache-2.0
//! How a kind's manifest is worked out of a handler's types, and of what is stated beside them: the schemas of a configuration, an output and a failure's details, the forms of a kind's text and of an error type, and the examples; and the reason for what no manifest can state.
//!
//! A schema is the one that schemars writes in the 2020-12 draft of JSON Schema, which names no draft, since a schema that names none is read as that one (types §2.1). No type's `title` is written, which no reader of a manifest reads, so the type's name in the code is no part of it. Each schema stands whole on its own, its `$defs` in it (types §2.1).

use std::collections::BTreeMap;
use std::fmt;

use graphs::{ErrorType, KindName, KindVersion, Literal, Object};
use schemars::JsonSchema;
use schemars::generate::{Contract, SchemaSettings};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::read::read;
use crate::takes::MARKS;

/// What keeps a manifest from being worked out of a kind's code and of what is stated beside it, with the reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotAnEffect {
    /// Why, naming what is refused and the mend.
    why: String,
}

impl NotAnEffect {
    /// Returns the refusal of the reason given.
    pub(crate) fn because(why: String) -> Self {
        Self { why }
    }

    /// Returns the refusal opening with the kind that it refuses, as a node writes it.
    pub(crate) fn of(self, kind: &str) -> Self {
        Self {
            why: format!("{kind}: {}", self.why),
        }
    }
}

impl fmt::Display for NotAnEffect {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.why)
    }
}

impl std::error::Error for NotAnEffect {}

/// Why a kind is refused whose text is not written as a node writes one.
const KIND: &str = "a kind is written as a node writes it, its namespace, its name and its version, as in `shop.refund@1` (document §2)";

/// Returns a kind's name and version from its text, or refuses a text that a node does not write: a kind of an author has a namespace (manifest §1).
pub(crate) fn kind_named(kind: &str) -> Result<(KindName, KindVersion), NotAnEffect> {
    let refused = || NotAnEffect::because(KIND.to_owned());
    let (name, version) = kind.rsplit_once('@').ok_or_else(refused)?;
    let (namespace, rest) = name.split_once('.').ok_or_else(refused)?;
    let named = word(namespace)
        && (1..=128).contains(&rest.chars().count())
        && rest
            .chars()
            .all(|each| each.is_ascii_alphanumeric() || "_.-".contains(each));
    let versioned = (1..=64).contains(&version.chars().count())
        && version
            .chars()
            .all(|each| each.is_ascii_alphanumeric() || "_.-".contains(each));
    if !(named && versioned) {
        return Err(refused());
    }
    Ok((KindName(name.to_owned()), KindVersion(version.to_owned())))
}

/// Returns whether a text is a lower-case letter and then lower-case letters, digits and `_`: a namespace, and each part of an error type (document §2, errors §2).
fn word(text: &str) -> bool {
    let mut each = text.chars();
    each.next().is_some_and(|first| first.is_ascii_lowercase())
        && each.all(|next| next.is_ascii_lowercase() || next.is_ascii_digit() || next == '_')
}

/// Returns a failure's error type, or refuses one that is not written as one is (errors §2), or that does not open with the kind's namespace.
pub(crate) fn error_type(error_type: &str, kind: &KindName) -> Result<ErrorType, NotAnEffect> {
    let parts: Vec<&str> = error_type.split('.').collect();
    if parts.len() < 2 || !parts.iter().all(|part| word(part)) {
        return Err(NotAnEffect::because(format!(
            "{error_type}: an error type is two parts or more joined by dots, each a lower-case letter and then lower-case letters, digits and `_` (errors §2)"
        )));
    }
    let namespace = kind
        .0
        .split_once('.')
        .map_or(kind.0.as_str(), |(namespace, _)| namespace);
    if !error_type.starts_with(&format!("{namespace}.")) {
        return Err(NotAnEffect::because(format!(
            "{error_type}: a kind's error type opens with its namespace, `{namespace}.`, and this one does not"
        )));
    }
    Ok(ErrorType(error_type.to_owned()))
}

/// Returns the schema of `T`, as it is read or as it is written, or refuses one that a manifest cannot state: a field with no description, or a value of `x-takes` that is no mark.
pub(crate) fn schema_of<T: JsonSchema>(
    contract: Contract,
) -> Result<Map<String, Value>, NotAnEffect> {
    let mut settings = SchemaSettings::draft2020_12();
    settings.meta_schema = None;
    settings.contract = contract;
    let written = settings
        .into_generator()
        .into_root_schema_for::<T>()
        .to_value();
    let name = T::schema_name();
    let Value::Object(mut schema) = written else {
        return Err(NotAnEffect::because(format!(
            "{name}: its schema is `{written}`, and a manifest states an object's schema"
        )));
    };
    untitled(&mut schema);
    if let Some(Value::Object(defined)) = schema.get_mut("$defs") {
        for each in defined.values_mut() {
            if let Value::Object(each) = each {
                untitled(each);
            }
        }
    }
    described(&name, &schema, Standing::Elsewhere)?;
    marked(&name, &Value::Object(schema.clone()))?;
    Ok(schema)
}

/// Takes a type's `title` out of its schema.
fn untitled(schema: &mut Map<String, Value>) {
    schema.remove("title");
}

/// The keywords whose values are JSON values and no schemas, which a walk of a schema does not read as schemas.
const VALUES: [&str; 4] = ["const", "default", "enum", "examples"];

/// The keywords whose values are objects of schemas by a name, a field's or a type's, which a walk reads each of as a schema and not the object as one.
const NAMED: [&str; 4] = [
    "$defs",
    "dependentSchemas",
    "patternProperties",
    "properties",
];

/// The keywords whose items are the variants of an enum, as schemars writes one.
const VARIANTS: [&str; 2] = ["anyOf", "oneOf"];

/// Where a schema stands: as a variant of an enum, or anywhere else.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Standing {
    /// An item of `oneOf` or `anyOf`.
    Variant,
    /// Anywhere else.
    Elsewhere,
}

/// Refuses a schema that holds, at any position, the schema of an object with a field that has no description: of the root, of a type in `$defs`, of a variant of an enum, or of any other.
///
/// A variant of an enum that holds a value is written as an object of one field, the variant's name, which it requires, and whose description is the object's own: that field is the variant, and its description is not looked for again.
fn described(
    name: &str,
    schema: &Map<String, Value>,
    standing: Standing,
) -> Result<(), NotAnEffect> {
    if let Some(Value::Object(properties)) = schema.get("properties") {
        let variant = standing == Standing::Variant
            && properties.len() == 1
            && schema.contains_key("description")
            && schema
                .get("required")
                .and_then(Value::as_array)
                .is_some_and(|required| {
                    required.len() == 1
                        && properties
                            .keys()
                            .all(|field| required.contains(&Value::from(field.as_str())))
                });
        for (field, position) in properties {
            let has =
                matches!(position, Value::Object(position) if position.contains_key("description"));
            if !(has || variant) {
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
                (named.values())
                    .try_for_each(|each| described_within(name, each, Standing::Elsewhere))?;
            }
            (keyword, member) => {
                let standing = if VARIANTS.contains(&keyword) {
                    Standing::Variant
                } else {
                    Standing::Elsewhere
                };
                described_within(name, member, standing)?;
            }
        }
    }
    Ok(())
}

/// Refuses a value of a schema's keyword that holds, at any depth, the schema of an object with a field that has no description.
fn described_within(name: &str, value: &Value, standing: Standing) -> Result<(), NotAnEffect> {
    match value {
        Value::Object(schema) => described(name, schema, standing),
        Value::Array(items) => {
            (items.iter()).try_for_each(|item| described_within(name, item, standing))
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => Ok(()),
    }
}

/// Refuses a schema that holds, at any position, a value of `x-takes` that is none of the marks of `kinegraph_sdk::takes`.
fn marked(name: &str, schema: &Value) -> Result<(), NotAnEffect> {
    match schema {
        Value::Object(members) => {
            if let Some(takes) = members.get("x-takes")
                && !takes.as_str().is_some_and(|takes| MARKS.contains(&takes))
            {
                return Err(NotAnEffect::because(format!(
                    "{name}: `x-takes` is `{takes}`, and a position is marked by `kinegraph_sdk::takes`: `expression`, `template` or `secret`"
                )));
            }
            members.values().try_for_each(|member| marked(name, member))
        }
        Value::Array(items) => items.iter().try_for_each(|item| marked(name, item)),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => Ok(()),
    }
}

/// Refuses a configuration's schema that is not the schema of an exact object (manifest §2).
pub(crate) fn exact<C: JsonSchema>(config: &Map<String, Value>) -> Result<(), NotAnEffect> {
    let object = config.get("type") == Some(&Value::from("object"));
    let closed = config.get("additionalProperties") == Some(&Value::Bool(false));
    if object && closed {
        return Ok(());
    }
    Err(NotAnEffect::because(format!(
        "{}: a configuration is an exact object, so its type is a struct that says `#[serde(deny_unknown_fields)]`",
        C::schema_name()
    )))
}

/// Returns an example as a manifest holds it: the configuration as it is written, which is to be read back as the handler takes it, and what the kind gives for it (manifest §4).
pub(crate) fn example_of<C, O>(config: &C, output: &O) -> Result<graphs::Example, NotAnEffect>
where
    C: Serialize + DeserializeOwned + JsonSchema,
    O: Serialize,
{
    let name = C::schema_name();
    let given = serde_json::to_value(config).map_err(|error| {
        NotAnEffect::because(format!(
            "an example's configuration cannot be written as JSON: {error}"
        ))
    })?;
    let gave = serde_json::to_value(output).map_err(|error| {
        NotAnEffect::because(format!(
            "an example's output cannot be written as JSON: {error}"
        ))
    })?;
    if let Err(violation) = read::<C>(&given) {
        return Err(NotAnEffect::because(format!(
            "an example's configuration, as the manifest writes it, is not read by `{name}`: it expected {} at `{}`, and found {}. A type may write what it does not read, such as a field that serde skips as it reads",
            violation.expected, violation.at, violation.found
        )));
    }
    let Value::Object(given) = given else {
        return Err(NotAnEffect::because(format!(
            "an example's configuration is written as `{given}`, and a configuration is an object"
        )));
    };
    Ok(graphs::Example {
        with: literals(given)?,
        port: graphs::Name::main(),
        output: gave,
    })
}

/// Returns an object of JSON as an object of literals, or refuses one that holds, at any depth, an object with the key `$expr`, which a document reads as an expression (document §4).
fn literals(object: Map<String, Value>) -> Result<Object<Literal>, NotAnEffect> {
    let mut held = BTreeMap::new();
    for (key, value) in object {
        if key == "$expr" {
            return Err(NotAnEffect::because(
                "an example's configuration holds an object with the key `$expr`, which a document reads as an expression, and an example's configuration holds literals alone (manifest §4)".to_owned(),
            ));
        }
        held.insert(key, literal(value)?);
    }
    Ok(Object(held))
}

/// Returns a value of JSON as a literal, or refuses one that holds an object with the key `$expr`.
fn literal(value: Value) -> Result<Literal, NotAnEffect> {
    Ok(match value {
        Value::Null => Literal::Null,
        Value::Bool(boolean) => Literal::Boolean(boolean),
        Value::Number(number) => Literal::Number(number),
        Value::String(text) => Literal::Text(text),
        Value::Array(items) => {
            Literal::List(items.into_iter().map(literal).collect::<Result<_, _>>()?)
        }
        Value::Object(members) => Literal::Object(literals(members)?),
    })
}
