// SPDX-License-Identifier: Apache-2.0
//! An error: what a run ends with where it fails, and what a firing fails with (errors §1), and the details of two of the error types as types of their own (errors §3.1).

mod details;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use graphs::ErrorType;

pub use details::{ConnectionNotFound, SecretNotFound, SecretWhat, attempt_error_details};

/// An error: its type, text for a person, and the details that its type states.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Error {
    /// The error type (errors §2).
    #[serde(rename = "type")]
    pub error_type: ErrorType,
    /// Text for a person. Nothing decides by it.
    pub message: String,
    /// An object with the keys that the error type states. An error whose type states none has none.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::present"
    )]
    pub details: Option<Map<String, Value>>,
}

impl Error {
    /// Returns the schema of an error's form (errors §1), as JSON: an exact object of `type` and `message`, each a text, and of `details`, an object, where it holds any. Which types an error may name, and which details each states, is no part of its form (errors §3, §4). It is stated here, and not derived from the type as a violation's is, since the form is exact, and the type is read past a member that it does not know, which its derived schema would admit.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_runs::Error;
    ///
    /// let schema = Error::schema();
    /// assert_eq!(schema["additionalProperties"], false);
    /// assert_eq!(schema["required"], serde_json::json!(["type", "message"]));
    /// ```
    #[must_use]
    pub fn schema() -> Value {
        json!({
            "type": "object",
            "properties": {
                "type": {"type": "string"},
                "message": {"type": "string"},
                "details": {"type": "object"}
            },
            "required": ["type", "message"],
            "additionalProperties": false
        })
    }
}
