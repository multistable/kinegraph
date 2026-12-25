// SPDX-License-Identifier: Apache-2.0
//! How many requests a server holds open: at most as many at once as it was made with, each counted until what counts it is dropped, from one thread or from many.

use std::sync::Barrier;
use std::thread;

use kinegraph_listen::Holds;

/// At most as many requests are held open at once as the count was made with, and once one is dropped another is held open.
///
/// Scenario: a count of at most 2 requests held open; three are counted; the first is dropped and one is counted again; and a count of at most 0 is asked to count one.
///
/// Expected behavior:
/// - the first two are counted, and the third is not;
/// - once the first is dropped, the next is counted;
/// - of at most 0, none is counted.
#[test]
fn at_most_as_many_requests_are_held_open_as_there_may_be() {
    let holds = Holds::new(2);
    let first = holds.hold();
    let second = holds.hold();

    assert!(first.is_some() && second.is_some());
    assert!(holds.hold().is_none());
    drop(first);
    assert!(holds.hold().is_some());
    assert!(Holds::new(0).hold().is_none());
}

/// Callers on many threads at once count no more requests held open between them than there may be, and once each has dropped its own none is counted.
///
/// Scenario: a count of at most 3 requests held open; 16 threads each ask it to count one at once, and keep what they were given until every thread has asked; then each drops it, and three are counted.
///
/// Expected behavior:
/// - exactly three threads are counted;
/// - once they are dropped, three are counted again, and a fourth is not.
#[test]
fn callers_at_once_hold_no_more_requests_open_than_there_may_be() {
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
