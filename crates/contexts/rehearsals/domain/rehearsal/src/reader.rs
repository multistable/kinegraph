// SPDX-License-Identifier: Apache-2.0
//! The reader of a scenario (scenario §6): what a scenario's file holds, read, and held to its document by the page's five items in their order.
//!
//! A scenario that does not fit is refused with what the first item that it does not meet finds: of item 1 the check's findings of the file or the one violation that describes the scenario as a value, of item 2 that its document cannot be read or the check's findings of it, and of items 3 to 5, which are read together, each thing in the page's order. Nothing is refused for what this build does not carry out: that is the rehearsal's to answer.

mod document;
mod failure;
mod file;
mod named;
mod stand_ins;

use deployments::Revision;
use graphs::Name;
use machine::NotApplied;
use rehearsals::{Scenario, ScenarioRefusal, Unfit};
use runs::NotMade;
use validator::Unread;

pub use document::Beside;
pub use file::read;

/// Why a scenario is not read: it does not fit, or the program met a fault of its own.
#[derive(Clone, Debug, PartialEq)]
pub enum NotRead {
    /// The scenario does not fit (scenario §6): its refusal, which says what the first item that it does not meet finds.
    Refused(ScenarioRefusal),
    /// The program met a fault of its own, which the scenario's author cannot mend, so nothing of it is told to them.
    Fault(Fault),
}

/// A fault of the program's own as it reads or rehearses a scenario: what is said of it is for whoever mends the program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    /// The validator did not read the scenario's published schema.
    SchemaUnread(Unread),
    /// A scenario that passes its schema was not read by its type: the reading's own words. No input is known to reach it. The schema and the type are two statements, and the type has readers of its own (of the version, a value written `null`, an instant, a name and a wait), so a change to one that the other does not follow would.
    NotReadByItsType(String),
    /// The reader's judges and the format's disagree on an error that the engine makes: a stand-in's `error`, of a type that a failure that the engine made may name, whose details [`machine::details_violated`] passes, was refused all the same, for its type or its details, by what builds such a failure ([`runs::Made::new`]), which says why. No input is known to reach it. A kind states no type that the engine makes (manifest §7, item 11), so the machine holds such an error's details to the schema that errors §3.1 states of them, and details that pass it, none or a violation, read as a violation and are written back as they stand. `the_machine_and_a_made_failure_agree_on_its_details` holds the two judges to each other.
    NotMade(NotMade),
    /// The revision did not take the checked graph of the document that the check parsed just now ([`deployments::NotItsDocument`]): the two are one document's, so no input is known to reach it.
    NotItsRevision,
    /// The rehearsal's own word for a field that a scenario leaves out, its space or its instant, is not read as one (scenario §1). The words are the page's, so no input is known to reach it.
    LeftOut,
    /// The machine did not apply an occurrence that the rehearsal gave it, for another reason than what this build does not carry out (machine §1): the rehearsal gives a start first and once, and every other occurrence to the run of the revision that the start started, so no input is known to reach it.
    NotApplied(NotApplied),
    /// A node's stand-in, asked for an attempt at its work, holds no answer for one: it is a list of emissions, or a list of no attempts. The reader refuses either (scenario §2, §6 item 4), so no input is known to reach it.
    NoAnswer {
        /// The node whose attempt was asked for.
        node: Name,
    },
    /// The run is live and nothing more is due, which is the rehearsal's way of stopping as `waiting` (scenario §6). No node that this build carries out leaves a run so: every timer and every attempt is due at an instant, and the machine ends a run in the step that leaves it with neither open. So no input is known to reach it, and `waiting` comes with the first node that does.
    NothingDue,
}

impl NotRead {
    /// Returns the refusal of one thing that a scenario does not meet.
    fn refused(unfit: Unfit) -> Self {
        Self::Refused(ScenarioRefusal {
            reasons: vec![unfit],
        })
    }
}

/// A scenario that fits its document: the scenario, the revision that its document and the manifests of the kinds that it names make (deployments §1), and the trigger that its run starts from, the one that it names or its document's one.
#[derive(Clone, Debug, PartialEq)]
pub struct Fitted {
    /// The scenario, as it was read.
    pub scenario: Scenario,
    /// The revision of its document: the checked graph, with the manifests of the kinds that it names, and the digest that names the revision, which the rehearsed run starts from (scenario §1).
    pub revision: Revision,
    /// The trigger that the run starts from.
    pub trigger: Name,
}

/// Holds `scenario` to its document, as `beside` hands it with the lock file of the document's own folder (scenario §6, items 2 to 5), and returns the scenario with the revision that its document and the manifests of the kinds that it names make (deployments §1) and the trigger that its run starts from, or the refusal of the first item that it does not meet: item 2's one reason, or each thing that items 3 to 5 find.
///
/// # Errors
///
/// [`NotRead::Refused`], where the scenario does not fit its document; and [`NotRead::Fault`], with [`Fault::NotMade`], where a stand-in's `error` meets the fault that it says, and with [`Fault::NotItsRevision`], where the revision does not take the checked graph that the check made of the document just now, neither of which any input is known to reach.
pub fn fit(scenario: Scenario, beside: Beside<'_>) -> Result<Fitted, NotRead> {
    let revision = document::checked(beside)
        .map_err(NotRead::refused)?
        .map_err(|_| NotRead::Fault(Fault::NotItsRevision))?;
    match named::held(&scenario, revision.graph()).map_err(NotRead::Fault)? {
        Ok(trigger) => Ok(Fitted {
            scenario,
            revision,
            trigger,
        }),
        Err(reasons) => Err(NotRead::Refused(ScenarioRefusal { reasons })),
    }
}
