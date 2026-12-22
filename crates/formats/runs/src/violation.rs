// SPDX-License-Identifier: Apache-2.0
//! A violation: what describes a value that does not pass a schema, a bound, or a rule of what a process may ask for (types §2.5, errors §1).
//!
//! It is the same at every point of entry, and never says which point that was: what carries it says that. So it never carries the value either, and a reply that holds it tells nothing of the value but its kind.

use found::Found;
use pointer::Pointer;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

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
