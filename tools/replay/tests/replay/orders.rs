// SPDX-License-Identifier: Apache-2.0
//! Where order counts in a comparison, and what is compared beside the value: a set and pairs stand in no order, an object's keys do, and what JSON cannot say of a value and what a call left are compared too.

use replay::{Answer, Json, Returned, Slot, Type};

use crate::cases::{
    BIG, CLAIMED, CLOCKED_BESIDE, DATED, DRAWN_PAIRS, LEFT, NAMED_BEFORE, NESTED, ONE_KEY_TWICE,
    PAIRED, PAIRS, SET, SET_OF_A_SET, SPANNED, STAMPED, TIMED_BESIDE, TIMED_SET,
};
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

/// What a run made gives no member of a set or of pairs its place: members are ranked by their lines with drawn ids, instants and the spans that the recording marks taken out, and only then are the instants and spans that the recording marks read nowhere.
///
/// Scenario: the set that holds an instant of its run beside `b` is answered with `b` first and another instant; the set that holds one beside the year 2010, which the fixed instant ranks before and the run's own after, is answered with the run's own; the pairs whose keys hold drawn ids and whose values hold instants of the run are answered in the other order, with fresh ids and other instants; the pairs whose values hold a span of the run beside the notes `a` and `b` are answered in their order, with the spans 5 and 3.
///
/// Expected behavior:
/// - each answer makes its case equal: the two pairs with instants differ in what the run made alone, so either order of them is equal, and the spans, which would rank `b` first, rank neither.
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
    assert_equal(test, "7-runs.jsonl", SPANNED, |_| {
        let run = |id: &str, span: &str, note: &str| {
            Json::Array(vec![
                texts(&["agent", id]),
                object(&[("duration_ms", number(span)), ("note", text(note))]),
            ])
        };
        let pairs = Json::Array(vec![
            run("6f9619ff-8b86-4011-b42d-00cf4fc964ff", "5", "a"),
            run("a1b2c3d4-e5f6-4a7b-9c8d-0e1f2a3b4c5d", "3", "b"),
        ]);
        typed(pairs, "/out/returned", Type::Pairs)
    });
}

/// Members that tie once what a run makes is taken out are ranked by what is left of their lines: the question's instants as written, and each id met outside every set by its number.
///
/// Scenario: the set of the question's two instants is answered in each order; the answer that names two drawn ids and then holds them in a set is answered with fresh ids, the second of which is written before the first, and the set in each order; the set of an instant of the run, recorded as one fixed in 2000, and an instant of the question in 2010, is answered with an instant of this run in each order.
///
/// Expected behavior:
/// - the question's instants, and the ids met before the set, make their cases equal in either order;
/// - the run's instant beside the question's is unequal at `/out/returned/1` in either order: the run's own instant is read in ranking the members that tie, and the question's lies between the recorded one and this run's.
#[test]
fn members_that_tie_are_ranked_by_what_the_run_did_not_make() {
    let test = "members_that_tie_are_ranked_by_what_the_run_did_not_make";
    let dated: [Slot; 2] = [
        |_| {
            let set = texts(&["2010-05-05T00:00:00+00:00", "2011-06-06T00:00:00+00:00"]);
            typed(set, "/out/returned", Type::Set)
        },
        |_| {
            let set = texts(&["2011-06-06T00:00:00+00:00", "2010-05-05T00:00:00+00:00"]);
            typed(set, "/out/returned", Type::Set)
        },
    ];
    let named: [Slot; 2] = [|_| named([FIRST, SECOND]), |_| named([SECOND, FIRST])];
    for slot in dated {
        assert_equal(test, "7-runs.jsonl", DATED, slot);
    }
    for slot in named {
        assert_equal(test, "9-records.jsonl", NAMED_BEFORE, slot);
    }

    let clocked: [Slot; 2] = [
        |_| {
            let set = texts(&["2026-12-20T10:00:00+00:00", "2010-05-05T00:00:00+00:00"]);
            typed(set, "/out/returned", Type::Set)
        },
        |_| {
            let set = texts(&["2010-05-05T00:00:00+00:00", "2026-12-20T10:00:00+00:00"]);
            typed(set, "/out/returned", Type::Set)
        },
    ];
    for slot in clocked {
        let said = judged(test, "7-runs.jsonl", CLOCKED_BESIDE, slot);
        assert_eq!(
            unequal_at(&said).as_deref(),
            Some("/out/returned/1"),
            "{}",
            said.out
        );
    }
}

/// The first id that the answer of `named` names, written after the second.
const FIRST: &str = "f47ac10b-58cc-4372-a567-0e02b2c3d479";

/// The second id that the answer of `named` names, written before the first.
const SECOND: &str = "0e8f5c6a-1b2d-4c3e-9f4a-5b6c7d8e9f01";

/// Returns the answer that names `FIRST` and then `SECOND`, and holds them in a set in the order of `both`.
fn named(both: [&str; 2]) -> Answer {
    let answer = object(&[
        ("first", text(FIRST)),
        ("second", text(SECOND)),
        ("both", texts(&both)),
    ]);
    typed(answer, "/out/returned/both", Type::Set)
}

/// Members that differ in the question's ids are ranked by them before what the run clocked is read.
///
/// Scenario: the set of two members, each an instant of the run beside one of the question's two ids, recorded with instants that rank the first id first, is answered with instants of this run that rank it last, the members in each order.
///
/// Expected behavior:
/// - each answer makes its case equal: the question's ids give the members their places, and the run's instants give none.
#[test]
fn the_question_s_ids_rank_members_before_the_run_s_instants() {
    let test = "the_question_s_ids_rank_members_before_the_run_s_instants";
    let claimed: [Slot; 2] = [
        |_| claimed([OF_THE_LEFT, OF_THE_RIGHT]),
        |_| claimed([OF_THE_RIGHT, OF_THE_LEFT]),
    ];
    for slot in claimed {
        assert_equal(test, "7-runs.jsonl", CLAIMED, slot);
    }
}

/// The member of `CLAIMED` that holds the question's first id, at an instant of this run after the other's.
const OF_THE_LEFT: [&str; 2] = [
    "2026-12-20T10:00:05+00:00",
    "00000000-0000-4000-8000-000000000001",
];

/// The member of `CLAIMED` that holds the question's second id, at an instant of this run before the other's.
const OF_THE_RIGHT: [&str; 2] = [
    "2026-12-20T10:00:04+00:00",
    "00000000-0000-4000-8000-000000000002",
];

/// Returns the set of `CLAIMED` as this run answers it, its members `[at, of]` in the order of `members`.
fn claimed(members: [[&str; 2]; 2]) -> Answer {
    let set = members
        .iter()
        .map(|[at, of]| object(&[("at", text(at)), ("of", text(of))]))
        .collect();
    typed(Json::Array(set), "/out/returned", Type::Set)
}

/// The ids that a run drew are numbered once the sets are in order: the members of each set are met in the order in which they stand, a set within a set too, and a place where the slot says its engine drew an id moves with its member, and ranks it as a drawn id written as a version-4 UUID does.
///
/// Scenario: the pairs that map `a` to `x` and `b` to a drawn id are answered with `b` first, mapped to the number 17 at a place where the slot says it drew an id; the set of one set, whose members hold drawn ids after `x:` and `y:`, is answered with the inner members in the other order, with fresh ids; the set of `a` with a drawn id and `a` with `zz` is answered with 17 at a place where the slot says it drew an id, in each order.
///
/// Expected behavior:
/// - each answer makes its case equal.
#[test]
fn ids_are_numbered_once_the_sets_are_in_order() {
    let test = "ids_are_numbered_once_the_sets_are_in_order";
    assert_equal(test, "9-records.jsonl", DRAWN_PAIRS, |_| {
        let pairs = Json::Array(vec![
            Json::Array(vec![text("b"), number("17")]),
            texts(&["a", "x"]),
        ]);
        Answer::Returned(Returned {
            types: vec![("/out/returned".to_owned(), Type::Pairs)],
            drawn: vec!["/out/returned/0/1".to_owned()],
            ..returned(pairs)
        })
    });
    assert_equal(test, "9-records.jsonl", SET_OF_A_SET, |_| {
        let inner = texts(&[
            "y:6f9619ff-8b86-4011-b42d-00cf4fc964ff",
            "x:a1b2c3d4-e5f6-4a7b-9c8d-0e1f2a3b4c5d",
        ]);
        let types = ["/out/returned", "/out/returned/0"]
            .map(|at| (at.to_owned(), Type::Set))
            .to_vec();
        Answer::Returned(Returned {
            types,
            ..returned(Json::Array(vec![inner]))
        })
    });
    let twice: [Slot; 2] = [
        |_| {
            keyed_twice(
                [
                    Json::Array(vec![text("a"), number("17")]),
                    texts(&["a", "zz"]),
                ],
                0,
            )
        },
        |_| {
            keyed_twice(
                [
                    texts(&["a", "zz"]),
                    Json::Array(vec![text("a"), number("17")]),
                ],
                1,
            )
        },
    ];
    for slot in twice {
        assert_equal(test, "9-records.jsonl", ONE_KEY_TWICE, slot);
    }
}

/// Returns an answer of the set `members`, where the slot says that its engine drew the second of the member at `drawn`.
fn keyed_twice(members: [Json; 2], drawn: usize) -> Answer {
    Answer::Returned(Returned {
        types: vec![("/out/returned".to_owned(), Type::Set)],
        drawn: vec![format!("/out/returned/{drawn}/1")],
        ..returned(Json::Array(Vec::from(members)))
    })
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
