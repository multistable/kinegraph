// SPDX-License-Identifier: Apache-2.0
//! What each test says of a subject that is missing: it is compared as null, and the tests of presence tell the two apart.

use kinegraph_predicate::{Comparand, Pattern, Predicate, Test};
use serde_json::{Value, json};

use crate::BOUNDS;

/// Returns each test, with whether it holds of a missing subject and of a null one.
fn table() -> Vec<(Test, bool, bool)> {
    let zero = Comparand::Number(0.into());
    vec![
        (Test::Equals(json!(null)), true, true),
        (Test::Equals(json!(0)), false, false),
        (Test::NotEquals(json!(null)), false, false),
        (Test::NotEquals(json!(0)), true, true),
        (Test::GreaterThan(zero.clone()), false, false),
        (Test::GreaterThanOrEqual(zero.clone()), false, false),
        (Test::LessThan(zero.clone()), false, false),
        (Test::LessThanOrEqual(zero), false, false),
        (Test::In(vec![json!(null)]), false, true),
        (Test::NotIn(vec![json!(null)]), true, false),
        (Test::Contains(json!("")), false, false),
        (Test::NotContains(json!("")), true, true),
        (Test::StartsWith(String::new()), false, false),
        (Test::EndsWith(String::new()), false, false),
        (
            Test::Matches(Pattern::new("", BOUNDS).unwrap()),
            false,
            false,
        ),
        (Test::Exists, false, true),
        (Test::NotExists, true, false),
        (Test::IsNull, false, true),
        (Test::IsNotNull, false, false),
        (Test::IsTruthy, false, false),
        (Test::IsFalsy, true, true),
    ]
}

/// A missing subject is compared as null, and is not there: `in` asks that it be there, and `exists` and `is_null` tell it from null, while `is_not_null` is false of both.
///
/// Scenario: each test of a missing subject, and of a subject that is null.
///
/// Expected behavior:
/// - each holds of each as the table says: `equals null` of both, `in [null]` and `exists` and `is_null` of null alone, `not_exists` of the missing one alone, `is_not_null` of neither.
#[test]
fn a_missing_subject_is_compared_as_null_and_is_not_there() {
    for (test, missing, null) in table() {
        assert_eq!(
            (test.holds(None), test.holds(Some(&Value::Null))),
            (missing, null),
            "{test:?}"
        );
    }
}

/// A predicate that reads no value for its subject tests it as missing, whatever joins the test.
///
/// Scenario: `not (exists a)`, and `a equals null or a is_truthy`, read where `a` gives no value.
///
/// Expected behavior:
/// - the first holds;
/// - the second holds, by its first condition.
#[test]
fn a_subject_that_reads_no_value_is_missing() {
    let not_there = Predicate::not(Predicate::test("a", Test::Exists), BOUNDS).unwrap();
    let null_or_truthy = Predicate::or(
        vec![
            Predicate::test("a", Test::Equals(json!(null))),
            Predicate::test("a", Test::IsTruthy),
        ],
        BOUNDS,
    )
    .unwrap();
    let mut read = |_: &&str| Ok::<_, ()>(None);

    assert_eq!(not_there.holds(&mut read), Ok(true));
    assert_eq!(null_or_truthy.holds(&mut read), Ok(true));
}
