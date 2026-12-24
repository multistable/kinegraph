// SPDX-License-Identifier: Apache-2.0
//! One case of the suite: a document with the manifests beside it, the event that starts its run, how each attempt settles, and what the run must give.

use std::collections::BTreeMap;
use std::num::NonZeroU32;

use check::Graph;
use graphs::Name;
use runs::Settled;
use serde_json::Value;

use super::Observed;

/// One case of the suite. The run's id, its space and the instant at which it starts are the driver's to choose: none of them is compared. So no case's document reads `run.id`, `run.revision`, `space` or `now` into a payload or the output, since each is compared as it stands.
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
    /// How the attempts of each node's job settle: as [`Case::settlement`] says.
    pub settlements: BTreeMap<Name, Vec<Settled>>,
    /// What the run must give.
    pub expected: Observed,
}

impl Case {
    /// Returns how attempt `attempt` of `node`'s job settles: the settlement at its place in the node's list, counted from 1, or the last where the list is shorter, as a stand-in's `attempts` are read (scenario §2); none where the case settles no attempt of `node`, which no case asks for.
    #[must_use]
    pub fn settlement(&self, node: &Name, attempt: NonZeroU32) -> Option<&Settled> {
        let settlements = self.settlements.get(node)?;
        let place = usize::try_from(attempt.get() - 1).unwrap_or(usize::MAX);
        settlements.get(place).or_else(|| settlements.last())
    }

    /// Returns the graph that [`graph_of`] gives of the case's document and its manifests.
    #[must_use]
    pub fn graph(&self) -> Option<Graph> {
        graph_of(self.document, self.manifests)
    }
}

/// Returns the graph that the check makes of `document`, beside a lock file that holds `manifests`; none where the check refuses either.
#[must_use]
pub fn graph_of(document: &str, manifests: &[&str]) -> Option<Graph> {
    let lock = format!(r#"{{"lock": 1, "kinds": [{}]}}"#, manifests.join(", "));
    let lock = check::check_lock_file(&check::parse(&lock, None).ok()?).ok()?;
    check::check(&check::parse(document, None).ok()?, &lock).ok()
}
