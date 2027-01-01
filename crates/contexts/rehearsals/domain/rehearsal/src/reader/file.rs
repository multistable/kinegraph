// SPDX-License-Identifier: Apache-2.0
//! Item 1 of scenario §6: a value read from the scenario's file as the check reads one, held to the scenario's published schema, and only then read by its type; and the two things that the schema cannot state, an `at` that names no instant and a message's payload past a value's bound.

use std::sync::LazyLock;

use found::Found;
use machine::{entered, violated};
use pointer::Pointer;
use rehearsals::{Arrival, Message, Scenario, Unfit};
use runs::{GivenInstant, Violation};
use serde_json::Value;
use validator::{Unread, Validator};

use super::{Fault, NotRead};

/// The validator of the scenario's published schema, read once: the schema from which its contract's file is written ([`output::scenario_schema`]), and no second statement of it; or why the validator did not read it.
static SCENARIO: LazyLock<Result<Validator, Unread>> =
    LazyLock::new(|| Validator::new(&output::scenario_schema()));

/// Returns the violation of the scenario's `at`, where it is written in an instant's form and names no instant: a day that the calendar does not have, an hour past 23, or a minute or a second past 59, a leap second among them: its schema's pattern states the form and cannot state the calendar, so the reader judges that alone, before the scenario's type reads it (types §2.6).
fn not_of_the_calendar(scenario: &Value) -> Option<Violation> {
    let written = scenario.get("at")?.as_str()?;
    written.parse::<GivenInstant>().is_err().then(|| Violation {
        at: Pointer::root().key("at"),
        expected: AN_INSTANT_OF_THE_CALENDAR.to_owned(),
        found: Found::String,
    })
}

/// What a violation of a scenario's `at` that names no instant expected, in the manner of the validator's own words for a type (errors §1).
const AN_INSTANT_OF_THE_CALENDAR: &str = "an instant that the calendar has";

/// Returns the violation of the first message of `arrivals`, in the list's order, whose payload is past a value's bound, at the payload's place in the scenario: the bound holds wherever a value enters, and the call `message` takes no payload past it (bounds §1, scenario §3). It is the machine's violation of the value ([`entered`]), as a stand-in's output and an emission's payload are judged. A message for a process is held to it as one for a receive is, though this build does not carry it out.
fn past_a_value_s_bound(arrivals: &[Arrival]) -> Option<Violation> {
    arrivals.iter().enumerate().find_map(|(index, arrival)| {
        let message = match arrival {
            Arrival::Message {
                after_seconds: _,
                message,
            } => message,
            Arrival::Answer {
                after_seconds: _,
                answer: _,
            }
            | Arrival::Stop {
                after_seconds: _,
                stop: _,
            } => return None,
        };
        let payload = match message {
            Message::ToReceive {
                receive: _,
                payload,
                id: _,
            }
            | Message::ToProcess {
                node: _,
                tag: _,
                name: _,
                payload,
                id: _,
            } => payload,
        };
        let at = Pointer::root().key("arrivals").index(index);
        entered(None, payload).map(|violation| Violation {
            at: at.key("message").key("payload"),
            ..violation
        })
    })
}

/// Reads the scenario that `text`, a scenario's file, holds (scenario §1, §6 item 1).
///
/// The text is parsed as the check parses a file: where no value can be read, the scenario is refused with the check's findings (`file_refused`). The value is then held to the scenario's published schema by the engine's validator: where it does not pass, the scenario is refused with the one violation that describes it, the validator's first (`malformed`, types §2.5); where it passes and its `at` names no instant, with the violation of `at`; and where a message of its `arrivals` holds a payload past a value's bound, with the violation of the first such payload. Only a value that passes its schema is read by the scenario's type, so a scenario's author is never told what that reading says.
///
/// # Errors
///
/// [`NotRead::Refused`], where the scenario does not meet item 1; [`NotRead::Fault`], where the validator does not read the published schema, or a value that it takes is not read by the type.
pub fn read(text: &str) -> Result<Scenario, NotRead> {
    let parsed = check::parse(text, None)
        .map_err(|findings| NotRead::refused(Unfit::FileRefused { findings }))?;
    let validator = (SCENARIO.as_ref())
        .map_err(|unread| NotRead::Fault(Fault::SchemaUnread(unread.clone())))?;
    if let Some(violation) = violated(validator, parsed.value()) {
        return Err(NotRead::refused(Unfit::Malformed { violation }));
    }
    if let Some(violation) = not_of_the_calendar(parsed.value()) {
        return Err(NotRead::refused(Unfit::Malformed { violation }));
    }
    let scenario: Scenario = serde_json::from_value(parsed.value().clone())
        .map_err(|error| NotRead::Fault(Fault::NotReadByItsType(error.to_string())))?;
    match past_a_value_s_bound(scenario.arrivals.as_deref().unwrap_or_default()) {
        Some(violation) => Err(NotRead::refused(Unfit::Malformed { violation })),
        None => Ok(scenario),
    }
}
