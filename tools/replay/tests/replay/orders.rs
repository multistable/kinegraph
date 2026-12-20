// SPDX-License-Identifier: Apache-2.0
//! Where order counts in a comparison, and what is compared beside the value: a set and pairs stand in no order, an object's keys do, and what JSON cannot say of a value and what a call left are compared too.

use replay::{Answer, Json, Returned, Type};

use crate::cases::{BIG, LEFT, NESTED, PAIRED, PAIRS, SET, STAMPED, TIMED_BESIDE, TIMED_SET};
use crate::comparing::{assert_equal, judged, unequal_at};
use crate::stand_in::{answer, number, object, returned, text, typed};

/// Returns an array of the texts `items`.
fn texts(items: &[&str]) -> Json {
    Json::Array(items.iter().map(|item| text(item)).collect())
}

/// Returns a pair of the key `[letter, number]` and `value`.
fn pair(letter: &str, written: &str, value: &str) -> Json {
    Json::Array(vec![
        Json::Array(vec![text(letter), number(written)]),
        text(value),
    ])
}

/// A set, and a mapping written as pairs, are compared in no order; their members are.
///
/// Scenario: the case of the set `c`, `a`, `b` is answered with the set `a`, `b`, `c`, then with `a`, `b`, `d`; the case of two pairs is answered with them in the other order; the case of a set of two sets is answered with each set in the other order.
///
/// Expected behavior:
/// - the set in another order, the pairs in another order and the set of sets in another order make their cases equal;
/// - the set with another member is unequal at `/out/returned/2`.
#[test]
fn a_set_and_pairs_are_compared_in_no_order() {
    let test = "a_set_and_pairs_are_compared_in_no_order";
    assert_equal(test, "3-expressions.jsonl", SET, |_| {
        typed(texts(&["a", "b", "c"]), "/out/returned", Type::Set)
    });
    assert_equal(test, "3-expressions.jsonl", PAIRS, |_| {
        let pairs = Json::Array(vec![pair("a", "1", "x"), pair("b", "2", "y")]);
        typed(pairs, "/out/returned", Type::Pairs)
    });
    assert_equal(test, "3-expressions.jsonl", NESTED, |_| {
        let sets = Json::Array(vec![texts(&["c", "d"]), texts(&["a", "b"])]);
        let types = ["/out/returned", "/out/returned/0", "/out/returned/1"]
            .map(|at| (at.to_owned(), Type::Set))
            .to_vec();
        Answer::Returned(Returned {
            types,
            ..returned(sets)
        })
    });

    let said = judged(test, "3-expressions.jsonl", SET, |_| {
        typed(texts(&["a", "b", "d"]), "/out/returned", Type::Set)
    });

    assert_eq!(unequal_at(&said).as_deref(), Some("/out/returned/2"));
}

/// What a run made gives no member of a set or of pairs its place: members are ranked by their lines with drawn ids and instants taken out, and only then are the instants that the recording marks read nowhere.
///
/// Scenario: the set that holds an instant of its run beside `b` is answered with `b` first and another instant; the set that holds one beside the year 2010, which the fixed instant ranks before and the run's own after, is answered with the run's own; the pairs whose keys hold drawn ids and whose values hold instants of the run are answered in the other order, with fresh ids and other instants.
///
/// Expected behavior:
/// - both answers make their cases equal: the two pairs differ in what the run made alone, so either order of them is equal.
#[test]
fn what_a_run_made_gives_no_member_its_place() {
    let test = "what_a_run_made_gives_no_member_its_place";
    assert_equal(test, "7-runs.jsonl", TIMED_SET, |_| {
        let set = texts(&["b", "2026-12-20T10:00:00+00:00"]);
        typed(set, "/out/returned", Type::Set)
    });
    assert_equal(test, "7-runs.jsonl", TIMED_BESIDE, |_| {
        let set = texts(&["2010", "2026-12-20T10:00:00+00:00"]);
        typed(set, "/out/returned", Type::Set)
    });
    assert_equal(test, "5-decisions.jsonl", PAIRED, |_| {
        let run = |id: &str, at: &str| {
            Json::Array(vec![
                texts(&["agent", id]),
                object(&[("started_at", text(at)), ("note", text("ran"))]),
            ])
        };
        let pairs = Json::Array(vec![
            run(
                "6f9619ff-8b86-4011-b42d-00cf4fc964ff",
                "2026-12-20T10:00:05+00:00",
            ),
            run(
                "a1b2c3d4-e5f6-4a7b-9c8d-0e1f2a3b4c5d",
                "2026-12-20T10:00:04+00:00",
            ),
        ]);
        typed(pairs, "/out/returned", Type::Pairs)
    });
}

/// An object's keys are compared in their order: the same members in another order are unequal at the object.
///
/// Scenario: the case that stamps `dawn` is answered with its three members, the instant first, each of what JSON writes as the recorded one was.
///
/// Expected behavior:
/// - the answer is unequal at `/out/returned`, the object itself.
#[test]
fn an_object_s_keys_are_compared_in_their_order() {
    let said = judged(
        "an_object_s_keys_are_compared_in_their_order",
        "7-runs.jsonl",
        STAMPED,
        |_| {
            answer(object(&[
                ("at", text("2026-12-20T10:00:00+00:00")),
                ("label", text("dawn")),
                ("duration_ms", number("0")),
            ]))
        },
    );

    assert_eq!(unequal_at(&said).as_deref(), Some("/out/returned"));
}

/// What JSON cannot say of a value is compared with the value, and so is what a call left of its arguments.
///
/// Scenario: the case of a whole number past 2 to the 53rd is answered with it typed as one, then untyped; the case of a set is answered with an array untyped; the case that left an argument changed is answered with what it left, then with `2.0` in place of `2`.
///
/// Expected behavior:
/// - the typed number, and what was left as recorded, make their cases equal;
/// - the untyped number and the untyped array are unequal at `/out/returned`;
/// - `2.0` is unequal at `/out/left/tokens/0`.
#[test]
fn types_and_what_was_left_are_compared_too() {
    let test = "types_and_what_was_left_are_compared_too";
    assert_equal(test, "6-simulations.jsonl", BIG, |_| {
        typed(
            number("1152921504606846976"),
            "/out/returned",
            Type::Integer,
        )
    });
    assert_equal(test, "5-decisions.jsonl", LEFT, |_| {
        let left = vec![("tokens".to_owned(), Json::Array(vec![number("2")]))];
        Answer::Returned(Returned {
            left,
            ..returned(Json::Null)
        })
    });

    let untyped = judged(test, "6-simulations.jsonl", BIG, |_| {
        answer(number("1152921504606846976"))
    });
    let unset = judged(test, "3-expressions.jsonl", SET, |_| {
        answer(texts(&["a", "b", "c"]))
    });
    let other = judged(test, "5-decisions.jsonl", LEFT, |_| {
        let left = vec![("tokens".to_owned(), Json::Array(vec![number("2.0")]))];
        Answer::Returned(Returned {
            left,
            ..returned(Json::Null)
        })
    });

    assert_eq!(unequal_at(&untyped).as_deref(), Some("/out/returned"));
    assert_eq!(unequal_at(&unset).as_deref(), Some("/out/returned"));
    assert_eq!(unequal_at(&other).as_deref(), Some("/out/left/tokens/0"));
}
