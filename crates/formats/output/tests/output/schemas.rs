// SPDX-License-Identifier: Apache-2.0
//! The schemas that the crate generates, as a reader in another language takes them: those of the four files by [`File`], and any other by its path.

use kinegraph_output::generated;
use serde_json::{Value, json};

/// One of the four files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum File {
    /// A workflow's document.
    Document,
    /// A kind's manifest.
    Manifest,
    /// A project's lock file.
    Lock,
    /// A scenario, with which a workflow is rehearsed.
    Scenario,
}

impl File {
    /// Returns which file a value is, by the field that holds its format's version, or none.
    pub(crate) fn of(value: &Value) -> Option<Self> {
        let object = value.as_object()?;
        if object.contains_key("kinegraph") {
            Some(Self::Document)
        } else if object.contains_key("lock") {
            Some(Self::Lock)
        } else if object.contains_key("manifest") {
            Some(Self::Manifest)
        } else if object.contains_key("scenario") {
            Some(Self::Scenario)
        } else {
            None
        }
    }

    /// Returns the path at which the crate generates the file's schema.
    fn path(self) -> &'static str {
        match self {
            Self::Document => "contracts/schemas/document.v1.json",
            Self::Manifest => "contracts/schemas/manifest.v1.json",
            Self::Lock => "contracts/schemas/lock.v1.json",
            Self::Scenario => "contracts/schemas/scenario.v1.json",
        }
    }

    /// Returns the file's generated schema, or why it cannot be read.
    fn schema(self) -> Result<Value, String> {
        schema_at(self.path())
    }

    /// Returns the complaints of the file's generated schema about a value, none where it passes, or why the schema cannot be read.
    pub(crate) fn complaints(self, value: &Value) -> Result<Vec<String>, String> {
        complaints(&self.schema()?, value)
    }

    /// Returns the complaints of one definition under `$defs` of the file's generated schema, read alone as a reader in another language may read it, about a value; or why it cannot be read.
    pub(crate) fn complaints_of(
        self,
        definition: &str,
        value: &Value,
    ) -> Result<Vec<String>, String> {
        complaints_of_at(self.path(), definition, value)
    }
}

/// Returns the schema that the crate generates at `path`, or why it cannot be read.
pub(crate) fn schema_at(path: &str) -> Result<Value, String> {
    let text = generated()
        .into_iter()
        .find(|file| file.path == path)
        .map(|file| file.text)
        .ok_or_else(|| format!("the crate generates no {path}"))?;
    serde_json::from_str(&text).map_err(|error| error.to_string())
}

/// Returns the complaints of the schema that the crate generates at `path` about a value, none where it passes, or why the schema cannot be read.
pub(crate) fn complaints_at(path: &str, value: &Value) -> Result<Vec<String>, String> {
    complaints(&schema_at(path)?, value)
}

/// Returns the complaints of one definition under `$defs` of the schema that the crate generates at `path`, read alone as a reader in another language may read it, about a value; or why it cannot be read.
pub(crate) fn complaints_of_at(
    path: &str,
    definition: &str,
    value: &Value,
) -> Result<Vec<String>, String> {
    complaints(&definition_at(path, definition)?, value)
}

/// Returns the validator of one definition under `$defs` of the schema that the crate generates at `path`, read alone, made once to judge many values; or why it cannot be made.
pub(crate) fn validator_of_at(
    path: &str,
    definition: &str,
) -> Result<jsonschema::Validator, String> {
    jsonschema::validator_for(&definition_at(path, definition)?).map_err(|error| error.to_string())
}

/// Returns one definition under `$defs` of the schema that the crate generates at `path`, as a schema of its own beside the definitions that it may name; or why it cannot be read.
fn definition_at(path: &str, definition: &str) -> Result<Value, String> {
    let schema = schema_at(path)?;
    let defs = schema
        .get("$defs")
        .filter(|defs| defs.get(definition).is_some())
        .ok_or_else(|| format!("the schema defines no {definition}"))?;
    Ok(json!({
        "$schema": schema.get("$schema"),
        "$defs": defs,
        "$ref": format!("#/$defs/{definition}"),
    }))
}

/// Returns the validator of the schema that the crate generates at `path`, made once to judge many values; or why it cannot be made.
pub(crate) fn validator_at(path: &str) -> Result<jsonschema::Validator, String> {
    jsonschema::validator_for(&schema_at(path)?).map_err(|error| error.to_string())
}

/// Returns `value` with the member `member` of what `parent`, a JSON Pointer, leads to set to `to`, or taken out where `to` is none: a key of an object, or the index of an item of a list, which is set. The whole-number test of `numbers::whole` puts a number back at a pointer by a `with` of its own, which leaves the value as it is where the pointer leads nowhere.
///
/// # Panics
///
/// Where `parent` leads nowhere, or to a value that holds no such member to set or to take out, so that a test whose fault or value cannot be planted fails there, and never judges a value that does not hold it.
pub(crate) fn with(value: &Value, parent: &str, member: &str, to: Option<Value>) -> Value {
    let mut value = value.clone();
    let planted = match (value.pointer_mut(parent), to) {
        (Some(Value::Object(members)), Some(to)) => {
            members.insert(member.to_owned(), to);
            true
        }
        (Some(Value::Object(members)), None) => members.remove(member).is_some(),
        (Some(Value::Array(items)), Some(to)) => {
            match member
                .parse()
                .ok()
                .and_then(|index: usize| items.get_mut(index))
            {
                Some(item) => {
                    *item = to;
                    true
                }
                None => false,
            }
        }
        (Some(_) | None, _) => false,
    };
    assert!(
        planted,
        "nothing can be planted at {member:?} under {parent:?}"
    );
    value
}

/// The files of the calls `read` and `start` of runs, each with the definition of the body that a client sends beside the reply, which stays as it is (API §1).
pub(crate) const CALLS: [(&str, &[&str]); 2] = [
    ("contracts/schemas/read.v1.json", &["Read"]),
    ("contracts/schemas/start.v1.json", &["Start"]),
];

/// The words with which the description of a sum's later case opens, whether the opening adds it to a sum under a tag or a type states it of a sum that is told apart otherwise.
const LATER_CASE: &str = "Of a case that a later build adds";

/// Returns whether `schema` is a sum's later case.
pub(crate) fn is_later_case(schema: &Value) -> bool {
    (schema.get("description").and_then(Value::as_str))
        .is_some_and(|said| said.starts_with(LATER_CASE))
}

/// Returns the complaints of a schema about a value, none where it passes, or why the schema cannot be read.
pub(crate) fn complaints(schema: &Value, value: &Value) -> Result<Vec<String>, String> {
    let validator = jsonschema::validator_for(schema).map_err(|error| error.to_string())?;
    Ok(validator
        .iter_errors(value)
        .map(|error| format!("{} at {}", error, error.instance_path()))
        .collect())
}
