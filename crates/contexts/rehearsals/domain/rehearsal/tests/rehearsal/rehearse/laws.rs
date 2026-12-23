// SPDX-License-Identifier: Apache-2.0
//! The rehearsal's law N1 (scenario §7): the same scenario, the same result.

use std::collections::BTreeSet;

use kinegraph_rehearsal::rehearse;

use super::aids::suite;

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
