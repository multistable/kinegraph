// SPDX-License-Identifier: Apache-2.0
//! What a leaf gives as its `result`, and the name of the schema that states it (command line §6, §7); and what the program gives where no leaf runs: its version, and the listing (command line §5, §7).
//!
//! A leaf that makes one call gives the call's reply as its result, member for member, so a reply's type is a leaf's result. [`LeafResult`] is implemented here alone, for the program's own results and for each reply type that a leaf gives: this crate already imports each context's crate of the published language, so an implementation in that crate would close a cycle. A reply type stays where it is, and this crate names it as a leaf's result. Each name is a reference as a schema's `$ref` writes one: the file among the published schemas, and after it `#/$defs/<Name>` where the result is a definition in that file. That each names a published schema that the type's value passes is held by `each_leaf_result_names_a_published_schema`.

use access::Whoami;
use runs::{ReadReply, StartReply};
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Map, Value, json};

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

/// What `runs start` gives: the reply of the call `start` (API §7.1).
impl LeafResult for StartReply {
    const SCHEMA: &'static str = "start.v1.json#/$defs/StartReply";
}

/// What `runs read` gives: the reply of the call `read` (API §7.1).
impl LeafResult for ReadReply {
    const SCHEMA: &'static str = "read.v1.json#/$defs/ReadReply";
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

/// What the program lists where it is given no word but `--human` or `--verbose`, or positional words that, all of them, spell the first words of paths (command line §7). Its cases are told apart by their one key, `groups` or `leaves`: an object of one member of another name is a listing that a later build gives.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(transform = listing_later)]
pub enum Listing {
    /// Where no word is given: the groups of the tree, in the order of command line §8.
    Groups(Vec<Group>),
    /// Where the first words of paths are given: each leaf whose path opens with them, in the order of the tree.
    Leaves(Vec<LeafItem>),
}

/// Adds to the listing the case of one that a later build gives: an object of one member, named neither `groups` nor `leaves`.
fn listing_later(schema: &mut schemars::Schema) {
    let Some(Value::Array(cases)) = schema.get_mut("oneOf") else {
        return;
    };
    let keys: Map<String, Value> = (cases.iter())
        .filter_map(|case| case.pointer("/required/0").and_then(Value::as_str))
        .map(|key| (key.to_owned(), Value::Bool(false)))
        .collect();
    cases.push(json!({
        "type": "object",
        "title": "ListingLater",
        "description": "Of a case that a later build adds: a listing of another kind, under the one key that names that kind (command line §7).",
        "properties": keys,
        "minProperties": 1,
        "maxProperties": 1,
    }));
}

/// A group of the tree: its first words, in the order of the tree.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Group {
    /// The first words.
    pub first_words: Vec<FirstWord>,
}

/// A first word of the tree, with its one sentence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct FirstWord {
    /// The first word.
    pub word: String,
    /// Its leaf's description, where the word is a leaf's whole path, and otherwise the word's own sentence in the tree.
    pub description: String,
}

/// A leaf, by its path and its description.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct LeafItem {
    /// The leaf's path.
    pub path: String,
    /// What the leaf does, as an order, in one sentence.
    pub description: String,
}

impl LeafResult for Listing {
    const SCHEMA: &'static str = "results.v1.json#/$defs/Listing";
}

/// What `migrate` gives: the version that it left the store at, and the version that it found the store at (versions §3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Migrated {
    /// The version that the store was left at.
    pub left: u32,
    /// The version that the store was found at: none where no file was there and no move had been made of it, since the store was made here.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub found: Option<u32>,
}

impl LeafResult for Migrated {
    const SCHEMA: &'static str = "results.v1.json#/$defs/Migrated";
}
