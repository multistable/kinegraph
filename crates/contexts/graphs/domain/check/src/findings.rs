// SPDX-License-Identifier: Apache-2.0
//! The findings of a document's check, or of a lock file's, as they are made, and where each is
//! in a file (types §3); the refusal that only a finding makes; and the readers of its objects'
//! fields, each of which adds a finding where a field is not of its form, and refuses it (document
//! §7, 1; manifest §7, 1).

use graphs::{Finding, Name, One, Rule};
use pointer::Pointer;
use serde_json::{Map, Value};

use crate::parse::Parsed;

/// What refuses a value that the check judged. Only [`Findings::add`] makes one, so a refusal
/// always stands beside the finding that says why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Refused(());

/// What the check has found wrong in a document so far: where, by which rule, and in one sentence what.
#[derive(Debug, Default)]
pub(crate) struct Findings {
    found: Vec<(Pointer, Rule, String)>,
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
    /// The manifest of a mounted process.
    Mounted,
    /// An effect's port.
    Port,
    /// A process's port.
    ProcessPort,
    /// A failure that a manifest states.
    Failure,
    /// What `retry` holds.
    Retry,
    /// An example in a manifest.
    Example,
}

/// A format that states its version, which is `1`, by one field (document §1, manifest §1, §5).
#[derive(Debug, Clone, Copy)]
pub(crate) enum Format {
    /// A document, by `kinegraph`.
    Document,
    /// A lock file, by `lock`.
    LockFile,
    /// A manifest that is read whole, as its findings name it, by `manifest`.
    Manifest(Object),
}

impl Format {
    /// Returns the field that states the version, the object that states it, and the noun by
    /// which a finding names it.
    fn stated(self) -> (&'static str, Object, &'static str) {
        match self {
            Self::Document => ("kinegraph", Object::Document, "document"),
            Self::LockFile => ("lock", Object::LockFile, "lock file"),
            Self::Manifest(what) => ("manifest", what, "manifest"),
        }
    }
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
            Self::Mounted => "The manifest of a mounted process".to_owned(),
            Self::Port => "A port of an effect".to_owned(),
            Self::ProcessPort => "A port of a process".to_owned(),
            Self::Failure => "A failure".to_owned(),
            Self::Retry => "The field \"retry\"".to_owned(),
            Self::Example => "An example".to_owned(),
        }
    }
}

/// Returns the rule and the sentence of the finding of a name of the node `id`, which the
/// document does not hold: at an edge's end (document §7, 3), and where a read names it.
pub(crate) fn no_node(id: &str) -> (Rule, String) {
    let message = format!("The document holds no node {}.", Value::from(id));
    (Rule::UnknownReference, message)
}

impl Findings {
    /// Adds a finding of the value at `at`, by `rule`, and returns the refusal that it makes.
    pub(crate) fn add(&mut self, at: Pointer, rule: Rule, message: String) -> Refused {
        self.found.push((at, rule, message));
        Refused(())
    }

    /// Returns whether something has been found at `at`, or inside the value there.
    pub(crate) fn within(&self, at: &Pointer) -> bool {
        let inside = format!("{}/", at.as_str());
        (self.found.iter()).any(|(place, _, _)| place == at || place.as_str().starts_with(&inside))
    }

    /// Returns whether nothing has been found.
    pub(crate) fn is_empty(&self) -> bool {
        self.found.is_empty()
    }

    /// Returns the findings, as the format publishes them, each located in `parsed`, in the order of the places that they
    /// point at as the file writes them, and then by message as text (types §3). A finding
    /// equal to the one before it is dropped, so that a fault that two judgments meet has one.
    pub(crate) fn located(self, parsed: &Parsed) -> Vec<Finding> {
        let mut found: Vec<_> = self
            .found
            .into_iter()
            .map(|(at, rule, message)| (parsed.written(&at), at, rule, message))
            .collect();
        found.sort_by(|(one, _, _, first), (other, _, _, second)| {
            (one, first).cmp(&(other, second))
        });
        found.dedup();
        found
            .into_iter()
            .map(|(_, at, rule, message)| Finding {
                location: parsed.location(&at),
                at,
                rule,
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
            return Err(self.add(at.clone(), Rule::WrongForm, message));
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
            let message = format!("{named} takes no field {quoted}.");
            self.add(at.key(key), Rule::FieldNotTaken, message);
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
            self.add(at.clone(), Rule::FieldNotStated, message)
        })
    }

    /// Adds a finding at `object`, at `at`, where it does not state the version of its `format`,
    /// and at the version where it states one that is not `1`, as [`One`] reads it (types §2.6).
    pub(crate) fn version(&mut self, at: &Pointer, object: &Map<String, Value>, format: Format) {
        let (key, what, noun) = format.stated();
        let Ok(version) = self.required(at, object, what, key) else {
            return;
        };
        if serde_json::from_value::<One>(version.clone()).is_err() {
            let message = format!("This format is at version 1, and the {noun} states another.");
            self.add(at.key(key), Rule::WrongFormatVersion, message);
        }
    }

    /// Returns `value` as text; refused, with a finding, where it is none.
    pub(crate) fn text<'v>(&mut self, at: &Pointer, value: &'v Value) -> Result<&'v str, Refused> {
        value.as_str().ok_or_else(|| {
            let message = "This field holds text, and this value is not text.";
            self.add(at.clone(), Rule::WrongForm, message.to_owned())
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
            self.add(at.clone(), Rule::WrongForm, message.to_owned())
        })
    }

    /// Returns `value` as a name in a document, as the published language judges the form
    /// (document §2); refused, with a finding, where it is none.
    pub(crate) fn name(&mut self, at: &Pointer, value: &Value) -> Result<Name, Refused> {
        (value.as_str().and_then(Name::written)).ok_or_else(|| {
            let message = format!(
                "This is not a name, which is 1 to {} of letters, digits, `_` and `-`.",
                Name::LONGEST
            );
            self.add(at.clone(), Rule::NotAName, message)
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
            self.add(at.clone(), Rule::NotOneOf, message)
        })
    }
}
