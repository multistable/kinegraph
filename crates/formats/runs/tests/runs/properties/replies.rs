// SPDX-License-Identifier: Apache-2.0
//! The replies of the worker's calls, read as a worker reads them: each read back from what it writes as itself over generated values, a member that a reply does not know read past, and what a reply's type does not take refused.

use std::num::NonZeroU32;

use access::ConnectionName;
use found::Found;
use graphs::{KindName, KindVersion, Name};
use kinegraph_runs::{
    BeatReply, BeatVerdict, Job, JobKey, RunId, SettleReply, Tag, TakeReply, Violation, Work,
};
use pointer::Pointer;
use proptest::collection::vec;
use proptest::option::of;
use proptest::prelude::{Just, Strategy, any, prop_oneof};
use proptest::prop_assert_eq;
use proptest::sample::select;
use proptest::test_runner::TestRunner;
use serde_json::json;

use super::{instants, named_as_a_space, objects, secrets, texts, values};
use crate::worker::values::{self as worker, written};
use crate::literals::read;

/// Returns attempts at an effect's work, with or without a connection, each read of a secret at a key of the configuration.
fn jobs() -> impl Strategy<Value = Job> {
    let named = (texts(), any::<NonZeroU32>(), named_as_a_space(), texts());
    let kind = (
        "[a-z]{1,4}\\.[a-z]{1,6}",
        "[A-Za-z0-9_.-]{1,6}",
        texts(),
        "[A-Za-z0-9_-]{1,8}",
        texts(),
    );
    let connection =
        of("\\PC{1,12}").prop_map(|name| name.and_then(|name| name.parse::<ConnectionName>().ok()));
    let work = (
        objects(values()),
        connection,
        vec(secrets(), 0..3),
        instants(),
    );
    (named, kind, work).prop_map(
        |(
            (key, attempt, space, trace),
            (kind, version, run, node, tag),
            (config, connection, secrets, deadline),
        )| Job {
            key: JobKey(key),
            attempt,
            space,
            work: Work::Effect {
                kind: KindName(kind),
                version: KindVersion(version),
                run: RunId(run),
                node: Name(node),
                tag: Tag(tag),
                config,
                connection,
                secrets,
            },
            deadline,
            trace,
        },
    )
}

/// Returns violations at positions of up to three keys, with an expectation of any characters and each kind of value found.
fn violations() -> impl Strategy<Value = Violation> {
    let found = select(vec![
        Found::Null,
        Found::Boolean,
        Found::Number,
        Found::String,
        Found::Array,
        Found::Object,
        Found::Missing,
    ]);
    ("(/[a-z01~]{0,3}){0,3}", texts(), found).prop_filter_map(
        "a pointer",
        |(at, expected, found)| {
            Some(Violation {
                at: at.parse::<Pointer>().ok()?,
                expected,
                found,
            })
        },
    )
}

/// Returns what `settle` answers, of each verdict, and of `violated` with generated violations.
fn settle_replies() -> impl Strategy<Value = SettleReply> {
    prop_oneof![
        Just(SettleReply::Accepted),
        Just(SettleReply::Ended),
        Just(SettleReply::Unknown),
        violations().prop_map(SettleReply::Violated),
    ]
}

/// What `take` answers is read back from what it writes as itself, and so is each job in it.
///
/// Scenario: 256 generated replies of up to three jobs, each with texts of any characters, configurations of values of every kind, a connection or none, up to three reads of a secret and instants from the year 0 to 9999, are written as JSON and read back.
///
/// Expected behavior:
/// - each reads back as the reply that was written, and each job alone as the job.
#[test]
fn each_reply_of_take_reads_back_as_it_was_written() {
    TestRunner::default()
        .run(&vec(jobs(), 0..4), |jobs| {
            for job in &jobs {
                prop_assert_eq!(read::<Job>(&written(job)), Some(job.clone()));
            }
            let reply = TakeReply { jobs };
            prop_assert_eq!(read::<TakeReply>(&written(&reply)), Some(reply));
            Ok(())
        })
        .unwrap();
}

/// What `beat` and `settle` answer, and a violation, are each read back from what they write as themselves.
///
/// Scenario: each of the three verdicts of `beat`, and 256 generated replies of `settle` of the four verdicts and 256 violations, with positions of up to three keys and each kind of value found, are written as JSON and read back.
///
/// Expected behavior:
/// - each reads back as the value that was written.
#[test]
fn each_reply_of_beat_and_settle_reads_back_as_it_was_written() {
    for verdict in [BeatVerdict::GoOn, BeatVerdict::Stop, BeatVerdict::Unknown] {
        let reply = BeatReply { verdict };
        assert_eq!(read::<BeatReply>(&written(&reply)), Some(reply));
    }
    let mut runner = TestRunner::default();
    runner
        .run(&settle_replies(), |reply| {
            prop_assert_eq!(read::<SettleReply>(&written(&reply)), Some(reply));
            Ok(())
        })
        .unwrap();
    runner
        .run(&violations(), |violation| {
            prop_assert_eq!(read::<Violation>(&written(&violation)), Some(violation));
            Ok(())
        })
        .unwrap();
}

/// A member that a reply does not know is read past, at any depth (API §9).
///
/// Scenario: what `take` answers, with a member more at the reply, at each job and under a job's `given`; what `beat` answers with a member more; and what `settle` answers with `violated`, with a member more at the reply and in its violation, and `accepted` beside a violation that it does not take, are read.
///
/// Expected behavior:
/// - each reads as the reply without the member: the two jobs of the reply, `go_on`, the violation, and `accepted`.
#[test]
fn a_member_that_a_reply_does_not_know_is_read_past() {
    let space = "team-a".parse().unwrap();
    let mut take = written(&worker::take_reply(&space));
    take["later"] = json!(1);
    for job in take["jobs"].as_array_mut().into_iter().flatten() {
        job["later"] = json!({"a": [1]});
        job["given"]["later"] = json!(null);
    }
    let [go_on, ..] = worker::beat_replies();
    let mut violated = written(&SettleReply::Violated(worker::violation()));
    violated["later"] = json!("text");
    violated["violation"]["later"] = json!(true);

    assert_eq!(read::<TakeReply>(&take), Some(worker::take_reply(&space)));
    assert_eq!(
        read::<BeatReply>(&json!({"verdict": "go_on", "later": 1})),
        Some(go_on)
    );
    assert_eq!(
        read::<SettleReply>(&violated),
        Some(SettleReply::Violated(worker::violation()))
    );
    assert_eq!(
        read::<SettleReply>(
            &json!({"verdict": "accepted", "violation": written(&worker::violation())})
        ),
        Some(SettleReply::Accepted)
    );
}

/// A verdict that a reply's type does not have is refused: the protocol's version says which verdicts there are.
///
/// Scenario: what `beat` answers with the verdict `pause`, and what `settle` answers with the verdict `lost`, alone and beside a violation, with `violated` and no violation, and with `Accepted` in another case, are read.
///
/// Expected behavior:
/// - each is refused.
#[test]
fn a_verdict_that_a_reply_does_not_have_is_refused() {
    assert_eq!(read::<BeatReply>(&json!({"verdict": "pause"})), None);
    for reply in [
        json!({"verdict": "lost"}),
        json!({"verdict": "lost", "violation": written(&worker::violation())}),
        json!({"verdict": "violated"}),
        json!({"verdict": "Accepted"}),
    ] {
        assert_eq!(read::<SettleReply>(&reply), None, "{reply}");
    }
}

/// A job whose read of a secret names the whole configuration is refused, by the maker of a read of a secret, so no job holds what that maker refuses.
///
/// Scenario: the job with every field given is written, and its one read of a secret is set to the position `""`, the whole configuration; it is read as a job, and as the reply of `take` that holds it. A job's key alone, as a text, is read as a job too.
///
/// Expected behavior:
/// - both are refused, and the job's refusal is the maker's: a secret fills a position inside the configuration;
/// - a job written as a text is refused as what is not a job.
#[test]
fn a_job_whose_secret_fills_the_whole_configuration_is_refused() {
    let mut job = written(&worker::full_job("team-a".parse().unwrap()));
    job["secrets"][0]["at"] = json!("");

    let refused = serde_json::from_value::<Job>(job.clone()).map_err(|refusal| refusal.to_string());
    assert_eq!(read::<TakeReply>(&json!({"jobs": [job]})), None);
    assert_eq!(
        refused,
        Err("a secret fills a position inside the configuration, never the whole of it".to_owned())
    );
    assert_eq!(
        serde_json::from_value::<Job>(json!("k1")).map_err(|refusal| refusal.to_string()),
        Err("invalid type: string \"k1\", expected a job".to_owned())
    );
}
