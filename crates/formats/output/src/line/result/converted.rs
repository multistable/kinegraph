// SPDX-License-Identifier: Apache-2.0
//! What `convert` gives (converting §2): the file that it read and what that file is; and, of a file of the old format, the new file, what may mean something else in it than it meant in the old (converting §4), and what was left as it stood (converting §1).
//!
//! A file of this format is converted no further, and of it the result holds the first two alone, which [`Converted::new`] says by holding no new file. The two lists hold as many items as fit the line, each beside how many there are.

use std::num::NonZeroU32;

use pointer::Pointer;
use schemars::JsonSchema;
use serde::Serialize;

use crate::LeafResult;

/// What `convert` gives (converting §2): the file that it read, what that file is, and, where the file is of the old format, the new file with what may mean something else in it and what was left as it stood. A file of this format is converted no further: its result holds `from` and `what` alone, and nothing was written.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Converted {
    /// The file that was read, as the system resolves it, carried as a line carries a path (command line §10 item 3).
    pub from: String,
    /// What that file is.
    pub what: ConvertedWhat,
    /// The new file, where the file that was read is of the old format.
    #[serde(flatten)]
    pub new: Option<NewFile>,
}

/// The new file that `convert` wrote of a file of the old format, with what converting has to say of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct NewFile {
    /// The new file, as the system resolves it, carried as a line carries a path (command line §10 item 3); left out where the file that was read is of this format, as every member below is.
    pub to: String,
    /// What may mean something else in the new file than it meant in the old (converting §4), in the order of the old file, as many items as fit the line.
    pub changes: Vec<ConvertedChange>,
    /// How many changes there are, in all.
    pub changes_count: u32,
    /// What was left as it stood (converting §1), in the order of the old file, as many items as fit the line.
    pub left: Vec<ConvertedLeft>,
    /// How many things were left, in all.
    pub left_count: u32,
    /// For each line of the new file, in their order, the line of the old file that it came from, and 0 for a line that came from none: with `--out` alone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lines: Option<Vec<u32>>,
}

impl LeafResult for Converted {
    const SCHEMA: &'static str = "results.v1.json#/$defs/Converted";
}

/// What a file that `convert` is given is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(inline)]
pub enum ConvertedWhat {
    /// A document (document §1).
    Document,
    /// A scenario (scenario §1).
    Scenario,
}

/// A thing that may mean something else in the new file than it meant in the old (converting §4).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(inline)]
pub struct ConvertedChange {
    /// The word of the change, of the first table of converting §4.
    pub change: ChangeWord,
    /// The line of the old file at which the thing stands, counted from 1; left out where the old file holds nothing of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<NonZeroU32>,
    /// Where the thing stands in the old file; left out where the old file holds nothing of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pointer: Option<Pointer>,
    /// The id of the node that the old scenario gives no stub, where the item is about one (converting §6).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node: Option<String>,
}

/// The words of a change, in the order of the first table of converting §4.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(inline)]
pub enum ChangeWord {
    /// A field that this format has none for, and whose row says that it goes.
    Dropped,
    /// An `if_else` node, which became a `switch`.
    ChoiceRewritten,
    /// A path's index written `[0]`, which the old engine read as a key, and which reads the item here.
    IndexReads,
    /// A value written as a text that is nothing but a `$.` path, which became the expression that reads it.
    TextRead,
    /// A template in a field that takes an expression and no template, which became an expression that joins its texts and its reads.
    TemplateJoined,
    /// A template in a field of which converting does not know what it takes, whose text stands.
    TemplateKept,
    /// Of a scenario, a node with no stub under an `on_unstubbed` whose meaning for it this format does not keep, or a process's stub that closes on `completed` with no payload.
    AnsweredOtherwise,
}

/// A thing of the old file that was left as it stood (converting §1).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(inline)]
pub struct ConvertedLeft {
    /// The line of the old file at which the thing stands, counted from 1.
    pub line: NonZeroU32,
    /// Where the thing stands in the old file.
    pub pointer: Pointer,
    /// What was left.
    pub what: LeftWhat,
}

/// What a thing that was left as it stood is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(inline)]
pub enum LeftWhat {
    /// A node or a trigger to whose type converting §3 gives no kind.
    Kind,
    /// A guard written as a text.
    Guard,
    /// A field that the object which holds it does not have in this format.
    Field,
    /// A value in a form that this format does not have for its place.
    Value,
}
