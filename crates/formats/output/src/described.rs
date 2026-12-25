// SPDX-License-Identifier: Apache-2.0
//! What `describe` gives: the program's description under `program`, one leaf's under `leaf`, with the senses of its words beside it where they are also a name of another kind, or a name's senses alone under `senses` (command line §7).

mod effect;
mod error;
mod leaf;
mod program;
mod senses;

use own_members::own_members_only;
use schemars::{JsonSchema, Schema};
use serde::Serialize;
use serde_json::json;

pub use effect::Effect;
pub use error::LeafError;
pub use leaf::{Asks, Lasting, Leaf, LeafDescription, NotALeaf, ResultSchema};
pub use program::{PROGRAM, Program};
pub use senses::{
    EventSense, ProgramReasonItem, ReasonSense, RuleItem, Sense, Senses, SettingSense, WordSense,
};

/// What `describe` gives, in the three answers of command line §7: the program; one leaf, with the senses of its words beside it where they are also a name of another kind; or the senses of a name that is no leaf's path. The answers are told apart by which of `program`, `leaf` and `senses` they hold, and each refuses the members that tell the others apart, a leaf's `senses` being its own; what each holds beside them is read past, as a reader reads past a member that it does not know (versions §2, command line §3). An answer that holds none of the three is one that a later build gives.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[serde(untagged)]
#[schemars(transform = described_cases)]
pub enum Described {
    /// The program, by `kinegraph describe`.
    Program {
        /// The program's description.
        program: Program,
    },
    /// One leaf, by `kinegraph describe <path>`, with the senses of its words beside it where they are also a name of another kind.
    Leaf {
        /// The leaf's description.
        leaf: Box<LeafDescription>,
        /// The other senses of its words, where they have any.
        #[serde(skip_serializing_if = "Option::is_none")]
        senses: Option<Senses>,
    },
    /// A name that is no leaf's path, by `kinegraph describe <name>`: its senses.
    Senses {
        /// The name's senses.
        senses: Senses,
    },
}

/// States the cases of a sum that serde writes without a tag, which the schema gives as `anyOf`, as `oneOf`: a value is of one case alone, which what it holds tells.
fn one_of(schema: &mut Schema) {
    if let Some(cases) = schema.remove("anyOf") {
        schema.insert("oneOf".to_owned(), cases);
    }
}

/// States the cases of what `describe` gives as command line §7 does: one of three, each refusing the members that tell the others apart, and the case of an answer that holds none of `program`, `leaf` and `senses`, which a later build may give.
fn described_cases(schema: &mut Schema) {
    one_of(schema);
    own_members_only(schema);
    if let Some(serde_json::Value::Array(cases)) = schema.get_mut("oneOf") {
        cases.push(json!({
            "type": "object",
            "title": "DescribedLater",
            "description": "Of a case that a later build adds: an answer of `describe` that holds none of `program`, `leaf` and `senses`.",
            "properties": {"program": false, "leaf": false, "senses": false},
            "minProperties": 1,
        }));
    }
}
