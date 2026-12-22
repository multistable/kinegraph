// SPDX-License-Identifier: Apache-2.0
//! An error: what a run ends with where it fails, and what a firing fails with (errors §1), and the details of two of the error types as types of their own (errors §3.1).

mod details;

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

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
        deserialize_with = "an_object"
    )]
    pub details: Option<Map<String, Value>>,
}

/// Reads details that are there, which are an object: null is refused, since errors §1 leaves out details that are none.
fn an_object<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Map<String, Value>>, D::Error> {
    Map::deserialize(deserializer).map(Some)
}
