// SPDX-License-Identifier: Apache-2.0
//! How a predicate's subjects are read: which it names, which it asks for when it is evaluated, and what it does with a read that fails.

use kinegraph_predicate::{Predicate, Test};
use serde_json::{Value, json};

use crate::BOUNDS;

/// Returns `a equals 1 and (b exists or not c is_null)`.
fn written() -> Predicate<&'static str> {
    Predicate::and(
        vec![
            Predicate::test("a", Test::Equals(json!(1))),
            Predicate::or(
                vec![
                    Predicate::test("b", Test::Exists),
                    Predicate::not(Predicate::test("c", Test::IsNull), BOUNDS).unwrap(),
                ],
                BOUNDS,
            )
            .unwrap(),
        ],
        BOUNDS,
    )
    .unwrap()
}

/// A predicate names the subjects that it tests, in the order that they are written.
///
/// Scenario: `a equals 1 and (b exists or not c is_null)`.
///
/// Expected behavior:
/// - its subjects are `a`, `b` and `c`, in that order.
#[test]
fn a_predicate_names_its_subjects_in_order() {
    assert_eq!(written().subjects(), [&"a", &"b", &"c"]);
}

/// Conditions are taken in order, and what comes after the first that settles the answer is not read.
///
/// Scenario: `a equals 1 and (b exists or not c is_null)`, read once where `a` is 2, and once where `a` is 1 and `b` is there; each read is noted.
///
/// Expected behavior:
/// - the first does not hold, and reads `a` alone;
/// - the second holds, and reads `a` and `b` alone.
#[test]
fn what_comes_after_the_answer_is_settled_is_not_read() {
    for (a, holds, asked) in [
        (json!(2), false, vec!["a"]),
        (json!(1), true, vec!["a", "b"]),
    ] {
        let mut noted = Vec::new();
        let mut read = |subject: &&'static str| {
            noted.push(*subject);
            Ok::<_, ()>(Some(if *subject == "a" {
                a.clone()
            } else {
                Value::Null
            }))
        };

        assert_eq!(written().holds(&mut read), Ok(holds));
        assert_eq!(noted, asked);
    }
}

/// A read that fails stops the evaluation, and its error is given back as it was.
///
/// Scenario: `a equals 1 and (b exists or not c is_null)`, where `a` is 1 and the read of `b` fails.
///
/// Expected behavior:
/// - the evaluation gives the error of the read of `b`.
#[test]
fn a_read_that_fails_gives_back_its_error() {
    let mut read = |subject: &&'static str| match *subject {
        "a" => Ok(Some(json!(1))),
        other => Err(format!("no {other}")),
    };

    assert_eq!(written().holds(&mut read), Err("no b".to_owned()));
}
