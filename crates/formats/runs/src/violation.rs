// SPDX-License-Identifier: Apache-2.0
//! A violation: what describes a value that does not pass a schema, a bound or a rule of what a process may ask for, or a configuration that its kind's own type refuses in a worker (types §2.5, errors §1, worker §2).
//!
//! It is the same at every point of entry, and never says which point that was: what carries it says that. So it never carries the value either, and a reply that holds it tells nothing of the value but its kind.
//!
//! A [`Violation`] is what this build writes, and holds no member more; a [`ViolationRead`] is one as a worker reads it in what `settle` answers, past a member that it does not know and with a kind of value that a later build adds (versions §2).

use found::Found;
use pointer::Pointer;
use schemars::JsonSchema;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

use crate::Word;

/// Where a value does not pass, what was expected there, and the kind of value that was found.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct Violation {
    /// A JSON Pointer (RFC 6901) to the position in the value, empty where the whole value is meant, as for a bound. Of a configuration that its kind's type refuses, it is the place that the library's reader names: the fault's own, or the nearest above it that the reader can say, and never a place beside the fault; `found` is said of that place (errors §1).
    pub at: Pointer,
    /// What the schema, the bound, the rule or the type expected there, as text. The wording is its writer's own, the engine's or the library's, and never text that a kind's code wrote.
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

    /// Returns the violation as an error's `details`, as `config.violated` carries one (errors §3.1): the object that the type writes.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_runs::{Found, Pointer, Violation};
    ///
    /// let violation = Violation {
    ///     at: Pointer::root().key("cents"),
    ///     expected: "an integer".to_owned(),
    ///     found: Found::String,
    /// };
    /// assert_eq!(
    ///     serde_json::Value::Object(violation.details()),
    ///     serde_json::json!({"at": "/cents", "expected": "an integer", "found": "string"})
    /// );
    /// ```
    #[must_use]
    pub fn details(&self) -> Map<String, Value> {
        Map::from_iter([
            ("at".to_owned(), Value::from(self.at.as_str())),
            ("expected".to_owned(), Value::from(self.expected.as_str())),
            ("found".to_owned(), Value::from(self.found.to_string())),
        ])
    }
}

/// Where a value does not pass, what was expected there, and the kind of value that was found.
#[derive(Clone, Debug, PartialEq, Eq, JsonSchema)]
pub struct ViolationRead {
    /// A JSON Pointer (RFC 6901) to the position in the value, empty where the whole value is meant, as for a bound. Of a configuration that its kind's type refuses, it is the place that the library's reader names: the fault's own, or the nearest above it that the reader can say, and never a place beside the fault; `found` is said of that place (errors §1).
    pub at: Pointer,
    /// What the schema, the bound, the rule or the type expected there, as text. The wording is its writer's own, the engine's or the library's, and never text that a kind's code wrote.
    pub expected: String,
    /// The kind of value that was found there, or `missing` where a required key, or the whole value, is not there.
    pub found: Word<Found>,
}

/// A violation, as it is written.
#[derive(Deserialize)]
struct Written {
    at: Pointer,
    expected: String,
    found: Word<Found>,
}

impl<'de> Deserialize<'de> for ViolationRead {
    /// Reads a violation from an object alone, past a member that it does not know (API §9), with its kind of value as a word of this build or a later one (versions §2).
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let object = Map::<String, Value>::deserialize(deserializer)?;
        let Written {
            at,
            expected,
            found,
        } = Written::deserialize(Value::Object(object)).map_err(D::Error::custom)?;
        Ok(Self {
            at,
            expected,
            found,
        })
    }
}
