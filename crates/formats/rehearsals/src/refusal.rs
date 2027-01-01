// SPDX-License-Identifier: Apache-2.0
//! The refusal of a scenario that does not fit its document (scenario §6): each thing that it finds, by its reason. Nothing is rehearsed.
//!
//! Each thing is of one reason, under the member `reason`, of those that this build writes, a set that a later build may add to (versions §2); a reason that two items share, a node or a port that the document does not have, is one reason, its `at` telling which. Every reason but `file_refused` and `malformed` carries an `at`, a JSON Pointer into the scenario: the check's findings say where each is, and a malformed scenario's place is its violation's. The types are written, never read here.

use graphs::Finding;
use own_members::own_members_only;
use pointer::Pointer;
use runs::Violation;
use schemars::JsonSchema;
use serde::Serialize;

/// The refusal of a scenario (scenario §6): what the first of the page's items that the scenario does not meet finds, as the page holds a scenario to them in their order. So a refusal holds the reasons of one item, or those of items 3 to 5, which are read together. Of item 1 it holds one: `file_refused`, with the check's findings of the file, or `malformed`, with the one violation that describes the scenario as a value. Of item 2 it holds one: `document_unreadable` or `document_refused`. Of items 3 to 5 it holds each thing, in the order of the scenario's fields (§1): within an object that the page states, in the order of its fields; a list's entries in the list's order; and stand-ins in the order of their nodes' ids, compared byte by byte. `trigger_not_named` stands where `trigger` would.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ScenarioRefusal {
    /// What the refusal finds, each by its reason, at least one, in the order above.
    #[schemars(length(min = 1))]
    pub reasons: Vec<Unfit>,
}

/// One thing that a scenario's refusal finds (scenario §6), by its reason, written under the member `reason`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "reason", rename_all = "snake_case")]
#[schemars(transform = own_members_only)]
pub enum Unfit {
    /// Item 1: no value can be read from the scenario's file, as the check reads one (§1, bounds §1): it is not JSON, names a key twice in one object, nests deeper than a file may, or writes a number that no double holds. Each finding says where, so the reason has no `at` of its own.
    FileRefused {
        /// The check's findings of the file, as it parses one, at least one (types §3).
        #[schemars(length(min = 1))]
        findings: Vec<Finding>,
    },
    /// Item 1: the scenario is not the object that §1 states, or a field holds what the page does not allow there. It holds the one violation that describes the scenario as a value: the validator's first, as every point of entry holds a value (types §2.5); or, of a value that passes the schema, one of two that the schema cannot state: the one at `/at` where it names no instant, a day that the calendar does not have, an hour past 23, or a minute or a second past 59, a leap second among them (types §2.6); and then the one at the payload of the first message of `arrivals` whose payload is past a value's bound (bounds §1). Its place is the violation's.
    Malformed {
        /// What does not pass, and where in the scenario.
        violation: Violation,
    },
    /// Item 2: the document that `document` names cannot be read.
    DocumentUnreadable {
        /// `/document`.
        at: Pointer,
    },
    /// Item 2: the check refuses the document, beside the lock file of the document's own folder (manifest §5).
    DocumentRefused {
        /// `/document`.
        at: Pointer,
        /// The check's findings, at least one, each with a pointer into the document, the lock file or a manifest that it is of (types §3).
        #[schemars(length(min = 1))]
        findings: Vec<Finding>,
    },
    /// Item 3: the scenario names no trigger, and the document has several.
    TriggerNotNamed {
        /// The scenario's root, where `trigger` is missing.
        at: Pointer,
    },
    /// Item 3: `trigger` names a trigger that the document does not have.
    UnknownTrigger {
        /// `/trigger`.
        at: Pointer,
    },
    /// Items 4 and 5: a stand-in is for a node that the document does not have, or an expectation names one.
    UnknownNode {
        /// The stand-in, under `/stand_ins`, or the expectation's `node`.
        at: Pointer,
    },
    /// Item 4: a stand-in is for a node that takes none: an approval node, which an arrival answers, or one whose work the machine does itself (§2).
    StandInNotTaken {
        /// The stand-in, under `/stand_ins`.
        at: Pointer,
    },
    /// Item 4: a stand-in has the shape of another kind of node: an answer or `attempts` for a node that stays open, or `emits` for one that settles once.
    StandInOfAnotherShape {
        /// The stand-in, under `/stand_ins`.
        at: Pointer,
    },
    /// Items 4 and 5: an emission, or an expectation, names a port that its node does not have.
    UnknownPort {
        /// The emission's or the expectation's `port`.
        at: Pointer,
    },
    /// Item 5: an expectation names a message edge that the document does not have.
    UnknownEdge {
        /// The expectation's `edge`.
        at: Pointer,
    },
    /// Item 4: an `output` or a `payload` does not pass the schema of the port that it is for, as the check works that schema out for the node (types §2.2), or a value's bound (bounds §1).
    PayloadRefused {
        /// The `output` or the `payload`.
        at: Pointer,
        /// What does not pass, and where in the payload.
        violation: Violation,
    },
    /// Item 4: an attempt's `error` names an error type that an attempt of its node cannot fail with, holds details that do not pass, or says of another attempt what the row of its error type does not (scenario §2, errors §5).
    ErrorRefused {
        /// The `error`.
        at: Pointer,
        /// The violation, with its place in the error, where the details do not pass or the error does not say of another attempt what its row says; none where the error type is not one that the node can fail with.
        #[serde(skip_serializing_if = "Option::is_none")]
        violation: Option<Violation>,
    },
}
