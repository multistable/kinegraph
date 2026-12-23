// SPDX-License-Identifier: Apache-2.0
//! One case of the suite: a document with the manifests beside it, the event that starts its run, how each attempt is answered, and what the run must give.

use std::collections::BTreeMap;
use std::num::NonZeroU32;

use graphs::Name;
use runs::Settled;
use serde_json::Value;

use super::Observed;

/// One case of the suite. The run's id, its space and the instant at which it starts are the driver's to choose: none of them is compared.
#[derive(Clone, Debug, PartialEq)]
pub struct Case {
    /// The case's name, which [`super::Broken`] gives.
    pub name: &'static str,
    /// The text of the workflow's document, which has one trigger.
    pub document: &'static str,
    /// The text of each manifest of a kind that the document names and the engine does not hold, in the order of their kinds.
    pub manifests: &'static [&'static str],
    /// The event that starts the run, from its one trigger.
    pub event: Value,
    /// How the attempts of each node's job are answered: as [`Case::answer`] says.
    pub answers: BTreeMap<Name, Vec<Settled>>,
    /// What the run must give.
    pub expected: Observed,
}

impl Case {
    /// Returns how attempt `attempt` of `node`'s job is answered: the answer at its place in the node's list, counted from 1, or the last where the list is shorter; none where the case answers no attempt of `node`, which no case asks for.
    #[must_use]
    pub fn answer(&self, node: &Name, attempt: NonZeroU32) -> Option<&Settled> {
        let answers = self.answers.get(node)?;
        let place = usize::try_from(attempt.get() - 1).unwrap_or(usize::MAX);
        answers.get(place).or_else(|| answers.last())
    }
}
