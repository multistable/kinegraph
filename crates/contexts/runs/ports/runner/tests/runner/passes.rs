// SPDX-License-Identifier: Apache-2.0
//! The machine's own steps pass the suite, and that of messages, whatever the run's id, and the driver numbers its record from the start's write (record §1).

use at_once::at_once;
use kinegraph_runner::{Driver, case, cases, message_cases, message_suite, observed, suite};

use crate::machine::Machine;

/// A driver over the machine's own steps passes the suite.
///
/// Scenario: the suite is run over the machine's driver of the run `r1`.
///
/// Expected behavior:
/// - it passes when it is first asked.
#[test]
fn the_machine_s_own_steps_pass_the_suite() {
    assert_eq!(at_once(suite(&Machine::new("r1"))), Some(Ok(())));
}

/// A driver over the machine's own steps passes the suite of messages.
///
/// Scenario: the suite of messages is run over the machine's driver of the run `r1`, which takes each message of a case at its place.
///
/// Expected behavior:
/// - it passes when it is first asked.
#[test]
fn the_machine_s_own_steps_pass_the_suite_of_messages() {
    assert_eq!(at_once(message_suite(&Machine::new("r1"))), Some(Ok(())));
}

/// The driver numbers its record as a runner that keeps its runs does: the start writes the record numbered 1, and the run's first step the one numbered 2 (record §1).
///
/// Scenario: the case `thin_small`, whose run waits 30 days and then completes, is run over the machine's driver of the run `r1`.
///
/// Expected behavior:
/// - the record that the run ended with is numbered 3, after the start's write and two steps;
/// - the run's own fields, `pause` and `pause`'s token, which the timer's step changed or added, are changed at 3; `start`, `shape`, `route` and `refund`, which the switch skipped, and the tokens of the first three, at 2, by the run's first step.
#[test]
fn the_driver_numbers_its_record_from_the_start_s_write() {
    let case = case("thin_small").unwrap();
    let ran = at_once(Machine::new("r1").drive(&case)).unwrap().unwrap();
    let record = &ran.record;
    let mut changed = vec![("run".to_owned(), record.run.changed.get())];
    changed.extend(
        (record.firings.iter()).map(|firing| (firing.node.0.clone(), firing.changed.get())),
    );
    changed.extend((record.tokens.iter()).map(|token| {
        (
            format!("{} {}", token.node.0, token.port.0),
            token.changed.get(),
        )
    }));
    let at = |pairs: &[(&str, u64)]| {
        (pairs.iter())
            .map(|(part, number)| ((*part).to_owned(), *number))
            .collect::<Vec<_>>()
    };

    assert_eq!(record.number.get(), 3);
    assert_eq!(
        changed,
        at(&[
            ("run", 3),
            ("pause", 3),
            ("refund", 2),
            ("route", 2),
            ("shape", 2),
            ("start", 2),
            ("start main", 2),
            ("shape main", 2),
            ("route small", 2),
            ("pause main", 3),
        ]),
    );
}

/// Runs whose ids differ give the same observations, the id that a rehearsal gives its run among them.
///
/// Scenario: each case, those of messages among them, is run over the machine's driver of the run `r1`, of a run whose id is a UUID of version 7, and of the run `rehearsal`; and the suite and that of messages are run over the last two.
///
/// Expected behavior:
/// - the observations of each case are the same under the three ids;
/// - both suites pass under each of the other two.
#[test]
fn two_run_ids_give_the_same_observations() {
    let ids = ["r1", "0193f0c2-5b7e-7a3c-9d41-6f2e8b1a0c57", "rehearsal"];
    for case in cases().into_iter().chain(message_cases()) {
        let seen =
            ids.map(|id| observed(&at_once(Machine::new(id).drive(&case)).unwrap().unwrap()));

        assert_eq!(seen[1], seen[0], "{}", case.name);
        assert_eq!(seen[2], seen[0], "{}", case.name);
    }
    for id in &ids[1..] {
        assert_eq!(at_once(suite(&Machine::new(id))), Some(Ok(())), "{id}");
        let messages = at_once(message_suite(&Machine::new(id)));
        assert_eq!(messages, Some(Ok(())), "{id}");
    }
}
