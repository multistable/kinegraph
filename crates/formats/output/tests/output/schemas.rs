// SPDX-License-Identifier: Apache-2.0
//! The schemas that the crate generates, as a reader in another language takes them: those of the four files by [`File`], and any other by its path.

use kinegraph_output::generated;
use serde_json::{Value, json};

pub(crate) use crate::planting::with;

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
pub(crate) fn definition_at(path: &str, definition: &str) -> Result<Value, String> {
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

/// The files of releases' calls `deploy`, `plan` and `deployment`, of the calls `message`, `read` and `start` of runs and of the worker's three calls, each with the definitions of what a client or a worker sends beside the reply, which stay as they are (API §1): `deploy`'s body, which `plan` takes too, with the two ways in which it states a workflow, and `plan`'s reply, which is told apart by the one member that it holds; `deployment`'s body; the worker's bodies, with the objects that only they hold, and the details that a library writes as a failure's.
pub(crate) const CALLS: [(&str, &[&str]); 7] = [
    (
        "contracts/schemas/deploy.v1.json",
        &["Deploy", "StatedWorkflow"],
    ),
    ("contracts/schemas/deployment.v1.json", &["DeploymentBody"]),
    ("contracts/schemas/message.v1.json", &["MessageBody"]),
    (
        "contracts/schemas/plan.v1.json",
        &["Deploy", "StatedWorkflow"],
    ),
    ("contracts/schemas/read.v1.json", &["Read"]),
    ("contracts/schemas/start.v1.json", &["Start"]),
    (
        "contracts/schemas/worker.v1.json",
        &[
            "Take",
            "KindAndVersion",
            "Beat",
            "Settle",
            "SettleResult",
            "SettleFailure",
            "Failure",
            "SecretNotFound",
            "Violation",
        ],
    ),
];

/// The words with which the description of a sum's later case opens, whether the opening adds it to a sum under a tag or a type states it of a sum that is told apart otherwise.
const LATER_CASE: &str = "Of a case that a later build adds";

/// Returns whether `schema` is a sum's later case.
pub(crate) fn is_later_case(schema: &Value) -> bool {
    (schema.get("description").and_then(Value::as_str))
        .is_some_and(|said| said.starts_with(LATER_CASE))
}

/// Returns whether `schema` is the later word that a reader takes beside a set: a text's or a whole number's.
pub(crate) fn is_later_word(schema: &Value) -> bool {
    (schema.get("description").and_then(Value::as_str)).is_some_and(|said| {
        said.starts_with("A word that a later build adds to the set")
            || said.starts_with("A number that a later build adds to the set")
    })
}

/// Returns `value` with the finding at `at` placed in a file at line and column 1, and at line and column 4,294,967,295, which the schemas take; and the six values planted with one fault each in that finding, each one member away from a value that passes: `file` alone, from `value`; the place at the most with no `column`, and at line 4,294,967,296; the place at the least at column 0; and, from `value`, no `rule`, and `rule` as `"Not-A-Name"`.
pub(crate) fn planted_findings(value: &Value, at: &str) -> ([Value; 2], [Value; 6]) {
    let placed = |line: u64, column: u64| {
        let filed = with(value, at, "file", Some(json!("refund.json")));
        let lined = with(&filed, at, "line", Some(json!(line)));
        with(&lined, at, "column", Some(json!(column)))
    };
    let most = u64::from(u32::MAX);
    let [least, most_placed] = [placed(1, 1), placed(most, most)];
    let planted = [
        with(value, at, "file", Some(json!("refund.json"))),
        with(&most_placed, at, "column", None),
        with(&most_placed, at, "line", Some(json!(most + 1))),
        with(&least, at, "column", Some(json!(0))),
        with(value, at, "rule", None),
        with(value, at, "rule", Some(json!("Not-A-Name"))),
    ];
    ([least, most_placed], planted)
}

/// Returns the name of the definition that `value` refers to, where it is a reference to one of its file's definitions: `#/$defs/` and the name.
pub(crate) fn referred_name(value: &Value) -> Option<&str> {
    (value.get("$ref").and_then(Value::as_str)).and_then(|to| to.strip_prefix("#/$defs/"))
}

/// Returns the complaints of a schema about a value, none where it passes, or why the schema cannot be read.
pub(crate) fn complaints(schema: &Value, value: &Value) -> Result<Vec<String>, String> {
    let validator = jsonschema::validator_for(schema).map_err(|error| error.to_string())?;
    Ok(validator
        .iter_errors(value)
        .map(|error| format!("{} at {}", error, error.instance_path()))
        .collect())
}
