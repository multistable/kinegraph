// SPDX-License-Identifier: Apache-2.0
//! The rehearsal's laws (scenario §7): N1, the same scenario, the same rehearsal, over the suite; and N2, a rehearsal stops, over the generated cases of [`cases`].

mod cases;

use std::collections::BTreeSet;

use kinegraph_rehearsal::{rehearse, rehearse_steps};
use kinegraph_rehearsals::Rehearsed;
use proptest::prop_assert;
use proptest::test_runner::TestRunner;

use super::aids::{most_attempts, suite};
use cases::cases;

/// Law N1: the same scenario, the same rehearsal. Each scenario of this suite, each by a name that no other has, is rehearsed twice, and the two give the same: what a rehearsal gives, the same in its canonical form, or the same answer where it is not rehearsed (scenario §7).
///
/// Scenario: every scenario that the rehearsal's tests rehearse, each read, fitted and rehearsed twice.
///
/// Expected behavior:
/// - no two scenarios have one name, so a test that takes a scenario by its name takes that one;
/// - what each pair gives is the same, byte for byte, and each pair of answers of what is not rehearsed is the same.
#[test]
fn the_same_scenario_gives_the_same_each_time_it_is_rehearsed() {
    let suite = suite();
    let names: BTreeSet<&str> = suite.iter().map(|rehearsal| rehearsal.name).collect();
    assert_eq!(names.len(), suite.len());
    for rehearsal in suite {
        let [first, second] = [(), ()].map(|()| {
            rehearse(&rehearsal.fitted()).map(|rehearsed| {
                canonical::canonical(&serde_json::to_value(rehearsed).unwrap()).unwrap()
            })
        });
        assert_eq!(first, second, "{}", rehearsal.name);
    }
}

/// Law N2, a rehearsal stops. Each generated scenario is rehearsed, and stops in one of scenario §6's four ways, after no more occurrences than its document's waits, its effects' attempts and its stand-ins' emissions allow (scenario §7, foundations §2.6): the start, one for each wait's timer, one for each attempt, of which `shop.refund`'s retry makes up to [`most_attempts`], and one for each emission of a mounted process, its stand-in's or its example's. Every occurrence that the rehearsal gave the machine is counted, one that changes nothing among them.
///
/// Scenario: 256 generated cases (see [`cases`]), each rehearsed once.
///
/// Expected behavior:
/// - each stops as `ended`, `waiting`, `unanswered` or `refused`, and none is answered as not carried out or as a fault;
/// - the steps that it made, one for each occurrence that it gave the machine, are none where its start was refused, and else at most one for the start, one for each wait, [`most_attempts`] for each effect and one for each emission.
#[test]
fn a_rehearsal_stops_after_no_more_occurrences_than_its_document_allows() {
    let attempts = most_attempts();
    TestRunner::default()
        .run(&cases(), |case| {
            let steps = match rehearse_steps(&case.fitted) {
                Ok(steps) => steps,
                Err(not) => {
                    prop_assert!(false, "not rehearsed: {not:?}");
                    return Ok(());
                }
            };
            let most = match steps.rehearsed {
                Rehearsed::Refused {
                    scenario: _,
                    refusal: _,
                    arrivals: _,
                    differences: _,
                } => 0,
                Rehearsed::Ended {
                    scenario: _,
                    arrivals: _,
                    record: _,
                    differences: _,
                }
                | Rehearsed::Waiting {
                    scenario: _,
                    arrivals: _,
                    record: _,
                    differences: _,
                }
                | Rehearsed::Unanswered {
                    scenario: _,
                    node: _,
                    arrivals: _,
                    record: _,
                    differences: _,
                } => 1 + case.waits + attempts * case.effects + case.emissions,
            };
            let made = u64::try_from(steps.made.len()).unwrap();
            prop_assert!(made <= most, "{made} > {most}");
            Ok(())
        })
        .unwrap();
}
