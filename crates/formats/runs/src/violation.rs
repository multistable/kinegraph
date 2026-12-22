// SPDX-License-Identifier: Apache-2.0
//! A violation: what describes a value that does not pass a schema, a bound, or a rule of what a process may ask for (types §2.5, errors §1).
//!
//! It is the same at every point of entry, and never says which point that was: what carries it says that. So it never carries the value either, and a reply that holds it tells nothing of the value but its kind.

use found::Found;
use pointer::Pointer;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Where a value does not pass, what was expected there, and the kind of value that was found.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct Violation {
    /// A JSON Pointer (RFC 6901) to the position in the value, empty where the whole value is meant, as for a bound.
    pub at: Pointer,
    /// What the schema, the bound or the rule expected there.
    pub expected: String,
    /// The kind of value that was found there, or `missing` where a required key, or the whole value, is not there.
    pub found: Found,
}

impl Violation {
    /// Returns the schema that a violation's type states, as JSON: an object of `at`, a pointer with the RFC's pattern, `expected`, a text, and `found`, one of the seven words of [`Found`], and no other member. It is the one place where that schema is written, so that what holds a violation, as an error's `details` do, is held to the type that writes it (errors §1, §3.1).
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_runs::Violation;
    ///
    /// let schema = Violation::schema();
    /// assert_eq!(schema["additionalProperties"], false);
    /// assert_eq!(schema["required"], serde_json::json!(["at", "expected", "found"]));
    /// ```
    #[must_use]
    pub fn schema() -> Value {
        schemars::schema_for!(Self).to_value()
    }
}
