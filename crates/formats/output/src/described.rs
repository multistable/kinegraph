// SPDX-License-Identifier: Apache-2.0
//! What `describe` gives: the program's description under `program`, or one leaf's under `leaf` (command line §7).

mod effect;
mod error;
mod leaf;
mod program;

use schemars::{JsonSchema, Schema};
use serde::Serialize;
use serde_json::{Value, json};

pub use effect::Effect;
pub use error::LeafError;
pub use leaf::{Asks, Lasting, Leaf, LeafDescription, NotALeaf, ResultSchema};
pub use program::{PROGRAM, Program};

/// What `describe` gives: the program, or one leaf, under the name of what it describes. Command line §7 states three answers: `program`; or `leaf`, with `senses` beside it where the words are also a name of another kind; or `senses` alone. This build gives the first two, and no senses. The cases are told apart by which of `program` and `leaf` they hold: the leaf's reads past what stands beside `leaf`, as a reader reads past a member that it does not know (versions §2, command line §3), and an answer that holds neither is one that this build does not give, such as `senses` alone.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(transform = described_later)]
pub enum Described {
    /// The program, by `kinegraph describe`.
    Program(Program),
    /// One leaf, by `kinegraph describe <path>`.
    Leaf(LeafDescription),
}

/// States the cases of what `describe` gives as command line §7 does: the leaf's case reads past what stands beside `leaf` and holds no `program`, and the case of an answer that holds neither `program` nor `leaf` is added, so that one holding both is refused.
fn described_later(schema: &mut Schema) {
    let Some(Value::Array(cases)) = schema.get_mut("oneOf") else {
        return;
    };
    for case in cases.iter_mut() {
        let leaf = case.pointer("/required/0").and_then(Value::as_str) == Some("leaf");
        if let (true, Value::Object(case)) = (leaf, case) {
            case.remove("additionalProperties");
            if let Some(Value::Object(members)) = case.get_mut("properties") {
                members.insert("program".to_owned(), Value::Bool(false));
            }
        }
    }
    cases.push(json!({
        "type": "object",
        "title": "DescribedLater",
        "description": "Of a case that a later build adds: an answer of `describe` that holds neither `program` nor `leaf`, such as a name's senses under `senses` alone, which command line §7 states and this build does not give.",
        "properties": {"program": false, "leaf": false},
        "minProperties": 1,
    }));
}
