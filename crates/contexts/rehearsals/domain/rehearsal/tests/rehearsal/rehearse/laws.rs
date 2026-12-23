// SPDX-License-Identifier: Apache-2.0
//! The rehearsal's law N1 (scenario §7): the same scenario, the same result.

use kinegraph_rehearsal::rehearse;
use serde_json::json;

use super::fixtures::{Example, Guarded, fitted_to, scenario, thin, waits};

/// Law N1: the same scenario, the same result. Each scenario of this suite that a rehearsal gives a result for is rehearsed twice, and the two results are the same in their canonical form (scenario §7).
///
/// Scenario: the scenarios of the tests above, each read, fitted and rehearsed twice.
///
/// Expected behavior:
/// - each pair of results is the same, byte for byte.
#[test]
fn the_same_scenario_gives_the_same_result() {
    let busy = json!({"error": {"type": "shop.busy", "message": "m", "retryable": true}});
    let scenarios = [
        (
            thin(),
            Example::None,
            json!({"event": {"cents": 5}, "expect": {"status": "failed"}}),
        ),
        (
            thin(),
            Example::None,
            json!({"at": "2026-12-21T09:30:00Z", "event": {"cents": 5}}),
        ),
        (thin(), Example::None, json!({})),
        (
            thin(),
            Example::None,
            json!({"event": {"cents": 500}, "stand_ins": {"refund": {"attempts": [busy]}}}),
        ),
        (thin(), Example::Given, json!({"event": {"cents": 500}})),
        (thin(), Example::None, json!({"event": {"cents": 500}})),
        (waits(60, 60, Guarded::No), Example::None, json!({})),
    ];
    for (document, example, more) in scenarios {
        let [first, second] = [(), ()].map(|()| {
            let rehearsed = rehearse(&fitted_to(&document, example, &scenario(&more))).unwrap();
            canonical::canonical(&serde_json::to_value(rehearsed).unwrap()).unwrap()
        });
        assert_eq!(first, second, "{more}");
    }
}
