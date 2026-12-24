// SPDX-License-Identifier: Apache-2.0
//! A write is the next after the record that it was made from by its type, and a hand-out is made only of one that changes the record and ends no run.

use std::num::NonZeroU64;

use kinegraph_kept_live_runs::{HandOut, NextWrite};
use runs::record::{PartKind, PartText, RecordWrite};
use runs::{AttemptKey, Instant};

/// Returns the number `number`.
#[cfg(test)]
fn numbered(number: u64) -> NonZeroU64 {
    NonZeroU64::new(number).unwrap()
}

/// Returns the write numbered `number` of the run's own fields changed at each of `changed`, which ends no run.
fn write(number: u64, changed: &[u64]) -> RecordWrite {
    RecordWrite {
        number: numbered(number),
        parts: (changed.iter())
            .map(|changed| PartText {
                kind: PartKind::RUN,
                name: String::new(),
                place: String::new(),
                changed: numbered(*changed),
                text: "{}".to_owned(),
            })
            .collect(),
        ends: false,
    }
}

/// Returns the write numbered `number` of the run's own fields changed at each of `changed`, which ends the run.
fn ending(number: u64, changed: &[u64]) -> RecordWrite {
    RecordWrite {
        ends: true,
        ..write(number, changed)
    }
}

/// Returns whether `write`, made from the record numbered 3, is the next after it.
fn next_after_three(write: RecordWrite) -> bool {
    NextWrite::after(numbered(3), write).is_some()
}

/// A write that changes nothing, and one that is the next and changes what it carries, are each made, the one that ends the run among them.
///
/// Scenario: writes made from the record numbered 3: numbered 3 with no part; numbered 4 with a part changed at 4; and numbered 4, ending the run, with a part changed at 4.
///
/// Expected behavior:
/// - each is made, and says that it was made from 3, with the write as it was given.
#[test]
fn a_write_that_changes_nothing_or_is_the_next_is_made() {
    let writes = [write(3, &[]), write(4, &[4]), ending(4, &[4])];

    for given in writes {
        let made = NextWrite::after(numbered(3), given.clone()).unwrap();

        assert_eq!((made.made_from(), made.record()), (numbered(3), &given));
    }
}

/// A write that is not the next after its record is not made.
///
/// Scenario: writes made from the record numbered 3: numbered 5; numbered 2; numbered 4 with a part changed at 3; numbered 3 with a part; numbered 3, ending the run, with no part; and numbered 4, ending the run, with no part.
///
/// Expected behavior:
/// - none is made.
#[test]
fn a_write_that_is_not_the_next_after_its_record_is_refused() {
    let writes = [
        write(5, &[5]),
        write(2, &[]),
        write(4, &[4, 3]),
        write(3, &[3]),
        ending(3, &[]),
        ending(4, &[]),
    ];

    assert_eq!(writes.map(next_after_three), [false; 6]);
}

/// A hand-out is made only of a write that changes the record and does not end the run.
///
/// Scenario: hand-outs of one attempt whose writes, made from the record numbered 3, are numbered 4 with a part changed at 4; numbered 3 with no part, as the machine gives the record of an attempt that cannot be handed out; and numbered 4, ending the run, with a part.
///
/// Expected behavior:
/// - the first is made, with its attempt, its instant and its write; the other two are not.
#[test]
fn a_hand_out_is_made_only_of_a_write_that_changes_the_record_and_ends_no_run() {
    let attempt = AttemptKey("a1".to_owned());
    let at: Instant = "2026-12-23T09:00:00Z".parse().unwrap();
    let hand_out = |given: RecordWrite| {
        HandOut::new(
            attempt.clone(),
            at,
            NextWrite::after(numbered(3), given).unwrap(),
        )
    };

    let made = hand_out(write(4, &[4])).unwrap();

    assert_eq!(
        (made.attempt(), made.at(), made.record().record()),
        (&attempt, at, &write(4, &[4]))
    );
    assert_eq!(
        [write(3, &[]), ending(4, &[4])].map(|given| hand_out(given).is_some()),
        [false, false]
    );
}
