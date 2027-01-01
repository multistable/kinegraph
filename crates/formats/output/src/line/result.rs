// SPDX-License-Identifier: Apache-2.0
//! What a leaf gives as its `result`, and the name of the schema that states it (command line §6, §7); and what the program gives where no leaf runs: its version, and the listing (command line §5, §7).
//!
//! A leaf that makes one call gives the call's reply as its result, member for member, so a reply's type is a leaf's result. [`LeafResult`] is implemented here alone, for the program's own results and for each reply type that a leaf gives: this crate already imports each context's crate of the published language, so an implementation in that crate would close a cycle. A reply type stays where it is, and this crate names it as a leaf's result; where a leaf gives a reply in part, the part's type is here, beside the either-or of the two that the leaf names. Each name is a reference as a schema's `$ref` writes one: the file among the published schemas, and after it `#/$defs/<Name>` where the result is a definition in that file. What `convert` gives stands in `converted`. That each names a published schema that the type's value passes is held by `each_leaf_result_names_a_published_schema`.

mod converted;

pub use converted::{
    ChangeWord, Converted, ConvertedChange, ConvertedLeft, ConvertedWhat, LeftWhat, NewFile,
};

use std::collections::BTreeMap;
use std::num::{NonZeroU32, NonZeroU64};

use access::Whoami;
use graphs::{Digest, KindAndVersion, KindName, KindVersion, WorkflowName};
use releases::{Change, DeployReply, Deployment};
use runs::{Instant, MessageReply, ReadReply, RunId, StartReply};
use schemars::JsonSchema;
use serde::Serialize;

use crate::open::add_later_member_case;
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

/// What `runs message` gives: the reply of the call `message` (API §7.1), whole where its line fits, and otherwise its verdict and its violation with `at` and `expected` each cut, which passes the same schema (command line §8, §10 item 5). A line's reader tells the cut from the whole by the line's `result_cut`.
impl LeafResult for MessageReply {
    const SCHEMA: &'static str = "message.v1.json#/$defs/MessageReply";
}

/// What `runs read` and `runs wait` give: the reply of the call `read` (API §7.1), whole where its line fits, and otherwise the record cut to what fits a line (command line §8, §10 item 5). A line's reader tells the cut from the whole by the line's `result_cut`, not by their members, since a later build's reply may hold `counts` too.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum ReadResult {
    /// The reply whole.
    Whole(Box<ReadReply>),
    /// The record cut to what fits a line.
    Cut(CutRecord),
}

impl LeafResult for ReadResult {
    const SCHEMA: &'static str = "results.v1.json#/$defs/ReadResult";
}

/// A run's record cut to what fits a line (command line §8, §10): its number; of its run, where the record holds it, its id, its workflow, its revision, its status and the instants at which it started and ended, none of which holds content of the run's; and how many items each of its lists holds. The whole record is had with `--out`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct CutRecord {
    /// The record's number.
    pub number: NonZeroU64,
    /// Of the run's own fields, the six that a cut record keeps, where the record holds the run's own fields.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run: Option<CutRun>,
    /// How many items each of the record's lists holds, by the list's name.
    pub counts: BTreeMap<String, u64>,
}

/// The six fields of a run that a cut record keeps: its id, its workflow, its revision, its status and the instants at which it started and ended, none of which holds content of the run's (record §2.1).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct CutRun {
    /// The run's id.
    pub run: RunId,
    /// The workflow's name.
    pub workflow: WorkflowName,
    /// The digest of the revision that the run started from (deployments §1).
    pub revision: Digest,
    /// Where the run stands, as the record's `status` writes it: a word of record §2.1, or one that a later build adds (versions §2).
    pub status: String,
    /// The instant at which the run started.
    pub started_at: Instant,
    /// The instant at which the run ended, where it has ended.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<Instant>,
}

/// What `releases plan` gives: the reply of `plan` that holds `changes` (API §7.2), whole where its line fits, and otherwise cut to what fits a line (command line §8, §10 item 5). A line's reader tells the cut from the whole by the line's `result_cut`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum PlanResult {
    /// The reply whole.
    Whole {
        /// The changes that the deployment would make, in the order of their workflows' names (deployments §7).
        changes: Vec<Change>,
    },
    /// The plan cut to what fits a line.
    Cut(CutChanges),
}

impl LeafResult for PlanResult {
    const SCHEMA: &'static str = "results.v1.json#/$defs/PlanResult";
}

/// What `releases deploy` gives: the reply of `deploy` (API §7.2), whole where its line fits, and otherwise cut to what fits a line (command line §8, §10 item 5). A line's reader tells the cut from the whole by the line's `result_cut`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum DeployResult {
    /// The reply whole.
    Whole(DeployReply),
    /// The deployment cut to what fits a line.
    Cut(CutChanges),
}

impl LeafResult for DeployResult {
    const SCHEMA: &'static str = "results.v1.json#/$defs/DeployResult";
}

/// What `releases deployment` gives: the reply of `deployment` (API §7.2), whole where its line fits, and otherwise cut to what fits a line (command line §8, §10 item 5). A line's reader tells the cut from the whole by the line's `result_cut`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum DeploymentResult {
    /// The reply whole.
    Whole(Box<Deployment>),
    /// The deployment cut to what fits a line.
    Cut(CutChanges),
}

impl LeafResult for DeploymentResult {
    const SCHEMA: &'static str = "results.v1.json#/$defs/DeploymentResult";
}

/// A plan or a deployment cut to what fits a line (command line §8, §10): how many of its changes are of each `change`, and of a deployment, its number. The whole is had with `--out`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct CutChanges {
    /// The deployment's number, of a deployment; left out of a plan.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub number: Option<NonZeroU32>,
    /// How many of its changes are of each `change`, by the word as the reply writes it.
    pub counts: BTreeMap<String, u64>,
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
    add_later_member_case(
        schema,
        "Listing",
        "Of a case that a later build adds: a listing of another kind, under the one key that names that kind (command line §7).",
    );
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

/// What `check` gives: how many documents it checked, of which the check refused none (command line §8).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Checked {
    /// How many documents it checked, one at least: a folder that holds none of the files that `check` takes is refused as `no_file` (command line §5).
    pub documents: NonZeroU32,
}

impl LeafResult for Checked {
    const SCHEMA: &'static str = "results.v1.json#/$defs/Checked";
}

/// What `test` gives: how many scenarios it rehearsed, each of which passed (command line §8).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Tested {
    /// How many scenarios it rehearsed, each of which passed.
    pub passed: u32,
}

impl LeafResult for Tested {
    const SCHEMA: &'static str = "results.v1.json#/$defs/Tested";
}

/// What `migrate` gives: the version that it left the store at, and the version that it found the store at (versions §3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Migrated {
    /// The version that the store was left at.
    pub left: u32,
    /// The version that the store was found at: none where no store was there and no move had been made of it, since the store was made here.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub found: Option<u32>,
}

impl LeafResult for Migrated {
    const SCHEMA: &'static str = "results.v1.json#/$defs/Migrated";
}

/// What `kinds lock` gives: the lock file, how many manifests it holds, and whether this invocation wrote it (project §4).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct LockedKinds {
    /// The lock file, as the system resolves it, carried as a line carries a path (command line §10 item 3).
    pub path: String,
    /// How many manifests the lock file holds.
    pub count: u32,
    /// Whether this invocation wrote the lock file: it writes it exactly where `--check` would be refused as `lock_stale`.
    pub written: bool,
}

impl LeafResult for LockedKinds {
    const SCHEMA: &'static str = "results.v1.json#/$defs/LockedKinds";
}

/// What `init` gives: the new project's folder, and the files that it wrote there (project §3).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct WrittenProject {
    /// The new folder, as the system resolves it, carried as a line carries a path (command line §10 item 3).
    pub folder: String,
    /// The paths of the files that it wrote, each from the new folder, in the order of the table of project §3.
    pub files: Vec<String>,
}

impl LeafResult for WrittenProject {
    const SCHEMA: &'static str = "results.v1.json#/$defs/WrittenProject";
}

/// What `kinds list` gives: a page of the manifests that the check holds a document of the folder to, in the order of kind and then of version, each compared as text, and where more are left, or the items asked for do not fit the line, `next`, the kind and version of the last item given, which `--after` takes (project §4).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ListedKinds {
    /// The manifests of the page.
    pub kinds: Vec<ListedKind>,
    /// The kind and version of the last item given, where more are left or the items asked for did not fit the line.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<KindAndVersion>,
}

impl LeafResult for ListedKinds {
    const SCHEMA: &'static str = "results.v1.json#/$defs/ListedKinds";
}

/// An item of `kinds list`: what a manifest says of itself, its digest and where it comes from (project §4).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(inline)]
pub struct ListedKind {
    /// The manifest's `kind`.
    pub kind: KindName,
    /// The manifest's `version`.
    pub version: KindVersion,
    /// The manifest's `shape`.
    pub shape: String,
    /// The manifest's `description`, carried as a line carries a text that the caller gave, whatever the manifest's shape; left out where the manifest holds none that is a text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The manifest's digest (manifest §5).
    pub digest: Digest,
    /// Where the manifest comes from.
    pub from: KindFrom,
}

/// Where a manifest that the check holds a document of a folder to comes from: the build, or the folder's lock file (project §4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(inline)]
pub enum KindFrom {
    /// The build carries it.
    Build,
    /// The folder's lock file holds it.
    Lock,
}

/// What `kinds show` gives: the manifest whole, and beside it its digest and where it comes from; where the manifest does not fit the line, the digest and where it comes from alone, with `result_cut` (project §4).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ShownKind {
    /// The manifest whole, as the check reads it; left out where it does not fit the line, and `--out` gives it whole.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manifest: Option<serde_json::Map<String, serde_json::Value>>,
    /// The manifest's digest (manifest §5).
    pub digest: Digest,
    /// Where the manifest comes from.
    pub from: KindFrom,
}

impl LeafResult for ShownKind {
    const SCHEMA: &'static str = "results.v1.json#/$defs/ShownKind";
}
