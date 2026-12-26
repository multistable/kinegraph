// SPDX-License-Identifier: Apache-2.0
//! The order of the port's list of the starts of pending runs, as `Pending::order` gives it.

use kinegraph_kept_starts::Pending;
use kinegraph_runs::{Instant, RunId};

/// Two starts of pending runs taken at one instant in one space come in the order of their runs' ids, byte by byte.
///
/// Scenario: two starts in the space `teama`, taken at one instant, of the runs `0193f0a1-7c2e-7d4a-9b1e-2f6c8d0e4a5b` and `0193f0a1-7c2e-7d4a-9b1e-2f6c8d0e4a5a`, in that order, sorted by their order.
///
/// Expected behavior:
/// - the start of the run whose id ends in `a` comes first.
///
/// It breaks where the order leaves the run's id out: a sort that keeps the order of two equal places then keeps the other first.
#[test]
fn two_starts_of_one_instant_and_one_space_come_in_the_order_of_their_runs() {
    let at: Instant = "2026-12-26T09:30:00Z".parse().unwrap();
    let start = |run: &str| Pending {
        space: "teama".parse().unwrap(),
        run: RunId(run.to_owned()),
        at,
    };
    let (later, earlier) = (
        start("0193f0a1-7c2e-7d4a-9b1e-2f6c8d0e4a5b"),
        start("0193f0a1-7c2e-7d4a-9b1e-2f6c8d0e4a5a"),
    );
    let mut sorted = vec![later.clone(), earlier.clone()];
    sorted.sort_by(|one, other| one.order().cmp(&other.order()));
    assert_eq!(sorted, [earlier, later]);
}
