// SPDX-License-Identifier: Apache-2.0
//! How the worker's three bodies are read, against worker §3, API §7.1 and errors §1: each written body is read back as itself, and a body is refused where a member is missing, more or in another form than the call's schema states, by its reader alone. An attempt's number is read up to its most in each body, and in the job that a worker is handed, from which a body takes it.

use std::num::NonZeroU32;

use kinegraph_runs::{Beat, Failure, Job, Settle, Settlement, Take};
use serde_json::{Value, json};

use crate::literals::{read, written};
use crate::worker::planting::{as_list, with as planted};
use crate::worker::values;

/// Each body that a worker writes is read back as itself, and its version and its attempt's number are read where they are written with a zero fraction.
///
/// Scenario: a bare `take`, a whole one, a `beat`, and a `settle` with a result, a bare failure and a full one are written and read; then the `beat` and the `settle` with a result are read with `protocol` 1.0 and `attempt` 1.0, and with a result of null.
///
/// Expected behavior:
/// - each is read as the value that was written;
/// - `1.0` is read as `1` in both members, and a result of null is a result that holds null.
#[test]
fn each_body_is_read_back_as_it_was_written() {
    assert_eq!(
        read::<Take>(&written(&values::bare_take())),
        Some(values::bare_take())
    );
    assert_eq!(
        read::<Take>(&written(&values::take())),
        Some(values::take())
    );
    assert_eq!(
        read::<Beat>(&written(&values::beat())),
        Some(values::beat())
    );
    for settle in values::settles() {
        assert_eq!(read::<Settle>(&written(&settle)), Some(settle));
    }

    let beat = planted(&written(&values::beat()), "", "protocol", Some(json!(1.0)));
    let beat = planted(&beat, "", "attempt", Some(json!(1.0)));
    assert_eq!(read::<Beat>(&beat), Some(values::beat()));
    let [result, _, _] = values::settles();
    let settle = planted(&written(&result), "", "protocol", Some(json!(1.0)));
    let settle = planted(&settle, "", "attempt", Some(json!(1.0)));
    assert_eq!(read::<Settle>(&settle), Some(result.clone()));
    let null = planted(&settle, "", "result", Some(Value::Null));
    assert_eq!(
        read::<Settle>(&null).map(|read| read.settlement),
        Some(Settlement::Result(Value::Null))
    );
}

/// A `take` is refused where a member is missing that the call needs, is one more, or is in another form than its schema states.
///
/// Scenario: the whole `take` is planted with one fault at a time and read: no `protocol`, the protocol 2, `"1"` and 1.5; no `name`, and a name that is a number; no `build`; no `kinds`, no kind, and a kind with no version; no `max_jobs`, 0, 101 and 1.5 jobs; a wait of 61 seconds, of -1 and of null; a member `note`; and the body written as the list of its members.
///
/// Expected behavior:
/// - each is refused.
#[test]
fn a_take_is_refused_where_a_member_is_not_as_its_schema_states() {
    let take = written(&values::take());
    let faults = [
        ("protocol", None),
        ("protocol", Some(json!(2))),
        ("protocol", Some(json!("1"))),
        ("protocol", Some(json!(1.5))),
        ("name", None),
        ("name", Some(json!(1))),
        ("build", None),
        ("kinds", None),
        ("kinds", Some(json!([]))),
        ("kinds", Some(json!(["shop.refund"]))),
        ("max_jobs", None),
        ("max_jobs", Some(json!(0))),
        ("max_jobs", Some(json!(101))),
        ("max_jobs", Some(json!(1.5))),
        ("wait_seconds", Some(json!(61))),
        ("wait_seconds", Some(json!(-1))),
        ("wait_seconds", Some(Value::Null)),
        ("note", Some(json!("one more"))),
    ];

    for (member, to) in faults {
        let planted = planted(&take, "", member, to);
        assert_eq!(read::<Take>(&planted), None, "{planted}");
    }
    assert_eq!(read::<Take>(&as_list(&take)), None);
}

/// A `beat` is refused where a member is missing that the call needs, is one more, or is in another form than its schema states.
///
/// Scenario: the `beat` is planted with one fault at a time and read: no `protocol`, and the protocol 2; no `key`, a key of null and one that is a number; no `attempt`, and the attempt 0, 1.5, -1, `"1"` and 2^32; a member `note`; and the body written as the list of its members.
///
/// Expected behavior:
/// - each is refused.
#[test]
fn a_beat_is_refused_where_a_member_is_not_as_its_schema_states() {
    let beat = written(&values::beat());
    let faults = [
        ("protocol", None),
        ("protocol", Some(json!(2))),
        ("key", None),
        ("key", Some(Value::Null)),
        ("key", Some(json!(1))),
        ("attempt", None),
        ("attempt", Some(json!(0))),
        ("attempt", Some(json!(1.5))),
        ("attempt", Some(json!(-1))),
        ("attempt", Some(json!("1"))),
        ("attempt", Some(json!(4_294_967_296_u64))),
        ("note", Some(json!("one more"))),
    ];

    for (member, to) in faults {
        let planted = planted(&beat, "", member, to);
        assert_eq!(read::<Beat>(&planted), None, "{planted}");
    }
    assert_eq!(read::<Beat>(&as_list(&beat)), None);
}

/// A `settle` is refused where it holds both a result and a failure, or neither, and where a member of the body or of its failure is missing, one more, or in another form than its schema states.
///
/// Scenario: the `settle` with a full failure is planted with one fault at a time and read: a result beside the failure; no failure; the protocol 2; the attempt 0; a member `note` on the body and on the failure; the failure written as the list of its members; an error type `busy`; no message; no `retryable`, and one that is a text; a wait of -1 seconds and of null; details of null and that are a list.
///
/// Expected behavior:
/// - each is refused.
#[test]
fn a_settle_is_refused_where_a_member_is_not_as_its_schema_states() {
    let [_, _, full] = values::settles();
    let settle = written(&full);
    let failure = settle["failure"].clone();
    let faults = [
        ("", "result", Some(json!({"refund": "R-9"}))),
        ("", "failure", None),
        ("", "protocol", Some(json!(2))),
        ("", "attempt", Some(json!(0))),
        ("", "note", Some(json!("one more"))),
        ("", "failure", Some(as_list(&failure))),
        ("/failure", "note", Some(json!("one more"))),
        ("/failure", "type", Some(json!("busy"))),
        ("/failure", "message", None),
        ("/failure", "retryable", None),
        ("/failure", "retryable", Some(json!("yes"))),
        ("/failure", "retry_after_seconds", Some(json!(-1))),
        ("/failure", "retry_after_seconds", Some(Value::Null)),
        ("/failure", "details", Some(Value::Null)),
        ("/failure", "details", Some(json!([]))),
    ];

    for (at, member, to) in faults {
        let planted = planted(&settle, at, member, to);
        assert_eq!(read::<Settle>(&planted), None, "{planted}");
    }
    assert_eq!(read::<Settle>(&as_list(&settle)), None);
}

/// An attempt's number is read up to its most, 4294967295, and refused past it, in each body that names an attempt and in the job that a worker is handed.
///
/// Scenario: the `beat`, the `settle` with a result, the one with a full failure, and the full job are each read with `attempt` 4294967295, and then with 4294967296.
///
/// Expected behavior:
/// - each is read with the attempt 4294967295;
/// - each is refused with the attempt 4294967296.
#[test]
fn an_attempt_is_read_up_to_its_most_and_refused_past_it() {
    let most = NonZeroU32::MAX;
    let past = json!(u64::from(u32::MAX) + 1);
    let [result, _, full] = values::settles();
    let beat = written(&values::beat());
    let settles = [written(&result), written(&full)];
    let job = written(&values::full_job("team-a".parse().unwrap()));

    let at_most = |body: &Value| planted(body, "", "attempt", Some(json!(most.get())));
    assert_eq!(
        read::<Beat>(&at_most(&beat)).map(|beat| beat.attempt),
        Some(most)
    );
    for settle in &settles {
        assert_eq!(
            read::<Settle>(&at_most(settle)).map(|settle| settle.attempt),
            Some(most)
        );
        let planted = planted(settle, "", "attempt", Some(past.clone()));
        assert_eq!(read::<Settle>(&planted), None, "{planted}");
    }
    assert_eq!(
        read::<Job>(&at_most(&job)).map(|job| job.attempt),
        Some(most)
    );
    let beat_past = planted(&beat, "", "attempt", Some(past.clone()));
    assert_eq!(read::<Beat>(&beat_past), None);
    let job_past = planted(&job, "", "attempt", Some(past));
    assert_eq!(read::<Job>(&job_past), None);
}

/// A failure read alone, as a record's part and a library read it, is read past a member that it does not know.
///
/// Scenario: the full failure, with a member `note` more, is read alone.
///
/// Expected behavior:
/// - it is read as the full failure.
#[test]
fn a_failure_read_alone_is_read_past_a_member_more() {
    let failure = planted(
        &written(&values::full_failure()),
        "",
        "note",
        Some(json!("read past")),
    );

    assert_eq!(read::<Failure>(&failure), Some(values::full_failure()));
}
