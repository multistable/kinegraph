// SPDX-License-Identifier: Apache-2.0
//! What a write of a live run is judged by, worked out in the one place that works it out: how far the run came, and whether an attempt waits.

use std::num::NonZeroU64;

use kinegraph_kept_live_runs::{Marks, Progress};

/// Returns the number of an occurrence.
fn number(number: u64) -> NonZeroU64 {
    NonZeroU64::new(number).unwrap()
}

/// A run's progress takes the occurrence after the last that was taken, where it is recorded, and no other; and the next one recorded is numbered after the last that was given a number.
///
/// Scenario: a run as its start left it, and one that a store writes as having taken 1, then 2, then 3, and been given 3, are each asked for what was taken and given, for the next number, and for which of the occurrences 1 to 5 a step may take.
///
/// Expected behavior:
/// - as its start left it, none is taken, 1 is given, the next is 2, and a step may take 1 alone;
/// - of 1 taken and 3 given, the next is 4, and a step may take 2 alone;
/// - of 2 taken and 3 given, the next is 4, and a step may take 3 alone;
/// - of 3 taken and 3 given, the next is 4, and a step may take none.
#[test]
fn a_step_takes_the_occurrence_after_the_last_taken_where_it_is_recorded() {
    let said = |progress: Progress| {
        (
            progress.taken().map(NonZeroU64::get),
            progress.given().get(),
            progress.next().get(),
            (1..=5)
                .filter(|&taken| progress.takes(number(taken)))
                .collect::<Vec<_>>(),
        )
    };
    assert_eq!(
        [
            said(Progress::AT_START),
            said(Progress::written(1, 3).unwrap()),
            said(Progress::written(2, 3).unwrap()),
            said(Progress::written(3, 3).unwrap()),
        ],
        [
            (None, 1, 2, vec![1]),
            (Some(1), 3, 4, vec![2]),
            (Some(2), 3, 4, vec![3]),
            (Some(3), 3, 4, vec![])
        ]
    );
}

/// Two numbers that no call writes are read back as no progress.
///
/// Scenario: a taken of −1, a given of 0 and of −1, and a taken of 3 beside a given of 2 are read back; and a taken of 0 beside a given of 1.
///
/// Expected behavior:
/// - each of the four writes no progress;
/// - the last is a run as its start left it.
#[test]
fn a_progress_that_no_call_writes_is_none() {
    assert_eq!(
        [(-1, 1), (0, 0), (0, -1), (3, 2)].map(|(taken, given)| Progress::written(taken, given)),
        [None; 4]
    );
    assert_eq!(Progress::written(0, 1), Some(Progress::AT_START));
}

/// An attempt waits where it was neither handed out nor ended.
///
/// Scenario: each of the four pairs of marks is asked whether its attempt waits.
///
/// Expected behavior:
/// - the attempt with neither mark waits, and no other does.
#[test]
fn an_attempt_with_neither_mark_waits_and_no_other_does() {
    let waits = [(false, false), (true, false), (false, true), (true, true)]
        .map(|(handed_out, ended)| Marks { handed_out, ended }.waits());
    assert_eq!(waits, [true, false, false, false]);
}
