// SPDX-License-Identifier: Apache-2.0
//! One case of the suite: a document with the manifests beside it, the event that starts its run, how each attempt settles, the messages that the run is handed and where, and what the run must give.

use std::collections::BTreeMap;
use std::num::NonZeroU32;

use check::Graph;
use graphs::Name;
use runs::{Message, Settled};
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
    /// The messages that the run is handed, in the order in which it is handed them, which is that of their places.
    pub sending: Vec<Sending>,
    /// What the run must give.
    pub expected: Observed,
}

/// A message that a case hands its run.
#[derive(Clone, Debug, PartialEq)]
pub struct Sending {
    /// Where the run is as it is handed the message.
    pub at: Place,
    /// The message.
    pub message: Message,
}

/// Where a run is as its case hands it a message, in the order in which a run comes to each. A driver hands each message once the one before it was answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The run's start is written, and its first step is not made: its record is `pending`. No case hands a run two messages here, since none is answered before that step.
    Pending,
    /// The run's first step is made, and no timer of the run's has fired.
    Open,
    /// The first attempt that the run asked for is at work: it was handed out, and has not settled.
    AtWork,
    /// A step has ended the run. Its runner need not be done with it: the Temporal runner's program then waits for the last write of the run's record.
    Ended,
}

impl Case {
    /// Returns how attempt `attempt` of `node`'s job settles: the settlement at its place in the node's list, counted from 1, or the last where the list is shorter, as a stand-in's `attempts` are read (scenario §2); none where the case settles no attempt of `node`, which no case asks for.
    #[must_use]
    pub fn settlement(&self, node: &Name, attempt: NonZeroU32) -> Option<&Settled> {
        let settlements = self.settlements.get(node)?;
        let place = usize::try_from(attempt.get() - 1).unwrap_or(usize::MAX);
        settlements.get(place).or_else(|| settlements.last())
    }

    /// Returns each message that the case hands its run at `place`, in their order.
    pub fn sent_at(&self, place: Place) -> impl Iterator<Item = &Message> {
        (self.sending.iter())
            .filter(move |sending| sending.at == place)
            .map(|sending| &sending.message)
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
