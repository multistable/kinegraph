// SPDX-License-Identifier: Apache-2.0
//! The machine's own steps pass the suite, whatever the run's id.

use at_once::at_once;
use kinegraph_runner::{Driver, cases, observed, suite};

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

/// Runs whose ids differ give the same observations, the id that a rehearsal gives its run among them.
///
/// Scenario: each case is run over the machine's driver of the run `r1`, of a run whose id is a UUID of version 7, and of the run `rehearsal`; and the suite is run over the last two.
///
/// Expected behavior:
/// - the observations of each case are the same under the three ids;
/// - the suite passes under each of the other two.
#[test]
fn two_run_ids_give_the_same_observations() {
    let ids = ["r1", "0193f0c2-5b7e-7a3c-9d41-6f2e8b1a0c57", "rehearsal"];
    for case in cases() {
        let seen =
            ids.map(|id| observed(&at_once(Machine::new(id).drive(&case)).unwrap().unwrap()));

        assert_eq!(seen[1], seen[0], "{}", case.name);
        assert_eq!(seen[2], seen[0], "{}", case.name);
    }
    for id in &ids[1..] {
        assert_eq!(at_once(suite(&Machine::new(id))), Some(Ok(())), "{id}");
    }
}
