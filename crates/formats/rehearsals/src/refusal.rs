// SPDX-License-Identifier: Apache-2.0
//! The refusal of a scenario that does not fit its document (scenario §6): each thing that does not fit, with a JSON Pointer into the scenario. Nothing is rehearsed.
//!
//! Each thing is one of a closed set, one case for each way that the page's five items name, under the member `reason`. Of item 5, an expectation of a message edge that the document does not have comes with the first message edge that this build carries out. The types are written, never read here.

use graphs::Finding;
use pointer::Pointer;
use runs::Violation;
use schemars::JsonSchema;
use serde::Serialize;

/// The refusal of a scenario (scenario §6): each thing in it that does not fit, at least one, in the order of their places in the scenario.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ScenarioRefusal {
    /// Each thing that does not fit.
    #[schemars(length(min = 1))]
    pub unfit: Vec<Unfit>,
}

/// One thing in a scenario that does not fit its document (scenario §6), by its reason, written under the member `reason`, with a JSON Pointer (RFC 6901) into the scenario.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum Unfit {
    /// Item 1: the scenario is not the object that §1 states, or a field holds what the page does not allow there, as the violation says (types §2.5). Its `at` is the violation's.
    Form {
        /// What does not pass, and where in the scenario.
        violation: Violation,
    },
    /// Item 2: the document that `document` names cannot be read.
    DocumentUnread {
        /// `/document`.
        at: Pointer,
    },
    /// Item 2: the check refuses the document, beside its project's lock file (manifest §5).
    DocumentRefused {
        /// `/document`.
        at: Pointer,
        /// The check's findings, each with a pointer into the document, the lock file or a manifest that it is of (types §3).
        findings: Vec<Finding>,
    },
    /// Item 3: the scenario names no trigger, and the document has several.
    NoTrigger {
        /// The scenario's root, where `trigger` is missing.
        at: Pointer,
    },
    /// Item 3: `trigger` names a trigger that the document does not have.
    TriggerUnknown {
        /// `/trigger`.
        at: Pointer,
    },
    /// Item 4: a stand-in is for a node that the document does not have.
    NodeUnknown {
        /// The stand-in, under `/stand_ins`.
        at: Pointer,
    },
    /// Item 4: a stand-in is for a node whose work the machine does itself, which takes none (§2).
    StandInNotTaken {
        /// The stand-in, under `/stand_ins`.
        at: Pointer,
    },
    /// Item 4: a stand-in is an effect's, an answer or `attempts`, where its node stays open, or a process's or a call's, `emits`, where its node settles once.
    StandInOfAnotherNode {
        /// The stand-in, under `/stand_ins`.
        at: Pointer,
    },
    /// Item 4: an emission names a port that its node does not have.
    PortUnknown {
        /// The emission's `port`.
        at: Pointer,
    },
    /// Item 4: an `output` or a `payload` does not pass the schema of the port that it is for, as the check works that schema out for the node (types §2.2).
    PayloadViolated {
        /// The `output` or the `payload`.
        at: Pointer,
        /// What does not pass, and where in the payload.
        violation: Violation,
    },
    /// Item 4: an attempt's `error` names an error type that an attempt of its node cannot fail with, or holds details that do not pass (errors §5).
    ErrorNotStated {
        /// The `error`.
        at: Pointer,
        /// Where the details do not pass, the violation, with its place in the error; none where the error type is not one that the node can fail with.
        #[serde(skip_serializing_if = "Option::is_none")]
        violation: Option<Violation>,
    },
    /// Item 5: an expectation names a node that the document does not have.
    ExpectedNodeUnknown {
        /// The entry's `node`.
        at: Pointer,
    },
    /// Item 5: an expectation names a port that its node does not have.
    ExpectedPortUnknown {
        /// The entry's `port`.
        at: Pointer,
    },
}
