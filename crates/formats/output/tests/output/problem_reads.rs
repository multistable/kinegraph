// SPDX-License-Identifier: Apache-2.0
//! A problem as a client reads it: every problem that the crate writes, one of a reason that this build does not know, and what is not a problem, against the schema's verdict.

use kinegraph_output::{Class, ProblemRead, Reason};
use serde_json::{Value, json};

use crate::problems::{NOT_YET, SCHEMA, written};
use crate::schemas::complaints_at;

/// Returns `value` read as a problem, or none where it is refused.
fn read(value: &Value) -> Option<ProblemRead> {
    serde_json::from_value(value.clone()).ok()
}

/// Returns the problem of a reason that a later version could add, `gone`, which the schema takes and names in no clause.
fn later() -> Value {
    json!({
        "type": "/v1/reasons/gone",
        "status": 410,
        "title": "It is gone.",
        "code": "not_found",
        "reason": "gone",
        "details": {"since": 3},
        "fix": "Ask for another.",
    })
}

/// Every problem that the crate writes is read, with the members that it wrote, and names its reason.
///
/// Scenario: the problem of each reason of which one can be made is written, with every key of details that the reason states, and read.
///
/// Expected behavior:
/// - each is read;
/// - its address, status, title, class, reason's name, details and fix are the written members, and its class is its reason's;
/// - it names the reason that it was written of.
#[test]
fn every_problem_that_is_written_is_read_with_its_members() {
    for reason in Reason::ALL
        .into_iter()
        .filter(|reason| !NOT_YET.contains(reason))
    {
        let problem = written(reason).unwrap();
        let read = read(&problem).unwrap();
        let members = json!({
            "type": read.address(),
            "status": read.status(),
            "title": read.title(),
            "code": read.class().name(),
            "reason": read.reason_name(),
            "details": read.details(),
            "fix": read.fix(),
        });

        assert_eq!(members, problem, "{}", reason.name());
        assert_eq!(read.class(), reason.class(), "{}", reason.name());
        assert_eq!(read.reason(), Some(reason));
    }
}

/// A problem of a reason that this build does not know is read, by its class, and names no reason of this build.
///
/// Scenario: the problem of `gone`, with details of its own and a member that no problem writes, is read.
///
/// Expected behavior:
/// - it is read, of the class `not_found`, with the reason's name `gone` and its details;
/// - it names no reason of this build.
#[test]
fn a_problem_of_a_reason_that_this_build_does_not_know_is_read_by_its_class() {
    let mut problem = later();
    problem["instance"] = json!("/v1/spaces/team-a");
    let read = read(&problem).unwrap();

    assert_eq!(read.class(), Class::NotFound);
    assert_eq!(read.reason_name(), "gone");
    assert_eq!(read.details().get("since"), Some(&json!(3)));
    assert_eq!(read.reason(), None);
}

/// What lacks a member, or holds one of a form that the schema does not take, is not a problem: what the reader refuses, the schema refuses.
///
/// Scenario: the problem of `gone` is planted with one fault at a time: each of its seven members taken out; a `code` that is no class; an address of another form; a status of 399, 600 and 200; a reason's name with a capital, a doubled underscore, a trailing underscore, and none; and details that are a list.
///
/// Expected behavior:
/// - each planted problem is refused by the reader;
/// - each has a complaint from the schema, which the unplanted problem does not.
#[test]
fn what_lacks_a_member_or_is_of_another_form_is_not_a_problem() {
    assert_eq!(complaints_at(SCHEMA, &later()), Ok(Vec::new()));
    let mut planted: Vec<Value> = [
        "type", "status", "title", "code", "reason", "details", "fix",
    ]
    .into_iter()
    .map(|member| {
        let mut problem = later();
        problem.as_object_mut().unwrap().remove(member);
        problem
    })
    .collect();
    for (member, value) in [
        ("code", json!("lost")),
        ("code", json!("NotFound")),
        ("type", json!("/v2/reasons/gone")),
        ("type", json!("/v1/reasons/Gone")),
        ("status", json!(399)),
        ("status", json!(600)),
        ("status", json!(200)),
        ("reason", json!("Gone")),
        ("reason", json!("a__b")),
        ("reason", json!("gone_")),
        ("reason", json!("")),
        ("details", json!([])),
    ] {
        let mut problem = later();
        problem[member] = value;
        planted.push(problem);
    }

    for problem in planted {
        assert_eq!(read(&problem), None, "{problem}");
        assert_ne!(complaints_at(SCHEMA, &problem), Ok(Vec::new()), "{problem}");
    }
}
