// SPDX-License-Identifier: Apache-2.0
//! The details of the two error types that say what was not found (errors §3.1): `secret.not_found`, which a worker's library makes (worker §2), and `connection.not_found`, which a provider makes (providers §3).
//!
//! Each is a type with its schema, as a [`Violation`](crate::Violation) is for `config.violated`, so that what writes such a failure and what holds one to the details that errors §3.1 states for its type go by one statement. A [`SecretNotFound`] gives itself as an error's `details` too, for the library that writes it; a [`ConnectionNotFound`] will where a provider first writes one. A type for which errors §3.1 states no details has none here.
//!
//! [`attempt_error_details`] gives, for the error of an attempt, the schema of the details that errors §3.1 states for its type: whatever holds a failure of an attempt to its error type reads it there.

use std::fmt;

use graphs::EngineErrorType;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::Violation;

/// The details of `secret.not_found`: the secret, and what of it was not found.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct SecretNotFound {
    /// The secret's name.
    pub name: String,
    /// What was not found.
    pub what: SecretWhat,
}

impl SecretNotFound {
    /// Returns the schema that the type states, as JSON: an object of `name`, a text, and `what`, one of the four words of [`SecretWhat`], and no other member. It is the one place where that schema is written (errors §3.1).
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_runs::SecretNotFound;
    ///
    /// let schema = SecretNotFound::schema();
    /// assert_eq!(schema["additionalProperties"], false);
    /// assert_eq!(schema["required"], serde_json::json!(["name", "what"]));
    /// ```
    #[must_use]
    pub fn schema() -> Value {
        schemars::schema_for!(Self).to_value()
    }

    /// Returns these details as an error's `details`: the object that the type writes.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_runs::{SecretNotFound, SecretWhat};
    ///
    /// let details = SecretNotFound { name: "shop_key".to_owned(), what: SecretWhat::File }.details();
    /// assert_eq!(serde_json::Value::Object(details), serde_json::json!({"name": "shop_key", "what": "file"}));
    /// ```
    #[must_use]
    pub fn details(&self) -> Map<String, Value> {
        Map::from_iter([
            ("name".to_owned(), Value::from(self.name.as_str())),
            ("what".to_owned(), Value::from(self.what.to_string())),
        ])
    }
}

/// What was not found of a secret. It is written as its word, such as `folder`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SecretWhat {
    /// Nothing names a folder of secrets, or what is named is no folder that the library can enter.
    Folder,
    /// The folder of secrets holds no folder of the job's space that the library can enter.
    Space,
    /// The space's folder holds no file of the secret's name that the library can read.
    File,
    /// The secret's file is not UTF-8.
    Text,
}

impl fmt::Display for SecretWhat {
    /// Writes the word, as serde writes it.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.serialize(formatter)
    }
}

/// The details of `connection.not_found`: the connection that the provider does not know.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct ConnectionNotFound {
    /// The connection's name, as the node gives it.
    pub name: String,
}

impl ConnectionNotFound {
    /// Returns the schema that the type states, as JSON: an object of `name`, a text, and no other member. It is the one place where that schema is written (errors §3.1).
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_runs::ConnectionNotFound;
    ///
    /// let schema = ConnectionNotFound::schema();
    /// assert_eq!(schema["additionalProperties"], false);
    /// assert_eq!(schema["required"], serde_json::json!(["name"]));
    /// ```
    #[must_use]
    pub fn schema() -> Value {
        schemars::schema_for!(Self).to_value()
    }
}

/// Returns, for `engine_type` where it is the error of an attempt, a type of errors §3.1 whose last column is not empty, the schema of the `details` that errors §3.1 states for its type: the details of [`SecretNotFound`] and of [`ConnectionNotFound`], and a [`Violation`] for `given.violated`, `result.violated` and `failure.violated`. It is none for the six of them for which it states no details, and none for any other error type, which is no error of an attempt, though the page may state details for it.
///
/// # Examples
///
/// ```
/// use graphs::EngineErrorType;
/// use kinegraph_runs::{SecretNotFound, Violation, attempt_error_details};
///
/// assert_eq!(attempt_error_details(EngineErrorType::SecretNotFound), Some(SecretNotFound::schema()));
/// assert_eq!(attempt_error_details(EngineErrorType::ResultViolated), Some(Violation::schema()));
/// assert_eq!(attempt_error_details(EngineErrorType::AttemptTimedOut), None);
/// ```
#[must_use]
pub fn attempt_error_details(engine_type: EngineErrorType) -> Option<Value> {
    match engine_type {
        EngineErrorType::SecretNotFound => Some(SecretNotFound::schema()),
        EngineErrorType::ConnectionNotFound => Some(ConnectionNotFound::schema()),
        EngineErrorType::GivenViolated
        | EngineErrorType::ResultViolated
        | EngineErrorType::FailureViolated => Some(Violation::schema()),
        EngineErrorType::AttemptLost
        | EngineErrorType::AttemptTimedOut
        | EngineErrorType::AttemptNoWorker
        | EngineErrorType::AttemptNoRunner
        | EngineErrorType::AttemptCrashed
        | EngineErrorType::ClosingMissing
        | EngineErrorType::ConfigViolated
        | EngineErrorType::ExpressionFailed
        | EngineErrorType::EmissionViolated
        | EngineErrorType::CollectToleranceExceeded
        | EngineErrorType::CallNotLive
        | EngineErrorType::CallNotCallable
        | EngineErrorType::CallArgumentsViolated
        | EngineErrorType::CallTooDeep
        | EngineErrorType::CallNotCompleted
        | EngineErrorType::RunEnded
        | EngineErrorType::ItemUpstreamFailed
        | EngineErrorType::ItemSkipped
        | EngineErrorType::RunUnansweredFailure
        | EngineErrorType::RunStalled
        | EngineErrorType::RunNoOutput
        | EngineErrorType::EngineFailed
        | EngineErrorType::EngineLost
        | EngineErrorType::SubscriptionNoResult => None,
    }
}
