// SPDX-License-Identifier: Apache-2.0
//! The findings of a document's check, or of a lock file's, as they are made, and the readers
//! of its objects' fields, each of which adds a finding where a field is not of its form
//! (document §7, 1; manifest §7, 1).

use graphs::Name;
use pointer::Pointer;
use serde_json::{Map, Value};

use crate::finding::Finding;
use crate::parse::Parsed;

/// What the check has found wrong in a document so far: where, and in one sentence what.
#[derive(Debug, Default)]
pub(crate) struct Findings {
    found: Vec<(Pointer, String)>,
}

/// An object of a document, as its findings name it.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Object {
    /// The document.
    Document,
    /// A node.
    Node,
    /// An edge.
    Edge,
    /// A node's configuration, under `with`, by its kind's name.
    Configuration(&'static str),
    /// A node's configuration, under `with`, as its kind's manifest states it.
    Configured,
    /// A case of a switch.
    Case,
    /// A lock file.
    LockFile,
    /// A manifest in a lock file, of any shape.
    Manifest,
    /// The manifest of an effect.
    Effect,
    /// An effect's port.
    Port,
    /// A failure that a manifest states.
    Failure,
    /// What `retry` holds.
    Retry,
    /// An example in a manifest.
    Example,
}

impl Object {
    /// Returns the object's name, as a sentence opens with it.
    fn named(self) -> String {
        match self {
            Self::Document => "A document".to_owned(),
            Self::Node => "A node".to_owned(),
            Self::Edge => "An edge".to_owned(),
            Self::Configuration(kind) => format!("The configuration of a {kind}"),
            Self::Configured => "The configuration of a node of this kind".to_owned(),
            Self::Case => "A case of a switch".to_owned(),
            Self::LockFile => "A lock file".to_owned(),
            Self::Manifest => "A manifest".to_owned(),
            Self::Effect => "The manifest of an effect".to_owned(),
            Self::Port => "A port of an effect".to_owned(),
            Self::Failure => "A failure".to_owned(),
            Self::Retry => "The field \"retry\"".to_owned(),
            Self::Example => "An example".to_owned(),
        }
    }
}

impl Findings {
    /// Adds a finding of the value at `at`.
    pub(crate) fn add(&mut self, at: Pointer, message: String) {
        self.found.push((at, message));
    }

    /// Returns whether nothing has been found.
    pub(crate) fn is_empty(&self) -> bool {
        self.found.is_empty()
    }

    /// Returns the findings, each located in `parsed`, in the order of the places that they
    /// point at as the file writes them, and then by message as text (types §3). A finding
    /// equal to the one before it is dropped, so that a fault that two judgments meet has one.
    pub(crate) fn located(self, parsed: &Parsed) -> Vec<Finding> {
        let mut found: Vec<_> = self
            .found
            .into_iter()
            .map(|(at, message)| (parsed.written(&at), at, message))
            .collect();
        found.sort_by(|(one, _, first), (other, _, second)| (one, first).cmp(&(other, second)));
        found.dedup_by(|(_, at, message), (_, before, said)| at == before && message == said);
        found
            .into_iter()
            .map(|(_, at, message)| Finding {
                location: parsed.location(&at),
                at,
                message,
            })
            .collect()
    }

    /// Returns `value` as an object that takes the fields `takes`, with a finding at each field
    /// that it holds beside them; none, and a finding, where it is no object.
    pub(crate) fn object<'v>(
        &mut self,
        at: &Pointer,
        value: &'v Value,
        what: Object,
        takes: &[&str],
    ) -> Option<&'v Map<String, Value>> {
        let Some(object) = value.as_object() else {
            let named = what.named();
            self.add(
                at.clone(),
                format!("{named} is an object, and this value is not one."),
            );
            return None;
        };
        self.takes(at, object, what, takes);
        Some(object)
    }

    /// Adds a finding at each field of `object`, at `at`, that is not among `takes`.
    pub(crate) fn takes(
        &mut self,
        at: &Pointer,
        object: &Map<String, Value>,
        what: Object,
        takes: &[&str],
    ) {
        for key in object.keys().filter(|key| !takes.contains(&key.as_str())) {
            let named = what.named();
            let quoted = Value::from(key.as_str());
            self.add(at.key(key), format!("{named} takes no field {quoted}."));
        }
    }

    /// Returns the field `key` of `object`, which is at `at`, with a finding at the object where
    /// it does not state it.
    pub(crate) fn required<'v>(
        &mut self,
        at: &Pointer,
        object: &'v Map<String, Value>,
        what: Object,
        key: &str,
    ) -> Option<&'v Value> {
        let field = object.get(key);
        if field.is_none() {
            let named = what.named();
            let quoted = Value::from(key);
            self.add(
                at.clone(),
                format!("{named} states {quoted}, and this one does not."),
            );
        }
        field
    }

    /// Returns `value` as text, with a finding where it is none.
    pub(crate) fn text<'v>(&mut self, at: &Pointer, value: &'v Value) -> Option<&'v str> {
        let text = value.as_str();
        if text.is_none() {
            self.add(
                at.clone(),
                "This field holds text, and this value is not text.".to_owned(),
            );
        }
        text
    }

    /// Returns `value` as an object, with a finding where it is none: a schema, as the document
    /// writes one.
    pub(crate) fn schema(&mut self, at: &Pointer, value: &Value) -> Option<Map<String, Value>> {
        let schema = value.as_object().cloned();
        if schema.is_none() {
            let message =
                "This field holds a schema, which is an object, and this value is not one.";
            self.add(at.clone(), message.to_owned());
        }
        schema
    }

    /// Returns `value` as a name in a document, with a finding where it is none: one or more of
    /// letters, digits, `_` and `-` (document §2).
    pub(crate) fn name(&mut self, at: &Pointer, value: &Value) -> Option<Name> {
        let name = value.as_str().filter(|text| {
            !text.is_empty()
                && text
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric() || "_-".contains(character))
        });
        if name.is_none() {
            let message =
                "This is not a name, which is one or more of letters, digits, `_` and `-`.";
            self.add(at.clone(), message.to_owned());
        }
        name.map(|name| Name(name.to_owned()))
    }

    /// Returns the field `key` of `object`, at `at`, as the one of `names` that it writes, with
    /// a finding at it where it writes another value; none where it is left out.
    pub(crate) fn one_of<T: Copy>(
        &mut self,
        at: &Pointer,
        object: &Map<String, Value>,
        key: &str,
        names: &[(&str, T)],
    ) -> Option<T> {
        let field = object.get(key)?;
        let found = names
            .iter()
            .find(|(name, _)| field.as_str() == Some(name))
            .map(|(_, value)| *value);
        if found.is_none() {
            let listed: Vec<_> = names.iter().map(|(name, _)| *name).collect();
            let quoted = Value::from(key);
            let listed = listed.join(", ");
            let message = format!("{quoted} is one of {listed}, and this value is none of them.");
            self.add(at.key(key), message);
        }
        found
    }
}

/// What a value is written as, where an expression may be asked for (document §4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Form {
    /// A literal: any value but an object with the key `$expr`.
    Literal,
    /// An expression: an object with the one key `$expr`, whose value is text.
    Expression,
    /// An object with the key `$expr` that is no expression, and so no literal either: one with
    /// another key, or whose `$expr` is not text.
    NoExpression,
}

/// Returns what `value` is written as: a literal, an expression, or an object with the key
/// `$expr` that is neither (document §4).
pub(crate) fn expression(value: &Value) -> Form {
    match value.as_object() {
        Some(object) if object.contains_key("$expr") => {
            let text = object.get("$expr").is_some_and(Value::is_string);
            if object.len() == 1 && text {
                Form::Expression
            } else {
                Form::NoExpression
            }
        }
        Some(_) | None => Form::Literal,
    }
}

/// The finding of an object with the key `$expr` that is no expression.
pub(crate) const NO_EXPRESSION: &str = "An expression is an object with the one key \"$expr\", \
                                        whose value is text, and this object, which holds \
                                        \"$expr\", is not one.";
