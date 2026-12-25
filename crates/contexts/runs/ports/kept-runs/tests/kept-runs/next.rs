// SPDX-License-Identifier: Apache-2.0
//! A write of a live run's record is the next after the record that it was made from, and of its run, by its type.

use std::num::NonZeroU64;

use kinegraph_kept_runs::NextWrite;
use runs::RunId;
use runs::record::RecordWrite;

use crate::stepped::{completed, first_step, numbered, thin};

/// A write that changes nothing, and one that is the next and changes what it carries, are each made from their two records, the one that ends the run among them, and each names the run.
///
/// Scenario: writes of the thin run `r1`: from its first record to itself; from it to the record after the first step; and from it to that record with the run completed.
///
/// Expected behavior:
/// - each is made, says that it was made from 1 and names `r1`, and holds the parts changed after 1 of the record after, as `RecordWrite::of` makes them.
#[test]
fn a_write_that_changes_nothing_or_is_the_next_is_made() {
    let graph = thin();
    let run = first_step(&graph, "r1");
    let afters = [run.before.clone(), run.after.clone(), completed(&run.after)];

    for after in afters {
        let made = NextWrite::after(&run.before, &after).unwrap();

        assert_eq!(
            (made.run(), made.made_from(), made.record()),
            (
                &RunId("r1".to_owned()),
                NonZeroU64::MIN,
                &RecordWrite::of(&after, Some(NonZeroU64::MIN))
            )
        );
    }
}

/// A write that is not the next after its record, or not of its run, is not made.
///
/// Scenario: writes from the thin run `r1`'s first record to: the record after the first step of the run `r2`; the first record numbered 2, which changes no part; the record after the first step numbered 3; that record with the run's own fields changed at 3; that record numbered 1; and the first record with the run completed and no part changed.
///
/// Expected behavior:
/// - none is made.
#[test]
fn a_write_that_is_not_the_next_after_its_record_is_refused() {
    let graph = thin();
    let run = first_step(&graph, "r1");
    let mut changed_past = run.after.clone();
    changed_past.run.changed = NonZeroU64::new(3).unwrap();
    let afters = [
        first_step(&graph, "r2").after,
        numbered(&run.before, 2),
        numbered(&run.after, 3),
        changed_past,
        numbered(&run.after, 1),
        completed(&run.before),
    ];

    assert_eq!(
        afters.map(|after| NextWrite::after(&run.before, &after).is_some()),
        [false; 6]
    );
}
