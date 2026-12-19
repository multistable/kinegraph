// SPDX-License-Identifier: Apache-2.0
//! The schemas of the three files that the crate generates, as a reader in another language takes them.

use kinegraph_output::generated;
use serde_json::Value;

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

    /// Returns the path at which the crate generates the file's schema.
    fn path(self) -> &'static str {
        match self {
            Self::Document => "contracts/schemas/document.v1.json",
            Self::Manifest => "contracts/schemas/manifest.v1.json",
            Self::Lock => "contracts/schemas/lock.v1.json",
        }
    }

    /// Returns the complaints of the file's generated schema about a value, none where it passes, or why the schema cannot be read.
    pub(crate) fn complaints(self, value: &Value) -> Result<Vec<String>, String> {
        let path = self.path();
        let text = generated()
            .into_iter()
            .find(|file| file.path == path)
            .map(|file| file.text)
            .ok_or_else(|| format!("the crate generates no {path}"))?;
        let schema: Value = serde_json::from_str(&text).map_err(|error| error.to_string())?;
        let validator = jsonschema::validator_for(&schema).map_err(|error| error.to_string())?;
        Ok(validator
            .iter_errors(value)
            .map(|error| format!("{} at {}", error, error.instance_path()))
            .collect())
    }
}
