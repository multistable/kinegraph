// SPDX-License-Identifier: Apache-2.0
//! What a record finds of its own parts: a firing by its node and its tag (record §2.2), and the newest attempt at a firing's work (record §2.3), to read and to change.

use graphs::Name;
use kinegraph_runs::Tag;
use kinegraph_runs::record::{Firing, OutsideWork};

use super::record_values as values;

/// A firing's newest attempt is the last of its attempts, and a firing with no work done outside the machine, or with no attempt, has none.
///
/// Scenario: the newest attempt is asked of `refund` running with its first attempt open, of `refund` succeeded after a first attempt that failed and a second that ended, of `pause` pending with no work, and of `refund` with work and no attempt.
///
/// Expected behavior:
/// - the running firing's is its first attempt, open;
/// - the succeeded firing's is its second, handed out to `w2`;
/// - the pending firing and the firing with no attempt have none.
#[test]
fn a_firing_s_newest_attempt_is_its_last() {
    let [pending, running, succeeded, ..] = values::firings();
    let no_attempt = Firing {
        work: (running.work.clone()).map(|work| OutsideWork {
            attempts: Vec::new(),
            ..work
        }),
        ..running.clone()
    };
    let newest = |firing: &Firing| {
        firing.newest().map(|attempt| {
            (
                attempt.attempt.get(),
                (attempt.worker.as_ref()).map(|worker| worker.name.clone()),
                attempt.ended_at.is_some(),
            )
        })
    };

    assert_eq!(newest(&running), Some((1, None, false)));
    assert_eq!(newest(&succeeded), Some((2, Some("w2".to_owned()), true)));
    assert_eq!((newest(&pending), newest(&no_attempt)), (None, None));
}

/// A firing's newest attempt, to change, is its last too: a change to it leaves every other attempt as it was, and a firing with no work done outside the machine, or with no attempt, has none to change.
///
/// Scenario: `refund` succeeded after a first attempt that failed and a second that ended has its newest attempt's worker changed to `w3`; the newest attempt, to change, is asked of `pause` pending with no work and of `refund` with work and no attempt.
///
/// Expected behavior:
/// - the second attempt names `w3`, and the first is as it was;
/// - the pending firing and the firing with no attempt have none.
#[test]
fn a_firing_s_newest_attempt_to_change_is_its_last() {
    let [mut pending, running, succeeded, ..] = values::firings();
    let mut no_attempt = Firing {
        work: (running.work.clone()).map(|work| OutsideWork {
            attempts: Vec::new(),
            ..work
        }),
        ..running.clone()
    };
    let mut changed = succeeded.clone();
    let newest = changed.newest_mut().unwrap();
    (newest.worker.as_mut()).unwrap().name = "w3".to_owned();
    let attempts = |firing: &Firing| (firing.work.clone()).unwrap().attempts;
    let workers = |firing: &Firing| {
        (attempts(firing).into_iter())
            .map(|attempt| {
                (
                    attempt.attempt.get(),
                    attempt.worker.map(|worker| worker.name),
                )
            })
            .collect::<Vec<_>>()
    };

    assert_eq!(attempts(&changed)[0], attempts(&succeeded)[0]);
    assert_eq!(
        workers(&changed),
        [(1, Some("w1".to_owned())), (2, Some("w3".to_owned()))]
    );
    assert!(pending.newest_mut().is_none() && no_attempt.newest_mut().is_none());
}

/// A record finds a firing by its node and its tag together: neither alone names it.
///
/// Scenario: a record holds `pause` under `[]`, `refund` under `[]` and `refund` under `[0]`; it is asked for `refund` under each tag, for `pause` under `[0]`, and for `notify` under `[]`.
///
/// Expected behavior:
/// - `refund` under `[]` is the running firing, and under `[0]` the succeeded one;
/// - `pause` under `[0]` and `notify` under `[]` are none.
#[test]
fn a_record_finds_a_firing_by_its_node_and_its_tag() {
    let [_, _, succeeded, ..] = values::firings();
    let mut record = values::record(values::running_run());
    record.firings.push(Firing {
        tag: Tag("[0]".to_owned()),
        ..succeeded.clone()
    });
    let find = |node: &str, tag: &str| {
        (record.firing(&Name(node.to_owned()), &Tag(tag.to_owned()))).map(|firing| &firing.phase)
    };

    assert_eq!(find("refund", "[]"), Some(&record.firings[1].phase));
    assert_eq!(find("refund", "[0]"), Some(&succeeded.phase));
    assert_eq!((find("pause", "[0]"), find("notify", "[]")), (None, None));
}
