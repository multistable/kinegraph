// SPDX-License-Identifier: Apache-2.0
//! The places of the requests that a server holds open: at most as many at once as they were made with, each given back when it is dropped, from one thread or from many.

use std::sync::Barrier;
use std::thread;

use kinegraph_listen::Holds;

/// At most as many places are held at once as the places were made with, and a place that is dropped is held again.
///
/// Scenario: places of which at most 2 are held; three are asked for; the first is dropped and one is asked for again; and places of which at most 0 are held are asked for one.
///
/// Expected behavior:
/// - the first two are held, and the third is not;
/// - once the first is dropped, the next is held;
/// - of none, none is held.
#[test]
fn at_most_as_many_places_are_held_as_there_may_be() {
    let holds = Holds::new(2);
    let first = holds.hold();
    let second = holds.hold();

    assert!(first.is_some() && second.is_some());
    assert!(holds.hold().is_none());
    drop(first);
    assert!(holds.hold().is_some());
    assert!(Holds::new(0).hold().is_none());
}

/// Callers on many threads at once hold no more places between them than there may be, and once each has dropped its own every place is free again.
///
/// Scenario: places of which at most 3 are held; 16 threads each ask for one at once, and keep what they were given until every thread has asked; then each drops it, and all three are asked for.
///
/// Expected behavior:
/// - exactly three threads are given a place;
/// - once they are dropped, three places are held again, and a fourth is not.
#[test]
fn callers_at_once_hold_no_more_places_than_there_may_be() {
    let holds = Holds::new(3);
    let asked = Barrier::new(16);
    let given = thread::scope(|scope| {
        let threads: Vec<_> = (0..16)
            .map(|_| {
                scope.spawn(|| {
                    let held = holds.hold();
                    asked.wait();
                    held.is_some()
                })
            })
            .collect();
        threads
            .into_iter()
            .map(thread::ScopedJoinHandle::join)
            .filter(|given| matches!(given, Ok(true)))
            .count()
    });

    assert_eq!(given, 3);
    let again = [holds.hold(), holds.hold(), holds.hold()];
    assert!(again.iter().all(Option::is_some));
    assert!(holds.hold().is_none());
}
