// SPDX-License-Identifier: Apache-2.0
//! The forms in which a document writes a value (document §4), as far as a schema tells them apart: an expression; a literal where a position takes no expression, which then holds none at any position inside it; and a value, a literal or an expression, where each position inside a literal object or list is a value too.
//!
//! An object with the key `$expr` is never a literal. One that holds that key alone, with text under it, is an expression; one that holds anything beside it, or no text under it, is neither, and is refused. Where a position takes no expression, no position inside the literal written there takes one either, since the check refuses an expression anywhere else: so `Literal` holds no such object at any depth. Where a field takes an expression, so does each position inside an object or a list that is written there, and such a field holds a value. A template is text and a predicate an object, so each is written as a literal is. A guard is the one expression that may say its language, so a node's configuration, in which a kind may take a guard, holds configuration values. Which position takes an expression is the page's and the manifest's to say, and the check's to judge.
//!
//! An object's keys are text, so a type here can give one the key `$expr`, which its schema refuses, as a name's pattern refuses a character that its type can hold.

use std::borrow::Cow;
use std::collections::BTreeMap;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::Serialize;
use serde_json::Number;

use crate::GuardExpression;

/// A literal at a position that takes no expression, so that none stands at any position inside it either: no object in it, at any depth, holds the key `$expr`. It gives itself (document §4).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum Literal {
    /// Null.
    Null,
    /// A boolean.
    Boolean(bool),
    /// A number.
    Number(Number),
    /// A text.
    Text(String),
    /// A list of literals.
    List(Vec<Literal>),
    /// An object of literals.
    Object(Object<Literal>),
}

impl Literal {
    /// Returns `value` as a literal, or none where an object in it, at any depth, holds the key `$expr`, which a document reads as an expression or refuses (document §4).
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_graphs::Literal;
    /// use serde_json::json;
    ///
    /// assert_eq!(Literal::of(&json!([1])), Some(Literal::List(vec![Literal::Number(1.into())])));
    /// assert_eq!(Literal::of(&json!([{"$expr": "a"}])), None);
    /// ```
    #[must_use]
    pub fn of(value: &serde_json::Value) -> Option<Self> {
        Some(match value {
            serde_json::Value::Null => Self::Null,
            serde_json::Value::Bool(boolean) => Self::Boolean(*boolean),
            serde_json::Value::Number(number) => Self::Number(number.clone()),
            serde_json::Value::String(text) => Self::Text(text.clone()),
            serde_json::Value::Array(items) => {
                Self::List(items.iter().map(Self::of).collect::<Option<_>>()?)
            }
            serde_json::Value::Object(object) if object.contains_key("$expr") => return None,
            serde_json::Value::Object(object) => Self::Object(Object(
                (object.iter())
                    .map(|(key, value)| Some((key.clone(), Self::of(value)?)))
                    .collect::<Option<_>>()?,
            )),
        })
    }
}

/// An expression: an object with the one key `$expr`, whose value is its text (document §4).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct Expression {
    /// The expression's text.
    #[serde(rename = "$expr")]
    #[schemars(length(max = crate::bounds::MOST_EXPRESSION_CHARACTERS))]
    pub expr: String,
}

/// A value: a literal or an expression, where each position inside a literal object or list is a value too (document §4). A message edge's `payload` and the document's `output` hold one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum Value {
    /// An expression.
    Expression(Expression),
    /// Null.
    Null,
    /// A boolean.
    Boolean(bool),
    /// A number.
    Number(Number),
    /// A text.
    Text(String),
    /// A list of values.
    List(Vec<Value>),
    /// An object of values.
    Object(Object<Value>),
}

/// What a position of a node's configuration holds: a value, or a guard where the kind takes one, as each case of a `switch` does (kinds §2). A guard that is a predicate is an object, so it is written as one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum ConfigurationValue {
    /// An expression, which may say its language where the position takes a guard.
    Expression(GuardExpression),
    /// Null.
    Null,
    /// A boolean.
    Boolean(bool),
    /// A number.
    Number(Number),
    /// A text.
    Text(String),
    /// A list of configuration values.
    List(Vec<ConfigurationValue>),
    /// An object of configuration values.
    Object(Object<ConfigurationValue>),
}

/// An object that a document writes, whose every key holds a `T`. No key is `$expr`, since an object with that key is an expression or is refused (document §4).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Object<T>(pub BTreeMap<String, T>);

impl<T: JsonSchema> JsonSchema for Object<T> {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        format!("Object_of_{}", T::schema_name()).into()
    }

    fn schema_id() -> Cow<'static, str> {
        format!("Object<{}>", T::schema_id()).into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "object",
            "additionalProperties": generator.subschema_for::<T>(),
            "propertyNames": {"not": {"const": "$expr"}}
        })
    }
}
