// SPDX-License-Identifier: Apache-2.0
//! Drivers planted with a fault of a runner: each breaks the suite at the clause that names the fault, and at the first case that shows it.

use at_once::at_once;
use kinegraph_runner::{Broken, Clause, suite};

use crate::machine::{Machine, Plant};

/// A driver that carries out a step's commands in the reverse of their order breaks the order.
///
/// Scenario: the suite is run over the machine's driver planted to reverse each step's commands.
///
/// Expected behavior:
/// - the observations pass, since the record does not change;
/// - the order is broken at `two_waits`, the first case with a step of two commands.
#[test]
fn a_driver_that_reverses_a_step_s_commands_breaks_the_order() {
    assert_eq!(
        at_once(suite(&Machine::planted(Plant::Reversed))),
        Some(Err(Broken::Answered {
            clause: Clause::Order,
            case: "two_waits",
        }))
    );
}

/// A driver that takes what is due in the order in which it was owed, and not soonest first, breaks the order.
///
/// Scenario: the suite is run over the machine's driver planted to fire timers in the order in which they were set.
///
/// Expected behavior:
/// - the observations pass, since the same firings and tokens are made;
/// - the order is broken at `two_waits`, whose late timer was set first.
#[test]
fn a_driver_that_takes_what_is_due_as_it_was_owed_breaks_the_order() {
    assert_eq!(
        at_once(suite(&Machine::planted(Plant::AsOwed))),
        Some(Err(Broken::Answered {
            clause: Clause::Order,
            case: "two_waits",
        }))
    );
}

/// A driver that shows no commands does not pass the order in silence.
///
/// Scenario: the suite is run over the machine's driver planted to show no command.
///
/// Expected behavior:
/// - it is not shown at the first case, `thin_big`.
#[test]
fn a_driver_that_shows_no_commands_does_not_pass_the_order() {
    assert_eq!(
        at_once(suite(&Machine::planted(Plant::Hidden))),
        Some(Err(Broken::NotShown { case: "thin_big" }))
    );
}

/// A driver that loses a token's payload breaks the observations.
///
/// Scenario: the suite is run over the machine's driver planted to write null for the payload of each run's last token.
///
/// Expected behavior:
/// - the observations are broken at the first case, `thin_big`.
#[test]
fn a_driver_that_loses_a_payload_breaks_the_observations() {
    assert_eq!(
        at_once(suite(&Machine::planted(Plant::Dropped))),
        Some(Err(Broken::Answered {
            clause: Clause::Observations,
            case: "thin_big",
        }))
    );
}

/// A driver that says another run's id than its keys hold breaks the order, since only the run's own id is written as its ordinal.
///
/// Scenario: the suite is run over the machine's driver of the run `r1`, planted to say that it saw the run `another`.
///
/// Expected behavior:
/// - the observations pass, since a record's ids are not compared;
/// - the order is broken at the first case, `thin_big`, whose keys hold `r1` and not `another`.
#[test]
fn a_driver_that_says_another_run_than_its_keys_breaks_the_order() {
    assert_eq!(
        at_once(suite(&Machine::planted(Plant::Renamed))),
        Some(Err(Broken::Answered {
            clause: Clause::Order,
            case: "thin_big",
        }))
    );
}

/// A driver that does not run a case to its end does not pass.
///
/// Scenario: the suite is run over the machine's driver planted to stop before each run starts.
///
/// Expected behavior:
/// - it is unfinished at the first case, `thin_big`.
#[test]
fn a_driver_that_does_not_end_a_run_does_not_pass() {
    assert_eq!(
        at_once(suite(&Machine::planted(Plant::Stopped))),
        Some(Err(Broken::Unfinished { case: "thin_big" }))
    );
}
