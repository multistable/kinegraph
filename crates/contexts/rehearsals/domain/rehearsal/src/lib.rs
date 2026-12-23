// SPDX-License-Identifier: Apache-2.0
//! A rehearsal's pure core (`docs/spec/rehearsals.md`, `docs/spec/scenario.md`): the reader of a scenario.
//!
//! [`read`] reads a scenario's file: as the check reads a file, then held to the scenario's published schema, then by its type, [`Scenario`](rehearsals::Scenario) (scenario §1, §6 item 1). [`fit`] holds what it read to its document: the document checked beside its project's lock file (item 2), then what the scenario names, its trigger, its stand-ins and its expectations, each held to the checked graph (items 3 to 5). Each gives the scenario's refusal where the scenario does not fit, of the first item that it does not meet, or a fault of the program's own ([`NotRead`]).
//!
//! Everything here takes values and gives values: the texts that a rehearsal reads are handed to it, and it reads no clock, draws nothing at random and opens no connection.

mod reader;

pub use reader::{Beside, Fault, Fitted, NotRead, fit, read};
