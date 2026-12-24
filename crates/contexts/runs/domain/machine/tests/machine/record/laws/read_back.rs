// SPDX-License-Identifier: Apache-2.0
//! A record read back from the texts of its parts, for each record that the machine makes of a generated run, whatever order a store gives the parts in (record §7).

use proptest::prop_assert_eq;
use proptest::test_runner::TestRunner;
use runs::record::Record;

use super::writes::{Write, writes};
use crate::laws::cases::cases;

/// A record is read back from the texts of its parts, as a store keeps them, given in a store's order or in the reverse of it.
///
/// Scenario: 256 generated cases; for each write of each run's record, after a step or a hand-out, and for the record before the first write, the record's parts are made, ordered by their kind, then their place, then their name, as a store orders them, and read back with the record's number; then the same parts are read back in the reverse order.
///
/// Expected behavior:
/// - each reading is the record, its firings by their node and then their tag and its tokens in the order in which the machine took them, in both orders.
#[test]
fn a_record_is_read_back_from_its_parts_in_any_order() {
    TestRunner::default()
        .run(&cases(), |case| {
            for Write {
                before,
                after,
                handed,
                ..
            } in writes(&case)
            {
                for record in [before, after].into_iter().chain(handed) {
                    let mut parts = record.parts();
                    parts.sort_by(|one, other| one.order().cmp(&other.order()));
                    let in_order = Record::from_parts(record.number, &parts);
                    parts.reverse();
                    let reversed = Record::from_parts(record.number, &parts);
                    prop_assert_eq!((in_order, reversed), (Ok(record.clone()), Ok(record)));
                }
            }
            Ok(())
        })
        .unwrap();
}
