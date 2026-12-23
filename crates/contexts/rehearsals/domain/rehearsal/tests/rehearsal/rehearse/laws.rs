// SPDX-License-Identifier: Apache-2.0
//! The rehearsal's laws (scenario §7): N1, the same scenario, the same result, over the suite; and N2, a rehearsal stops, as far as its record shows it, over the generated cases of [`cases`].

mod cases;

use std::collections::BTreeSet;

use kinegraph_rehearsal::rehearse;
use kinegraph_rehearsals::Rehearsed;
use proptest::prop_assert;
use proptest::test_runner::TestRunner;

use super::aids::{ATTEMPTS, suite};
use cases::cases;

/// Law N1: the same scenario, the same result. Each scenario of this suite, each by a name that no other has, is rehearsed twice, and the two give the same: two results the same in their canonical form, or the same answer where it is not rehearsed (scenario §7).
///
/// Scenario: every scenario that the rehearsal's tests rehearse, each read, fitted and rehearsed twice.
///
/// Expected behavior:
/// - no two scenarios have one name, so a test that takes a scenario by its name takes that one;
/// - each pair of results is the same, byte for byte, and each pair of answers of what is not rehearsed is the same.
#[test]
fn the_same_scenario_gives_the_same_result() {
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

/// Law N2, a rehearsal stops, as far as its record shows it. Each generated scenario is rehearsed, and stops in one of the ways that this build writes, with no more changes to its record than its document's waits and its effects' attempts allow (scenario §7, foundations §2.6): one for the start, one for each wait's timer, and one for each attempt, of which `shop.refund`'s retry makes up to [`ATTEMPTS`]. The record's number moves only where an occurrence changes the record, so an occurrence that changes nothing, such as a timer given twice, moves no number and is not counted here.
///
/// Scenario: 256 generated cases (see [`cases`]), each rehearsed once.
///
/// Expected behavior:
/// - each stops as `ended`, `unanswered` or `refused`, and none is answered as not carried out or as a fault;
/// - where there is a record, its number, which each change to it moves on by one, is at most one for the start, one for each wait and [`ATTEMPTS`] for each effect.
#[test]
fn a_rehearsal_stops_with_no_more_changes_to_its_record_than_its_document_allows() {
    TestRunner::default()
        .run(&cases(), |case| {
            let rehearsed = rehearse(&case.fitted);
            let record = match &rehearsed {
                Ok(
                    Rehearsed::Ended {
                        scenario: _,
                        record,
                        differences: _,
                    }
                    | Rehearsed::Unanswered {
                        scenario: _,
                        node: _,
                        record,
                        differences: _,
                    },
                ) => Some(record),
                Ok(Rehearsed::Refused {
                    scenario: _,
                    refusal: _,
                    differences: _,
                }) => None,
                Err(not) => {
                    prop_assert!(false, "not rehearsed: {not:?}");
                    None
                }
            };
            let most = 1 + case.waits + ATTEMPTS * case.effects;
            if let Some(record) = record {
                prop_assert!(record.number.get() <= most, "{} > {most}", record.number);
            }
            Ok(())
        })
        .unwrap();
}
