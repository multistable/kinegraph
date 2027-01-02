// SPDX-License-Identifier: Apache-2.0
//! The entries of `test`'s two refusals (command line §5, §8): of `scenario_refused`, a scenario that does not fit its document; of `not_passed`, a scenario that was rehearsed and does not pass. Each names its scenario by the path of its file, as the system resolves it, since two files may hold one name and a scenario that cannot be read gives none.
//!
//! An entry of `not_passed` holds what the rehearsal gave (scenario §6) but the run's record and what its arrivals were answered: how it stopped, with the node or the refusal that stands beside that, and its differences. The types are written, never read here.

use graphs::Name;
use own_members::own_members_only;
use rehearsals::{Difference, Rehearsed, ScenarioName, Unfit};
use runs::StartRefusal;
use schemars::JsonSchema;
use serde::Serialize;

/// An entry of `scenario_refused`'s `scenarios`: a scenario that does not fit its document, so none is rehearsed (command line §8).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct RefusedScenario {
    /// The path of the scenario's file, as the system resolves it.
    pub file: String,
    /// The scenario's name. It is left out where item 1 of scenario §6 refuses the scenario, since no name was read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scenario: Option<ScenarioName>,
    /// Each thing that does not fit, at least one, as scenario §6 states a scenario's refusal.
    #[schemars(length(min = 1))]
    pub reasons: Vec<Unfit>,
}

/// An entry of `not_passed`'s `scenarios`: a scenario that was rehearsed and does not pass (command line §8, scenario §6), by its file, with how its rehearsal stopped, written under the member `stopped`, and its differences.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[serde(tag = "stopped", rename_all = "snake_case")]
#[schemars(transform = own_members_only)]
pub enum NotPassedScenario {
    /// The run ended, and the expectations were read against its record.
    Ended {
        /// The path of the scenario's file, as the system resolves it.
        file: String,
        /// The scenario's name.
        scenario: ScenarioName,
        /// Each way in which what happened is not what was expected, in the order of the expectations.
        differences: Vec<Difference>,
    },
    /// The run is live, and nothing more is due. The expectations were read against its record.
    Waiting {
        /// The path of the scenario's file, as the system resolves it.
        file: String,
        /// The scenario's name.
        scenario: ScenarioName,
        /// Each way in which what happened is not what was expected, in the order of the expectations.
        differences: Vec<Difference>,
    },
    /// The machine asked for the work of a node that has neither a stand-in nor an example. The rehearsal compared nothing.
    Unanswered {
        /// The path of the scenario's file, as the system resolves it.
        file: String,
        /// The scenario's name.
        scenario: ScenarioName,
        /// The node whose work was asked for.
        node: Name,
        /// None, since the rehearsal compared nothing.
        differences: [Difference; 0],
    },
    /// The start was refused (starts §2). The rehearsal compared nothing.
    Refused {
        /// The path of the scenario's file, as the system resolves it.
        file: String,
        /// The scenario's name.
        scenario: ScenarioName,
        /// The step at which the start was refused, and its violation, as a start's refusal says both (starts §2).
        refusal: StartRefusal,
        /// None, since the rehearsal compared nothing.
        differences: [Difference; 0],
    },
}

impl NotPassedScenario {
    /// Returns the entry of the scenario whose file is `file`, made from what its rehearsal gave, `rehearsed`, without the run's record.
    #[must_use]
    pub fn of(file: String, rehearsed: Rehearsed) -> Self {
        match rehearsed {
            Rehearsed::Ended {
                scenario,
                arrivals: _,
                record: _,
                differences,
            } => Self::Ended {
                file,
                scenario,
                differences,
            },
            Rehearsed::Waiting {
                scenario,
                arrivals: _,
                record: _,
                differences,
            } => Self::Waiting {
                file,
                scenario,
                differences,
            },
            Rehearsed::Unanswered {
                scenario,
                node,
                arrivals: _,
                record: _,
                differences,
            } => Self::Unanswered {
                file,
                scenario,
                node,
                differences,
            },
            Rehearsed::Refused {
                scenario,
                refusal,
                arrivals: _,
                differences,
            } => Self::Refused {
                file,
                scenario,
                refusal,
                differences,
            },
        }
    }
}
