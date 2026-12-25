// SPDX-License-Identifier: Apache-2.0
//! What a record finds of its own parts: a firing by its node and its tag (record §2.2), the newest attempt at a firing's work (record §2.3), to read and to change, whether a firing's job is handed out and which of its attempts waits (record §2.6, worker §4), and whether a run waits for a job.

use std::num::NonZeroU32;

use graphs::Name;
use kinegraph_runs::record::{Attempt, Firing, OutsideWork, Run};
use kinegraph_runs::{JobKey, Tag};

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

/// Returns `firing` with its newest attempt changed by `change`.
fn with_newest(firing: &Firing, change: impl FnOnce(&mut Attempt)) -> Firing {
    let mut changed = firing.clone();
    if let Some(newest) = changed.newest_mut() {
        change(newest);
    }
    changed
}

/// A firing's job is handed out where its newest attempt was handed out and has not ended, and its newest attempt waits where it was neither: no older attempt is read.
///
/// Scenario: each firing is asked whether its job is handed out and which attempt waits:
/// - `refund` running with its first attempt open, ready and not handed out;
/// - the same with that attempt handed out at 09:30:00.25 and not ended;
/// - the same with that attempt ended at 09:30:01 and never handed out;
/// - the same with that attempt handed out and not ended, beside a second that waits, as a record never holds it;
/// - `refund` succeeded after a first attempt that failed and a second that ended;
/// - the same with its first attempt open again, as a record never holds it;
/// - the same with its first attempt handed out at 09:30:00.25 and not ended, as a record never holds it, beside its newest attempt, which ended;
/// - `pause` pending with no work, and `refund` with work and no attempt.
///
/// Expected behavior:
/// - the running firing's job is not handed out, and its first attempt waits;
/// - with that attempt handed out, the job is handed out and nothing waits;
/// - with that attempt ended and never handed out, the job is not handed out and nothing waits;
/// - with that attempt handed out beside a second that waits, its job is not handed out, and its second attempt waits;
/// - the succeeded firing's job is not handed out and nothing waits, its first attempt open or not;
/// - with its first attempt handed out and not ended, its job is still not handed out, since its newest attempt ended, and nothing waits;
/// - the pending firing and the firing with no attempt have no job handed out and nothing that waits.
#[test]
fn a_firing_s_job_is_handed_out_and_its_attempt_waits_by_its_newest_attempt_alone() {
    let [pending, running, succeeded, ..] = values::firings();
    let out = with_newest(&running, |newest| {
        newest.handed_out_at = Some(values::instant("2026-12-22T09:30:00.25Z"));
    });
    let ended = with_newest(&running, |newest| {
        newest.ended_at = Some(values::instant("2026-12-22T09:30:01Z"));
    });
    let mut out_beside_waiting = out.clone();
    if let Some(work) = out_beside_waiting.work.as_mut() {
        let waits = Attempt {
            attempt: NonZeroU32::new(2).unwrap(),
            worker: None,
            handed_out_at: None,
            ended_at: None,
            ..work.attempts[0].clone()
        };
        work.attempts.push(waits);
    }
    let mut older_open = succeeded.clone();
    if let Some(work) = older_open.work.as_mut() {
        work.attempts[0].handed_out_at = None;
        work.attempts[0].ended_at = None;
    }
    let mut older_out = succeeded.clone();
    if let Some(work) = older_out.work.as_mut() {
        work.attempts[0].handed_out_at = Some(values::instant("2026-12-22T09:30:00.25Z"));
        work.attempts[0].ended_at = None;
    }
    let no_attempt = Firing {
        work: (running.work.clone()).map(|work| OutsideWork {
            attempts: Vec::new(),
            ..work
        }),
        ..running.clone()
    };
    let read = |firing: &Firing| {
        (
            firing.handed_out(),
            firing.waiting().map(|attempt| attempt.attempt.get()),
        )
    };

    assert_eq!(
        [
            &running,
            &out,
            &ended,
            &out_beside_waiting,
            &succeeded,
            &older_open,
            &older_out,
            &pending,
            &no_attempt
        ]
        .map(read),
        [
            (false, Some(1)),
            (true, None),
            (false, None),
            (false, Some(2)),
            (false, None),
            (false, None),
            (false, None),
            (false, None),
            (false, None)
        ]
    );
}

/// A run waits for a job where its `open` holds a job of that key, and for no other key: not a timer's, and nothing of a run that waits for nothing.
///
/// Scenario: the running run, which waits for `refund`'s job and for `pause`'s timer, and the completed run, which waits for nothing, are asked whether each waits for `refund`'s job, for a job of `notify`, and for a job whose key is the text of `pause`'s timer's key.
///
/// Expected behavior:
/// - the running run waits for `refund`'s job alone;
/// - the completed run waits for none.
#[test]
fn a_run_waits_for_the_jobs_that_its_open_holds_alone() {
    let running = values::running_run();
    let [completed, ..] = values::ended_runs();
    let keys = [
        values::JOB,
        r#"["rehearsal",["notify",[]]]"#,
        r#"["rehearsal",["pause",[]],"wait",1]"#,
    ]
    .map(|key| JobKey(key.to_owned()));
    let open = |run: &Run| keys.clone().map(|key| run.is_open(&key));

    assert_eq!(
        [open(&running), open(&completed)],
        [[true, false, false], [false; 3]]
    );
}
