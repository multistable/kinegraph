// SPDX-License-Identifier: Apache-2.0
//! A rehearsal's pure core (`docs/spec/rehearsals.md`, `docs/spec/scenario.md`): the reader of a scenario, and the rehearsal.
//!
//! [`read`] reads a scenario's file: as the check reads a file, then held to the scenario's published schema, then by its type, [`Scenario`](rehearsals::Scenario) (scenario §1, §6 item 1). [`fit`] holds what it read to its document: the document checked beside the lock file of its own folder (item 2), then what the scenario names, its trigger, its stand-ins and its expectations, each held to the checked graph (items 3 to 5). Each gives the scenario's refusal where the scenario does not fit, of the first item that it does not meet, or a fault of the program's own ([`NotRead`]). What fits holds its document's revision, the checked graph with the manifests of the kinds that it names ([`Fitted`]).
//!
//! [`rehearse`] runs a scenario that fits on the machine, as a runner runs one, with the clock that it holds and the scenario's stand-ins in place of a node's work, and gives what a rehearsal gives ([`Rehearsed`](rehearsals::Rehearsed)), or what this build does not carry out, or a fault ([`NotRehearsed`]). [`rehearse_steps`] gives it with the steps that the rehearsal made ([`Steps`]), each occurrence given to the machine with its instant and the commands that its step asked for ([`StepMade`]).
//!
//! Everything here takes values and gives values: the texts that a rehearsal reads are handed to it, and it reads no clock, draws nothing at random and opens no connection.

mod reader;
mod rehearse;

pub use reader::{Beside, Fault, Fitted, NotRead, fit, read};
pub use rehearse::{NotRehearsed, StepMade, Steps, Uncarried, rehearse, rehearse_steps};
