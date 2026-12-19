// SPDX-License-Identifier: Apache-2.0
//! The committed schemas of the three files, as a reader in another language takes them.

use jsonschema::Validator;
use serde_json::Value;

/// The schema of a document, as the repository holds it.
const DOCUMENT: &str = include_str!("../../../../../contracts/schemas/document.v1.json");
/// The schema of a manifest, as the repository holds it.
const MANIFEST: &str = include_str!("../../../../../contracts/schemas/manifest.v1.json");
/// The schema of a lock file, as the repository holds it.
const LOCK: &str = include_str!("../../../../../contracts/schemas/lock.v1.json");

/// One of the three files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum File {
    /// A workflow's document.
    Document,
    /// A kind's manifest.
    Manifest,
    /// A project's lock file.
    Lock,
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
        } else {
            None
        }
    }

    /// Returns the complaints of the file's committed schema about a value, none where it passes, or why the schema cannot be read.
    pub(crate) fn complaints(self, value: &Value) -> Result<Vec<String>, String> {
        Ok(validator(match self {
            Self::Document => DOCUMENT,
            Self::Manifest => MANIFEST,
            Self::Lock => LOCK,
        })?
        .iter_errors(value)
        .map(|error| format!("{} at {}", error, error.instance_path()))
        .collect())
    }
}

/// Returns the validator of a committed schema, or why it cannot be read.
fn validator(schema: &str) -> Result<Validator, String> {
    let schema: Value = serde_json::from_str(schema).map_err(|error| error.to_string())?;
    jsonschema::validator_for(&schema).map_err(|error| error.to_string())
}
