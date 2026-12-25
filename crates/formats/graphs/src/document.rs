// SPDX-License-Identifier: Apache-2.0
//! A workflow's document: the one file that states a workflow, its nodes, its edges and its message edges (document §1 to §3).
//!
//! Every object is exact: it takes the fields named here and no other, as the document page says of every field: one that nothing reads is refused. What a kind takes stands under a node's `with`, which its manifest states, so that object is loose here: it takes any key but `$expr`, which would make it an expression (document §4).

use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Map, Value as Json};

use access::ConnectionName;

use crate::bounds::{
    LEAST_FACTOR, LEAST_FIRST_SECONDS, LEAST_HOLD_SECONDS, MOST_HOLD_SECONDS, MOST_LABEL_CHARACTERS,
};
use crate::{Guard, KindAndVersion, Name, Object, One, Value, WorkflowName};

/// A workflow, as one file states it (document §1).
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct Document {
    /// The version of this format, which is `1`.
    pub kinegraph: One,
    /// The workflow's name in its space.
    pub name: WorkflowName,
    /// What the workflow is for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The schema of a run's input (document §5).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_schema: Option<Map<String, Json>>,
    /// The nodes, in the order in which a step's commands come (document §2).
    #[schemars(length(min = 1))]
    pub nodes: Vec<Node>,
    /// The edges (document §3).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edges: Option<Vec<Edge>>,
    /// The message edges (document §3).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub messages: Option<Vec<MessageEdge>>,
    /// What a run that completes returns: a value, with an expression at any position (document §6). Left out, an empty object.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output: Option<Value>,
}

/// A node of a document (document §2).
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct Node {
    /// The node's name in its document.
    pub id: Name,
    /// The node's kind and its version.
    pub kind: KindAndVersion,
    /// A short name for people.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(length(max = MOST_LABEL_CHARACTERS))]
    pub label: Option<String>,
    /// What the node is for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// How the node decides from its in-edges whether to fire. A collect and a receive take none. Any other node with more than one in-edge names it, and left out on one with one in-edge or none, `all_success`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub join: Option<Join>,
    /// The node's own guard (document §4). A collect and a receive take none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when: Option<Guard>,
    /// What a failure of the node does to the run. Left out, `fail_run`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub on_error: Option<OnError>,
    /// How the node's work is tried again, where its kind's work is done in attempts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry: Option<Retry>,
    /// How long one attempt may take, in seconds, where the kind's work is done in attempts. Left out, what the manifest says, and 60 where it says nothing.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1))]
    pub timeout_seconds: Option<u32>,
    /// The name of the connection that the node acts under, or listens on, where its kind's manifest takes one (providers §3).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub connection: Option<ConnectionName>,
    /// The node's configuration: what its kind takes, as the kind's manifest states it. A field holds an expression where the manifest marks it as taking one, and a guard where the kind takes one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub with: Option<Object<Value>>,
}

/// How a node decides from the states of its in-edges whether to fire (foundations §2.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Join {
    /// Every in-edge is taken.
    AllSuccess,
    /// No in-edge failed, and at least one is taken.
    NoneFailedMinOneSuccess,
    /// Always.
    AllDone,
    /// At least one in-edge is taken.
    AnySuccess,
    /// At least one in-edge failed.
    AnyFailed,
    /// Every in-edge failed, and there is at least one.
    AllFailed,
}

impl Join {
    /// Every join, in the order of foundations §2.2's table.
    pub const ALL: [Self; 6] = [
        Self::AllSuccess,
        Self::NoneFailedMinOneSuccess,
        Self::AllDone,
        Self::AnySuccess,
        Self::AnyFailed,
        Self::AllFailed,
    ];

    /// The join of a node that leaves `join` out, where it may: `all_success` (document §2). A node may where it has one in-edge or none and is no collect or receive, which take no join.
    pub const LEFT_OUT: Self = Self::AllSuccess;

    /// Returns the join's word, as a node's `join` writes it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::AllSuccess => "all_success",
            Self::NoneFailedMinOneSuccess => "none_failed_min_one_success",
            Self::AllDone => "all_done",
            Self::AnySuccess => "any_success",
            Self::AnyFailed => "any_failed",
            Self::AllFailed => "all_failed",
        }
    }

    /// Returns the join that `text` names, or none where it is none of the six words.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_graphs::Join;
    ///
    /// assert_eq!(Join::written("any_success"), Some(Join::AnySuccess));
    /// assert_eq!(Join::written("one_success"), None);
    /// ```
    #[must_use]
    pub fn written(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|join| join.word() == text)
    }
}

/// What a node's failure does to its run (foundations §2.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OnError {
    /// The failure fails the run.
    FailRun,
    /// The node answers for its own failure, which then does not fail the run: a firing that failed or, where the node stays open, a closing on its `failed` port. Where the node settles once, an edge may leave its `error` port: where the firing failed, that edge is taken if its guard holds, and the node's other edges are not taken (foundations §2.2, §2.3).
    Continue,
}

impl OnError {
    /// Both words of `on_error`, in the order of document §2's row.
    pub const ALL: [Self; 2] = [Self::FailRun, Self::Continue];

    /// What a node's failure does where the node leaves `on_error` out: `fail_run` (document §2).
    pub const LEFT_OUT: Self = Self::FailRun;

    /// Returns the word, as a node's `on_error` writes it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::FailRun => "fail_run",
            Self::Continue => "continue",
        }
    }

    /// Returns what `text` says that a node's failure does, or none where it is neither of the two words.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_graphs::OnError;
    ///
    /// assert_eq!(OnError::written("continue"), Some(OnError::Continue));
    /// assert_eq!(OnError::written("ignore"), None);
    /// ```
    #[must_use]
    pub fn written(text: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|on_error| on_error.word() == text)
    }
}

/// How a node's work is tried again (document §2). A field that is left out takes what the kind's manifest says, and where it says nothing, the value that the document page gives.
#[derive(Clone, Debug, Default, PartialEq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct Retry {
    /// How many attempts the work gets. `1` means that it is never tried again.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1))]
    pub attempts: Option<u32>,
    /// The wait before the second attempt, in seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    // `number::json` writes each least as a whole number where it is one: `0`, never `0.0`.
    #[schemars(range(min = number::json(LEAST_FIRST_SECONDS)))]
    pub first_seconds: Option<f64>,
    /// What each later wait is multiplied by.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = number::json(LEAST_FACTOR)))]
    pub factor: Option<f64>,
    /// The types of error after which no further attempt is made.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub non_retryable_error_types: Option<Vec<String>>,
    /// What follows the last failed attempt.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exhausted: Option<Exhausted>,
    /// How long a held firing waits for a person, in seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = LEAST_HOLD_SECONDS, max = MOST_HOLD_SECONDS))]
    pub hold_seconds: Option<u32>,
}

/// What follows the last failed attempt of a node's work (document §2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Exhausted {
    /// The firing fails.
    Fail,
    /// The firing becomes a held firing, which waits for a person.
    Hold,
}

impl Exhausted {
    /// Both words of `exhausted`, in the order of document §2's row.
    pub const ALL: [Self; 2] = [Self::Fail, Self::Hold];

    /// What follows the last failed attempt where both the node and its kind's manifest leave `exhausted` out: `fail` (document §2).
    pub const LEFT_OUT: Self = Self::Fail;

    /// Returns the word, as a retry's `exhausted` writes it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Fail => "fail",
            Self::Hold => "hold",
        }
    }

    /// Returns what `text` says follows the last failed attempt, or none where it is neither of the two words.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_graphs::Exhausted;
    ///
    /// assert_eq!(Exhausted::written("hold"), Some(Exhausted::Hold));
    /// assert_eq!(Exhausted::written("retry"), None);
    /// ```
    #[must_use]
    pub fn written(text: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|exhausted| exhausted.word() == text)
    }
}

/// An edge: from a port of one node to another node (document §3). Its `from`, `port` and `to` name it.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct Edge {
    /// The id of the node whose port the edge leaves.
    pub from: Name,
    /// That port. Left out, `main`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<Name>,
    /// The id of the node that the edge enters.
    pub to: Name,
    /// The edge's guard (document §4).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when: Option<Guard>,
}

/// A message edge: from a port to a call node, whose called run it sends a message (document §3).
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct MessageEdge {
    /// The message edge's name in its document.
    pub id: Name,
    /// The id of the node whose port sends.
    pub from: Name,
    /// That port. Left out, `main`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<Name>,
    /// The id of a call node.
    pub to: Name,
    /// The name of a receive that the called workflow offers.
    pub receive: Name,
    /// The message's payload, as a value (document §4). Left out, null.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload: Option<Value>,
    /// The message edge's guard (document §4).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when: Option<Guard>,
}
