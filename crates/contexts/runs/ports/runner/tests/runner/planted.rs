// SPDX-License-Identifier: Apache-2.0
//! Drivers planted with a fault of a runner: each breaks the suite at the clause that names the fault, and at the first case that shows it.

use at_once::at_once;
use kinegraph_runner::{Broken, Clause, message_suite, suite};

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
        Some(Err(Broken::Unequal {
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
        Some(Err(Broken::Unequal {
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
        Some(Err(Broken::Unequal {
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
        Some(Err(Broken::Unequal {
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

/// Returns the break of the observations at `case`.
const fn unequal_at(case: &'static str) -> Result<(), Broken> {
    Err(Broken::Unequal {
        clause: Clause::Observations,
        case,
    })
}

/// A driver that settles with a failure of the engine's making where the case gives the worker's breaks the observations, since a failed firing is compared with its error type.
///
/// Scenario: the suite is run over the machine's driver planted to settle each attempt that the case fails as `shop.busy` with `attempt.lost`, made by the engine, which another attempt may follow as well.
///
/// Expected behavior:
/// - `thin_retried` passes, since its refund succeeds at the third attempt all the same;
/// - the observations are broken at `thin_failed`, whose refund fails with `attempt.lost` and not `shop.busy`.
#[test]
fn a_driver_that_settles_with_the_engine_s_failure_breaks_the_observations() {
    assert_eq!(
        at_once(suite(&Machine::planted(Plant::Made))),
        Some(unequal_at("thin_failed"))
    );
}

/// A driver that loses what a firing was given breaks the observations.
///
/// Scenario: the suite is run over the machine's driver planted to drop each firing's configuration from the record.
///
/// Expected behavior:
/// - the observations are broken at the first case, `thin_big`, whose refund was given `{"order_id": "o1"}`.
#[test]
fn a_driver_that_loses_what_a_firing_was_given_breaks_the_observations() {
    assert_eq!(
        at_once(suite(&Machine::planted(Plant::Unconfigured))),
        Some(unequal_at("thin_big"))
    );
}

/// A driver that gives a firing twice breaks the observations, since firings are compared as a list.
///
/// Scenario: the suite is run over the machine's driver planted to give the record's first firing a second time.
///
/// Expected behavior:
/// - the observations are broken at the first case, `thin_big`.
#[test]
fn a_driver_that_gives_a_firing_twice_breaks_the_observations() {
    assert_eq!(
        at_once(suite(&Machine::planted(Plant::Doubled))),
        Some(unequal_at("thin_big"))
    );
}

/// A driver that writes the run's status wrong breaks the observations.
///
/// Scenario: the suite is run over the machine's driver planted to say that each run is still running.
///
/// Expected behavior:
/// - the observations are broken at the first case, `thin_big`, which completed.
#[test]
fn a_driver_that_writes_the_run_s_status_wrong_breaks_the_observations() {
    assert_eq!(
        at_once(suite(&Machine::planted(Plant::Unended))),
        Some(unequal_at("thin_big"))
    );
}

/// A driver that moves a firing's phase breaks the observations.
///
/// Scenario: the suite is run over the machine's driver planted to write the record's last firing, its trigger's, as skipped.
///
/// Expected behavior:
/// - the observations are broken at the first case, `thin_big`, whose trigger succeeded.
#[test]
fn a_driver_that_moves_a_firing_s_phase_breaks_the_observations() {
    assert_eq!(
        at_once(suite(&Machine::planted(Plant::Rephased))),
        Some(unequal_at("thin_big"))
    );
}

/// A driver that settles every attempt as the first is settled breaks the observations at the case that alone tries again after a failure.
///
/// Scenario: the suite is run over the machine's driver planted to settle each attempt with the first settlement of its node's list.
///
/// Expected behavior:
/// - `thin_big`, `thin_small` and `thin_failed` pass, since each settles every attempt alike;
/// - the observations are broken at `thin_retried`, whose refund then fails at each attempt.
#[test]
fn a_driver_that_settles_every_attempt_as_the_first_breaks_the_retried_case() {
    assert_eq!(
        at_once(suite(&Machine::planted(Plant::FirstAlways))),
        Some(unequal_at("thin_retried"))
    );
}

/// A driver that goes on past the last failed attempt as if it had succeeded breaks the observations at the case that alone fails at its last attempt.
///
/// Scenario: the suite is run over the machine's driver planted to settle a third attempt that fails with the refund's result.
///
/// Expected behavior:
/// - `thin_retried` passes, since its third attempt succeeds already;
/// - the observations are broken at `thin_failed`, whose run then completes.
#[test]
fn a_driver_that_goes_on_past_the_last_failure_breaks_the_failed_case() {
    assert_eq!(
        at_once(suite(&Machine::planted(Plant::LastSucceeds))),
        Some(unequal_at("thin_failed"))
    );
}

/// A driver that loses the token of a timer that fired breaks the observations at the first case that waits.
///
/// Scenario: the suite is run over the machine's driver planted to drop each wait's token from the record.
///
/// Expected behavior:
/// - `thin_big` passes, since it waits for nothing;
/// - the observations are broken at `thin_small`, whose wait of 30 days fired.
#[test]
fn a_driver_that_loses_a_timer_s_token_breaks_the_small_case() {
    assert_eq!(
        at_once(suite(&Machine::planted(Plant::Untimed))),
        Some(unequal_at("thin_small"))
    );
}

/// A driver that loses the verdicts that the record holds breaks the observations.
///
/// Scenario: the suite of messages is run over the machine's driver planted to drop each message from the record.
///
/// Expected behavior:
/// - the observations are broken at the first case, `message_before_its_first_step`, whose record holds one message.
#[test]
fn a_driver_that_loses_the_record_s_messages_breaks_the_observations() {
    assert_eq!(
        at_once(message_suite(&Machine::planted(Plant::Unjudged))),
        Some(unequal_at("message_before_its_first_step"))
    );
}

/// A driver that answers a message otherwise than the machine judged it breaks the answers, though the run is the same.
///
/// Scenario: the suite of messages is run over the machine's driver planted to answer each message `admitted`.
///
/// Expected behavior:
/// - the observations and the order pass, since the run took each message as it must;
/// - each case before `message_refused` passes, whose messages are admitted;
/// - the answers are broken at `message_refused`.
#[test]
fn a_driver_that_answers_a_message_otherwise_breaks_the_answers() {
    assert_eq!(
        at_once(message_suite(&Machine::planted(Plant::Misanswered))),
        Some(Err(Broken::Unequal {
            clause: Clause::Answers,
            case: "message_refused",
        }))
    );
}
