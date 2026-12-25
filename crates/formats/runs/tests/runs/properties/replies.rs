// SPDX-License-Identifier: Apache-2.0
//! The replies of the worker's calls, read as a worker reads them: each read back from what this build writes as what it says over generated values, a member that a reply does not know read past, a verdict and a kind of value that a later build adds read as their words, and a reply whose verdict is known and that is not in that verdict's form, or whose `verdict` is no text, refused.

use std::num::NonZeroU32;

use access::ConnectionName;
use found::Found;
use graphs::{KindName, KindVersion, Name};
use kinegraph_runs::{
    BeatReply, BeatReplyRead, BeatVerdict, Job, JobKey, RunId, SettleReply, SettleReplyRead, Tag,
    TakeReply, Violation, ViolationRead, Word, Work,
};
use pointer::Pointer;
use proptest::collection::vec;
use proptest::option::of;
use proptest::prelude::{Just, Strategy, any, prop_oneof};
use proptest::prop_assert_eq;
use proptest::sample::select;
use proptest::test_runner::TestRunner;
use serde_json::{Value, json};

use super::{instants, named_as_a_space, objects, secrets, texts, values};
use crate::literals::{read, written};
use crate::worker::planting::{as_list, with as planted};
use crate::worker::values as worker;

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

/// Returns a violation as a worker reads it.
fn as_read(violation: &Violation) -> ViolationRead {
    ViolationRead {
        at: violation.at.clone(),
        expected: violation.expected.clone(),
        found: Word::Known(violation.found),
    }
}

/// Returns what `settle` answers as a worker reads it.
fn settle_read(reply: &SettleReply) -> SettleReplyRead {
    match reply {
        SettleReply::Accepted => SettleReplyRead::Accepted,
        SettleReply::Ended => SettleReplyRead::Ended,
        SettleReply::Unknown => SettleReplyRead::Unknown,
        SettleReply::Violated(violation) => SettleReplyRead::Violated(as_read(violation)),
    }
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

/// What `beat` and `settle` answer, as this build writes them, are each read back as what they say, by a worker's readers, and a violation is read back as itself and as a worker reads it.
///
/// Scenario: each of the three verdicts of `beat`, and 256 generated replies of `settle` of the four verdicts and 256 violations, with positions of up to three keys and each kind of value found, are written as JSON and read back, the replies by their readers.
///
/// Expected behavior:
/// - each reply reads back as its verdict, a word of this build, with the violation of `violated`;
/// - each violation reads back as itself, and by a worker's reader with its kind of value a word of this build.
#[test]
fn each_reply_of_beat_and_settle_reads_back_as_it_was_written() {
    for verdict in [BeatVerdict::GoOn, BeatVerdict::Stop, BeatVerdict::Unknown] {
        let reply = BeatReply { verdict };
        let known = BeatReplyRead {
            verdict: Word::Known(verdict),
        };
        assert_eq!(read::<BeatReplyRead>(&written(&reply)), Some(known));
    }
    let mut runner = TestRunner::default();
    runner
        .run(&settle_replies(), |reply| {
            let said = settle_read(&reply);
            prop_assert_eq!(read::<SettleReplyRead>(&written(&reply)), Some(said));
            Ok(())
        })
        .unwrap();
    runner
        .run(&violations(), |violation| {
            let said = as_read(&violation);
            prop_assert_eq!(read::<ViolationRead>(&written(&violation)), Some(said));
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
    let mut violated = written(&SettleReply::Violated(worker::violation()));
    violated["later"] = json!("text");
    violated["violation"]["later"] = json!(true);

    assert_eq!(read::<TakeReply>(&take), Some(worker::take_reply(&space)));
    assert_eq!(
        read::<BeatReplyRead>(&json!({"verdict": "go_on", "later": 1})),
        Some(BeatReplyRead {
            verdict: Word::Known(BeatVerdict::GoOn)
        })
    );
    assert_eq!(
        read::<SettleReplyRead>(&violated),
        Some(SettleReplyRead::Violated(as_read(&worker::violation())))
    );
    assert_eq!(
        read::<SettleReplyRead>(
            &json!({"verdict": "accepted", "violation": written(&worker::violation())})
        ),
        Some(SettleReplyRead::Accepted)
    );
}

/// A verdict that a later build adds is read as its word, in what `beat` and `settle` answer, alone and beside a violation (versions §2).
///
/// Scenario: what `beat` answers with the verdict `pause`, and what `settle` answers with `pause`, alone and beside a violation, are read; and `Accepted`, which is no word of this build, as `settle`'s.
///
/// Expected behavior:
/// - `beat`'s verdict is the later word `pause`;
/// - `settle`'s is the later verdict `pause`, alone and beside the violation, which it does not read, and `Accepted` is a later verdict too.
#[test]
fn a_later_verdict_of_beat_or_settle_is_read_as_its_word() {
    let violation = written(&worker::violation());

    assert_eq!(
        read::<BeatReplyRead>(&json!({"verdict": "pause"})),
        Some(BeatReplyRead {
            verdict: Word::Later("pause".to_owned())
        })
    );
    for reply in [
        json!({"verdict": "pause"}),
        json!({"verdict": "pause", "violation": violation}),
    ] {
        let later = SettleReplyRead::Later("pause".to_owned());
        assert_eq!(read::<SettleReplyRead>(&reply), Some(later), "{reply}");
    }
    assert_eq!(
        read::<SettleReplyRead>(&json!({"verdict": "Accepted"})),
        Some(SettleReplyRead::Later("Accepted".to_owned()))
    );
}

/// A known verdict with a member more reads as itself, in what `beat` and `settle` answer.
///
/// Scenario: each of the three verdicts of `beat` and of the three of `settle` that hold no violation is read with a member `later` that holds an object; and `violated` with one more at the reply.
///
/// Expected behavior:
/// - each reads as its verdict, a word of this build, and `violated` as the violation that it holds.
#[test]
fn a_known_verdict_with_a_member_more_reads_as_itself() {
    let more = |verdict: &str| json!({"verdict": verdict, "later": {"a": 1}});
    for (word, verdict) in [
        ("go_on", BeatVerdict::GoOn),
        ("stop", BeatVerdict::Stop),
        ("unknown", BeatVerdict::Unknown),
    ] {
        let known = BeatReplyRead {
            verdict: Word::Known(verdict),
        };
        assert_eq!(read::<BeatReplyRead>(&more(word)), Some(known), "{word}");
    }
    for (word, verdict) in [
        ("accepted", SettleReplyRead::Accepted),
        ("ended", SettleReplyRead::Ended),
        ("unknown", SettleReplyRead::Unknown),
    ] {
        assert_eq!(
            read::<SettleReplyRead>(&more(word)),
            Some(verdict),
            "{word}"
        );
    }
    let mut violated = more("violated");
    violated["violation"] = written(&worker::violation());
    assert_eq!(
        read::<SettleReplyRead>(&violated),
        Some(SettleReplyRead::Violated(as_read(&worker::violation())))
    );
}

/// `violated` reads a violation with a member more, and with a kind of value found that a later build adds, as that word.
///
/// Scenario: what `settle` answers `violated`, whose violation holds a member `later` and the kind of value `date`, is read.
///
/// Expected behavior:
/// - it reads as `violated`, with the violation's place and expectation, and the later word `date` as what was found.
#[test]
fn violated_reads_a_violation_with_a_member_more_and_a_later_found() {
    let reply = json!({"verdict": "violated", "violation": {"at": "/slip_id", "expected": "a text", "found": "date", "later": 1}});

    let violation = ViolationRead {
        at: Pointer::root().key("slip_id"),
        expected: "a text".to_owned(),
        found: Word::Later("date".to_owned()),
    };
    assert_eq!(
        read::<SettleReplyRead>(&reply),
        Some(SettleReplyRead::Violated(violation))
    );
}

/// `violated` with no violation, or with one that is not in its form, is refused, and never read as a later verdict: the verdict is one of this build.
///
/// Scenario: what `settle` answers `violated` is read with no violation, with a violation of null, with one whose place is `key`, which is no pointer, with one with no `found`, with one whose `found` is 3, with a violation that is a text, and with one written as the list of its members' values.
///
/// Expected behavior:
/// - each is refused.
#[test]
fn violated_with_no_violation_or_one_not_in_form_is_no_later_verdict() {
    let violated = written(&SettleReply::Violated(worker::violation()));
    let replies = [
        planted(&violated, "", "violation", None),
        planted(&violated, "", "violation", Some(Value::Null)),
        planted(&violated, "/violation", "at", Some(json!("key"))),
        planted(&violated, "/violation", "found", None),
        planted(&violated, "/violation", "found", Some(json!(3))),
        planted(&violated, "", "violation", Some(json!("a text"))),
        planted(
            &violated,
            "",
            "violation",
            Some(as_list(&violated["violation"])),
        ),
    ];

    for reply in replies {
        assert_eq!(read::<SettleReplyRead>(&reply), None, "{reply}");
    }
}

/// A key named twice is refused, in what `settle` answers and in the violation that `violated` holds: each object of a reply is read as the crate reads one, and a key that a type takes is taken once. A violation beside another verdict is not judged: a member that the verdict's case does not read is read past, whatever it holds.
///
/// Scenario: what `settle` answers `violated` is read from its text with its violation's `at`, `expected` and `found` each named twice, the second time with another value, and with its `verdict` named twice; and with each named once; and `accepted` is read beside a violation that names `at` twice.
///
/// Expected behavior:
/// - each reply of `violated` that names a key twice is refused;
/// - the reply that names each once reads as `violated`, with its violation;
/// - `accepted` reads as itself.
#[test]
fn a_key_named_twice_in_a_reply_or_in_its_violation_is_refused() {
    let once = r#"{"verdict": "violated", "violation": {"at": "/slip_id", "expected": "a text", "found": "number"}}"#;
    let twice = [
        r#"{"verdict": "violated", "violation": {"at": "/slip_id", "at": "/other", "expected": "a text", "found": "number"}}"#,
        r#"{"verdict": "violated", "violation": {"at": "/slip_id", "expected": "a text", "expected": "a list", "found": "number"}}"#,
        r#"{"verdict": "violated", "violation": {"at": "/slip_id", "expected": "a text", "found": "number", "found": "date"}}"#,
        r#"{"verdict": "violated", "verdict": "accepted", "violation": {"at": "/slip_id", "expected": "a text", "found": "number"}}"#,
    ];

    for text in twice {
        assert!(
            serde_json::from_str::<SettleReplyRead>(text).is_err(),
            "{text}"
        );
    }
    let violation = ViolationRead {
        at: Pointer::root().key("slip_id"),
        expected: "a text".to_owned(),
        found: Word::Known(Found::Number),
    };
    assert_eq!(
        serde_json::from_str::<SettleReplyRead>(once).ok(),
        Some(SettleReplyRead::Violated(violation))
    );
    let beside = r#"{"verdict": "accepted", "violation": {"at": "/a", "at": "/b"}}"#;
    assert_eq!(
        serde_json::from_str::<SettleReplyRead>(beside).ok(),
        Some(SettleReplyRead::Accepted)
    );
}

/// A reply whose `verdict` is no text is refused, in what `beat` and `settle` answer: no later word is anything but a text (versions §2).
///
/// Scenario: what `beat` and `settle` answer is read with `verdict` 1, null and the list `["stop"]`, with no `verdict`, and as the list of one verdict's text.
///
/// Expected behavior:
/// - each is refused by both readers.
#[test]
fn a_reply_whose_verdict_is_no_text_is_refused() {
    let replies = [
        json!({"verdict": 1}),
        json!({"verdict": null}),
        json!({"verdict": ["stop"]}),
        json!({"later": "stop"}),
        json!(["stop"]),
    ];

    for reply in replies {
        assert_eq!(read::<BeatReplyRead>(&reply), None, "{reply}");
        assert_eq!(read::<SettleReplyRead>(&reply), None, "{reply}");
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
