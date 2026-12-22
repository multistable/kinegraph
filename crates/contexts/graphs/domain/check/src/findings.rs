// SPDX-License-Identifier: Apache-2.0
//! The findings of a document's check, or of a lock file's, as they are made, and where each is
//! in a file (types §3); the refusal that only a finding makes; and the readers of its objects'
//! fields, each of which adds a finding where a field is not of its form, and refuses it (document
//! §7, 1; manifest §7, 1).

use graphs::Name;
use pointer::Pointer;
use serde_json::{Map, Value};

use crate::parse::Parsed;

/// What the check reports of a file that it refuses: where, and what is wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// The value that the finding is of.
    pub at: Pointer,
    /// Where the file writes it; none where the text is no file's.
    pub location: Option<Location>,
    /// What is wrong, in one sentence.
    pub message: String,
}

/// A deployment's finding: where and what, with no file, line or column, since a deployment gives
/// its documents and its manifests in a request (types §3, deployments §2).
impl From<Finding> for graphs::Finding {
    fn from(finding: Finding) -> Self {
        Self {
            at: finding.at,
            message: finding.message,
        }
    }
}

/// Where a file writes something: its line and its column, each counted from 1, the column in
/// code points.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    /// The file's name, as the check was given it.
    pub file: String,
    /// The line, from 1.
    pub line: usize,
    /// The column, from 1, in code points.
    pub column: usize,
}

/// What refuses a value that the check judged. Only [`Findings::add`] makes one, so a refusal
/// always stands beside the finding that says why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Refused(());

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
    /// A predicate, as a guard writes one.
    Predicate,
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
            Self::Predicate => "A predicate".to_owned(),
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
    /// Adds a finding of the value at `at`, and returns the refusal that it makes.
    pub(crate) fn add(&mut self, at: Pointer, message: String) -> Refused {
        self.found.push((at, message));
        Refused(())
    }

    /// Returns whether something has been found at `at`, or inside the value there.
    pub(crate) fn within(&self, at: &Pointer) -> bool {
        let inside = format!("{}/", at.as_str());
        (self.found.iter()).any(|(place, _)| place == at || place.as_str().starts_with(&inside))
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
    /// that it holds beside them; refused, with a finding, where it is no object.
    pub(crate) fn object<'v>(
        &mut self,
        at: &Pointer,
        value: &'v Value,
        what: Object,
        takes: &[&str],
    ) -> Result<&'v Map<String, Value>, Refused> {
        let Some(object) = value.as_object() else {
            let named = what.named();
            let message = format!("{named} is an object, and this value is not one.");
            return Err(self.add(at.clone(), message));
        };
        self.takes(at, object, what, takes);
        Ok(object)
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

    /// Returns the field `key` of `object`, which is at `at`; refused, with a finding at the
    /// object, where it does not state it.
    pub(crate) fn required<'v>(
        &mut self,
        at: &Pointer,
        object: &'v Map<String, Value>,
        what: Object,
        key: &str,
    ) -> Result<&'v Value, Refused> {
        object.get(key).ok_or_else(|| {
            let named = what.named();
            let quoted = Value::from(key);
            let message = format!("{named} states {quoted}, and this one does not.");
            self.add(at.clone(), message)
        })
    }

    /// Returns `value` as text; refused, with a finding, where it is none.
    pub(crate) fn text<'v>(&mut self, at: &Pointer, value: &'v Value) -> Result<&'v str, Refused> {
        value.as_str().ok_or_else(|| {
            let message = "This field holds text, and this value is not text.";
            self.add(at.clone(), message.to_owned())
        })
    }

    /// Returns `value` as an object, a schema as the document writes one; refused, with a
    /// finding, where it is none.
    pub(crate) fn schema(
        &mut self,
        at: &Pointer,
        value: &Value,
    ) -> Result<Map<String, Value>, Refused> {
        value.as_object().cloned().ok_or_else(|| {
            let message =
                "This field holds a schema, which is an object, and this value is not one.";
            self.add(at.clone(), message.to_owned())
        })
    }

    /// Returns `value` as a name in a document: one or more of letters, digits, `_` and `-`
    /// (document §2); refused, with a finding, where it is none.
    pub(crate) fn name(&mut self, at: &Pointer, value: &Value) -> Result<Name, Refused> {
        let name = value.as_str().filter(|text| {
            !text.is_empty()
                && text
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric() || "_-".contains(character))
        });
        name.map(|name| Name(name.to_owned())).ok_or_else(|| {
            let message =
                "This is not a name, which is one or more of letters, digits, `_` and `-`.";
            self.add(at.clone(), message.to_owned())
        })
    }

    /// Returns the field `key` of `object`, at `at`, as the one of `names` that it writes; none
    /// where it is left out; refused, with a finding at it, where it writes another value.
    pub(crate) fn one_of<T: Copy>(
        &mut self,
        at: &Pointer,
        object: &Map<String, Value>,
        key: &str,
        names: &[(&str, T)],
    ) -> Result<Option<T>, Refused> {
        object
            .get(key)
            .map(|field| self.named(&at.key(key), key, field, names))
            .transpose()
    }

    /// Returns the field `key` of `object`, at `at`, as the one of `names` that it writes;
    /// refused, with a finding, where it is left out or writes another value.
    pub(crate) fn required_one_of<T: Copy>(
        &mut self,
        at: &Pointer,
        object: &Map<String, Value>,
        what: Object,
        key: &str,
        names: &[(&str, T)],
    ) -> Result<T, Refused> {
        let field = self.required(at, object, what, key)?;
        self.named(&at.key(key), key, field, names)
    }

    /// Returns `field`, the field `key` at `at`, as the one of `names` that it writes; refused,
    /// with a finding at it, where it writes another value.
    fn named<T: Copy>(
        &mut self,
        at: &Pointer,
        key: &str,
        field: &Value,
        names: &[(&str, T)],
    ) -> Result<T, Refused> {
        let found = names
            .iter()
            .find(|(name, _)| field.as_str() == Some(name))
            .map(|(_, value)| *value);
        found.ok_or_else(|| {
            let listed: Vec<_> = names.iter().map(|(name, _)| *name).collect();
            let quoted = Value::from(key);
            let listed = listed.join(", ");
            let message = format!("{quoted} is one of {listed}, and this value is none of them.");
            self.add(at.clone(), message)
        })
    }
}
