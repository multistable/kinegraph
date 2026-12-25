// SPDX-License-Identifier: Apache-2.0
//! A problem as a client reads it: every problem that the crate writes, one of a reason that this build does not know, and what is not a problem, against the schema's verdict, with the way in which the reader and the schema differ.

use kinegraph_output::{Class, ProblemRead, Reason};
use serde_json::{Value, json};

use crate::problems::{NOT_YET, SCHEMA, gone_since, written};
use crate::schemas::{complaints_at, validator_at};

/// Returns `value` read as a problem, or none where it is refused.
fn read(value: &Value) -> Option<ProblemRead> {
    serde_json::from_value(value.clone()).ok()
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
    let mut problem = gone_since();
    problem["instance"] = json!("/v1/spaces/team-a");
    let read = read(&problem).unwrap();

    assert_eq!(read.class(), Class::NotFound);
    assert_eq!(read.reason_name(), "gone");
    assert_eq!(read.details().get("since"), Some(&json!(3)));
    assert_eq!(read.reason(), None);
}

/// What lacks a member, or holds a member that the schema does not take, is not a problem: each such fault that the reader refuses, the schema refuses.
///
/// Scenario: the problem of `gone` is planted with one fault at a time: each of its seven members taken out; a `code` that is no class; an address of another version, of a capital, and of a digit; a status of 399, 600 and 200; a reason's name with a capital, a digit, a hyphen, a doubled underscore, a trailing underscore, and none; and details that are a list.
///
/// Expected behavior:
/// - each planted problem is refused by the reader;
/// - each has a complaint from the schema, which the unplanted problem does not.
#[test]
fn what_lacks_a_member_or_holds_one_that_the_schema_does_not_take_is_not_a_problem() {
    assert_eq!(complaints_at(SCHEMA, &gone_since()), Ok(Vec::new()));
    let mut planted: Vec<Value> = [
        "type", "status", "title", "code", "reason", "details", "fix",
    ]
    .into_iter()
    .map(|member| {
        let mut problem = gone_since();
        problem.as_object_mut().unwrap().remove(member);
        problem
    })
    .collect();
    for (member, value) in [
        ("code", json!("lost")),
        ("code", json!("NotFound")),
        ("type", json!("/v2/reasons/gone")),
        ("type", json!("/v1/reasons/Gone")),
        ("type", json!("/v1/reasons/gone1")),
        ("status", json!(399)),
        ("status", json!(600)),
        ("status", json!(200)),
        ("reason", json!("Gone")),
        ("reason", json!("gone1")),
        ("reason", json!("go-ne")),
        ("reason", json!("a__b")),
        ("reason", json!("gone_")),
        ("reason", json!("")),
        ("details", json!([])),
    ] {
        let mut problem = gone_since();
        problem[member] = value;
        planted.push(problem);
    }

    for problem in planted {
        assert_eq!(read(&problem), None, "{problem}");
        assert_ne!(complaints_at(SCHEMA, &problem), Ok(Vec::new()), "{problem}");
    }
}

/// A problem whose status is either end of its range is read with that status, as the schema takes it.
///
/// Scenario: the problem of `gone` is read with its status 400, the least, and again with 599, the most.
///
/// Expected behavior:
/// - each is read, with the status that it was written with;
/// - the schema has no complaint of either.
#[test]
fn a_status_at_either_end_of_its_range_is_read() {
    for status in [400, 599] {
        let mut problem = gone_since();
        problem["status"] = json!(status);

        assert_eq!(read(&problem).map(|read| read.status()), Some(status));
        assert_eq!(complaints_at(SCHEMA, &problem), Ok(Vec::new()), "{status}");
    }
}

/// A reason's name is read exactly where the schema takes it, in `reason` and at the end of `type`.
///
/// Scenario: every text of at most four characters, each of `a`, `z`, `_`, `A`, `1`, `-` and `é`, is put as the problem of `gone`'s `reason`, and again as the name at the end of its `type`.
///
/// Expected behavior:
/// - each problem is read exactly where the schema has no complaint of it.
#[test]
fn a_reasons_name_is_read_exactly_where_the_schema_takes_it() {
    let mut texts = vec![String::new()];
    let mut longer = vec![String::new()];
    for _ in 0..4 {
        longer = longer
            .iter()
            .flat_map(|text| {
                ['a', 'z', '_', 'A', '1', '-', 'é'].map(|next| format!("{text}{next}"))
            })
            .collect();
        texts.extend(longer.iter().cloned());
    }

    let schema = validator_at(SCHEMA).unwrap();
    for text in texts {
        for (member, value) in [
            ("reason", json!(text)),
            ("type", json!(format!("/v1/reasons/{text}"))),
        ] {
            let mut problem = gone_since();
            problem[member] = value;
            assert_eq!(
                read(&problem).is_some(),
                schema.is_valid(&problem),
                "{problem}"
            );
        }
    }
}

/// The reader takes a whole number written with a zero fraction as the schema does, and differs from the schema in one way, of a form that no server writes: a problem written as the list of its members, which the reader takes and the schema refuses.
///
/// Scenario: the problem of `gone` is read with its status written as `410.0`; and as the list of its seven members in their order.
///
/// Expected behavior:
/// - the status written with a zero fraction is read as `410`, the problem as it is read written whole, and the schema has no complaint of it;
/// - the list is read as the problem, and the schema complains of it.
#[test]
fn the_reader_takes_a_zero_fraction_as_the_schema_does_and_a_problem_as_a_list() {
    let mut fraction = gone_since();
    fraction["status"] = json!(410.0);
    let problem = gone_since();
    let listed = json!([
        problem["type"],
        problem["status"],
        problem["title"],
        problem["code"],
        problem["reason"],
        problem["details"],
        problem["fix"],
    ]);

    assert_eq!(read(&fraction), read(&problem));
    assert!(read(&fraction).is_some());
    assert_eq!(complaints_at(SCHEMA, &fraction), Ok(Vec::new()));
    assert_eq!(read(&listed), read(&problem));
    assert_ne!(complaints_at(SCHEMA, &listed), Ok(Vec::new()));
}

/// A problem that no line could carry is not read: one of a reason that this build knows with another class, and one that names a reason of the program's own. A leaf meets such a reply as `reply_unread` (command line §5).
///
/// Scenario: the problem of `gone` is read with the reason `forbidden` and the class `transient`; with the reason `unknown_leaf`, one of the program's own, and the class `invalid_input`; and with `forbidden` and its own class.
///
/// Expected behavior:
/// - neither is read;
/// - `forbidden` with its own class, `refused`, is read.
#[test]
fn a_problem_that_no_line_could_carry_is_not_read() {
    let named = |reason: &str, code: &str| {
        let mut problem = gone_since();
        problem["type"] = json!(format!("/v1/reasons/{reason}"));
        problem["reason"] = json!(reason);
        problem["code"] = json!(code);
        problem
    };

    assert!(read(&named("forbidden", "transient")).is_none());
    assert!(read(&named("unknown_leaf", "invalid_input")).is_none());
    assert!(read(&named("forbidden", "refused")).is_some());
}
