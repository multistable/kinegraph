// SPDX-License-Identifier: Apache-2.0
//! What a leaf gives as its `result`, and the name of the schema that states it (command line §6, §7).
//!
//! A leaf that makes one call gives the call's reply as its result, member for member, so a reply's type is a leaf's result. [`LeafResult`] is implemented here alone, for the program's own results and for each reply type that a leaf gives: this crate already imports each context's crate of the published language, so an implementation in that crate would close a cycle. A reply type stays where it is, and this crate names it as a leaf's result. Each name is a reference as a schema's `$ref` writes one: the file among the published schemas, and after it `#/$defs/<Name>` where the result is a definition in that file. That each names a published schema that the type's value passes is held by `each_leaf_result_names_a_published_schema`.

use access::Whoami;
use schemars::JsonSchema;
use serde::Serialize;

use crate::{Described, NoneFailed};

/// A type that a leaf gives as its `result`.
pub trait LeafResult: Serialize + JsonSchema {
    /// The schema that states the result: its file among the published schemas, and after it `#/$defs/<Name>` where it is a definition in that file.
    const SCHEMA: &'static str;
}

/// What `access whoami` gives: the reply of the call `whoami` (API §7.4).
impl LeafResult for Whoami {
    const SCHEMA: &'static str = "whoami.v1.json";
}

/// What `describe` gives: the program, or one leaf (command line §7).
impl LeafResult for Described {
    const SCHEMA: &'static str = "leaf.v1.json#/$defs/Described";
}

/// What `doctor` gives where no check failed: every check (command line §8).
impl LeafResult for NoneFailed {
    const SCHEMA: &'static str = "doctor.v1.json";
}

/// What `kinegraph --version` gives: the program's version (command line §5).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Version {
    /// The program's version (versions §4).
    pub version: String,
}

impl LeafResult for Version {
    const SCHEMA: &'static str = "results.v1.json#/$defs/Version";
}
