// SPDX-License-Identifier: Apache-2.0
//! The reader of a scenario (scenario §6): what a scenario's file holds, read, and held to its document by the page's five items in their order.
//!
//! A scenario that does not fit is refused with what the first item that it does not meet finds: of item 1 the check's findings of the file or the one violation that describes the scenario as a value, of item 2 that its document cannot be read or the check's findings of it, and of items 3 to 5, which are read together, each thing in the page's order. Nothing is refused for what this build does not carry out: that is the rehearsal's to answer.

mod document;
mod failure;
mod file;
mod named;
mod stand_ins;

use check::Graph;
use graphs::Name;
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

/// A fault of the program's own as it reads a scenario: what is said of it is for whoever mends the program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    /// The validator did not read the scenario's published schema.
    SchemaUnread(Unread),
    /// A scenario that passes its schema was not read by its type: the reading's own words. No input is known to reach it. The schema and the type are two statements, and the type has readers of its own (of the version, a value written `null`, an instant, a name and a wait), so a change to one that the other does not follow would.
    NotReadByItsType(String),
    /// The machine's judge of an error's details and the format's disagree on the details of an error that the engine makes: a stand-in's `error`, of a type that a failure that the engine made may name, whose details [`machine::details_violated`] passes, was refused all the same by what builds such a failure ([`runs::Made::new`]), which says why. No input is known to reach it. A kind states no type that the engine makes (manifest §7, item 11), so the machine holds such an error's details to the schema that errors §3.1 states of them, and details that pass it, none or a violation, read as a violation and are written back as they stand. `the_machine_and_a_made_failure_agree_on_its_details` holds the two judges to each other.
    NotMade(NotMade),
}

impl NotRead {
    /// Returns the refusal of one thing that a scenario does not meet.
    fn refused(unfit: Unfit) -> Self {
        Self::Refused(ScenarioRefusal {
            reasons: vec![unfit],
        })
    }
}

/// A scenario that fits its document: the scenario, the checked graph of its document, and the trigger that its run starts from, the one that it names or its document's one.
#[derive(Clone, Debug, PartialEq)]
pub struct Fitted {
    /// The scenario, as it was read.
    pub scenario: Scenario,
    /// The checked graph of its document, with the manifests of the kinds that it names.
    pub graph: Graph,
    /// The trigger that the run starts from.
    pub trigger: Name,
}

/// Holds `scenario` to its document, as `beside` hands it with its project's lock file (scenario §6, items 2 to 5), and returns the scenario with the checked graph and its trigger, or the refusal of the first item that it does not meet: item 2's one reason, or each thing that items 3 to 5 find.
///
/// # Errors
///
/// [`NotRead::Refused`], where the scenario does not fit its document; and [`NotRead::Fault`], with [`Fault::NotMade`], where a stand-in's `error` meets the fault that it says, which no input is known to reach.
pub fn fit(scenario: Scenario, beside: Beside<'_>) -> Result<Fitted, NotRead> {
    let graph = document::checked(beside).map_err(NotRead::refused)?;
    match named::held(&scenario, &graph).map_err(NotRead::Fault)? {
        Ok(trigger) => Ok(Fitted {
            scenario,
            graph,
            trigger,
        }),
        Err(reasons) => Err(NotRead::Refused(ScenarioRefusal { reasons })),
    }
}
