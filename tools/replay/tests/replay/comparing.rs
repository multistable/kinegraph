// SPDX-License-Identifier: Apache-2.0
//! How a case is judged once its slot is filled: what a slot answers is compared with what was recorded, as the line writes it, apart from what a run makes.

use replay::{Answer, Json, Returned, Slot, Type};

use crate::cases::{
    ADDS, BOTH, DRAWN, DRAWN_IN_A_SET, KEYED, PICKED, REFUSES, STAMPED, TIMED_KEY, TWINS,
};
use crate::folder::{Folder, Said};
use crate::stand_in::{FIXED, answer, number, object, returned, text, typed};

/// Returns what the referee says of the one case `case`, in the vector file `file`, whose slot is `slot`.
pub(crate) fn judged(test: &str, file: &str, case: &str, slot: Slot) -> Said {
    let folder = Folder::new(test);
    folder.vectors(file, &[case]);
    folder.judge("check", &|_, _| Some(slot))
}

/// Returns where the referee says that a case is answered otherwise; none where it says no such thing.
pub(crate) fn unequal_at(said: &Said) -> Option<String> {
    let findings = said.findings();
    let (_, _, message) = findings.iter().find(|(rule, _, _)| rule == "unequal")?;
    let at = message.split("at `").nth(1)?.split('`').next()?;
    Some(at.to_owned())
}

/// Asserts that the slot `slot` makes the one case `case` equal: the referee finds only that `passed.txt` lacks it.
pub(crate) fn assert_equal(test: &str, file: &str, case: &str, slot: Slot) {
    let said = judged(test, file, case, slot);
    let rules: Vec<String> = said
        .findings()
        .into_iter()
        .map(|(rule, _, _)| rule)
        .collect();
    assert_eq!(rules, ["passed"], "{}", said.out);
    assert!(
        said.err.ends_with("1 cases: 1 equal, 0 unequal, 0 open\n"),
        "{}",
        said.err
    );
}

/// Returns the answer of the case that stamps `dawn`, with `label`, the instant `at` and the span `span`.
fn stamped(label: &str, at: Json, span: Json) -> Json {
    object(&[("label", text(label)), ("at", at), ("duration_ms", span)])
}

/// Returns the answer of the case that makes a child of the question's id, the child being `id`.
fn child(id: Json) -> Json {
    object(&[
        ("parent", text(FIXED)),
        ("child", id),
        ("note", text("made")),
    ])
}

/// A slot that answers as recorded makes its case equal; once written to `passed.txt`, the folder holds.
///
/// Scenario: the case that adds 1 and 2.5 stands alone; a stand-in slot answers 3.5; the referee checks, writes, and checks again.
///
/// Expected behavior:
/// - the first check finds one fault of the rule `passed`, at the case's line: `passed.txt` lacks it;
/// - `write` puts the case's id in `passed.txt`;
/// - the second check exits 0 with no finding, and says that the case is equal.
#[test]
fn a_slot_that_answers_as_recorded_makes_its_case_equal() {
    let folder = Folder::new("a_slot_that_answers_as_recorded_makes_its_case_equal");
    folder.vectors("3-expressions.jsonl", &[ADDS]);
    let slots = |_: usize, call: &str| {
        (call == "add").then_some((|_: &Json| answer(number("3.5"))) as Slot)
    };

    let first = folder.judge("check", &slots);
    let written = folder.judge("write", &slots);
    let second = folder.judge("check", &slots);

    let line = format!("{}:1", folder.path("vectors/3-expressions.jsonl"));
    assert_eq!(first.places(), [("passed".to_owned(), line)]);
    assert_eq!(
        (written.exit, folder.read("passed.txt")),
        (Some(0), "3/add/1519e2f276\n".to_owned())
    );
    assert_eq!((second.exit, second.out.as_str()), (Some(0), ""));
    assert!(
        second
            .err
            .ends_with("1 cases: 1 equal, 0 unequal, 0 open\n"),
        "{}",
        second.err
    );
}

/// A slot that answers otherwise makes its case unequal, at the first place where the answers differ: a number keeps its text, and an answer its form.
///
/// Scenario: a stand-in slot answers the case that adds 1 and 2.5 with 3.50, with the text `3.5`, with a refusal, with 3.5 typed as a whole number past 2 to the 53rd, and with 3.5 and an argument it changed.
///
/// Expected behavior:
/// - each answer is a finding of the rule `unequal`, and the run exits 1;
/// - the finding names where the answer first differs: `/out/returned` for the number, the text, the refusal, which holds nothing there, and the type, and `/out/left` for what was left.
#[test]
fn a_slot_that_answers_otherwise_makes_its_case_unequal() {
    let planted: [(Slot, &str); 5] = [
        (|_| answer(number("3.50")), "/out/returned"),
        (|_| answer(text("3.5")), "/out/returned"),
        (|_| Answer::Refused("NoSum".to_owned()), "/out/returned"),
        (
            |_| typed(number("3.5"), "/out/returned", Type::Integer),
            "/out/returned",
        ),
        (
            |_| {
                let left = vec![("left".to_owned(), number("2"))];
                Answer::Returned(Returned {
                    left,
                    ..returned(number("3.5"))
                })
            },
            "/out/left",
        ),
    ];
    for (slot, at) in planted {
        let said = judged(
            "a_slot_that_answers_otherwise_makes_its_case_unequal",
            "3-expressions.jsonl",
            ADDS,
            slot,
        );

        assert_eq!(said.exit, Some(1));
        assert_eq!(unequal_at(&said).as_deref(), Some(at), "{}", said.out);
    }
}

/// A refusal is compared by its error alone, never by its wording.
///
/// Scenario: the case that refused to add a text to a number, its wording beside it, is answered by a refusal of the same error, then of another.
///
/// Expected behavior:
/// - the same error makes the case equal;
/// - another is unequal at `/out/refused/error`.
#[test]
fn a_refusal_is_compared_by_its_error_alone() {
    let test = "a_refusal_is_compared_by_its_error_alone";
    assert_equal(test, "3-expressions.jsonl", REFUSES, |_| {
        Answer::Refused("NoSum".to_owned())
    });

    let said = judged(test, "3-expressions.jsonl", REFUSES, |_| {
        Answer::Refused("NoNumber".to_owned())
    });

    assert_eq!(unequal_at(&said).as_deref(), Some("/out/refused/error"));
}

/// What a run clocked is compared nowhere, where the recording marks it: the answer holds there what JSON writes as the recorded value was, and nothing else of it is read.
///
/// Scenario: the case that stamps `dawn`, whose recording marks its instant and its span, is answered with another instant and span; then with an instant spelled otherwise and a longer span; then with an object for the instant; then with a text for the span; then with another label. Last, the case keyed by an instant of its run is answered keyed by another instant, then keyed by the recorded instant with `misfired` in place of `fired`.
///
/// Expected behavior:
/// - the first two answers make the case equal;
/// - the object is unequal at `/out/returned/at`, and the text at `/out/returned/duration_ms`;
/// - the other label is unequal at `/out/returned/label`;
/// - the other key is unequal at the recorded key's place, and the same key with another value at that place too: a mark whose last step is an instant names the name, which is compared as it is written, with what it holds.
#[test]
fn what_a_run_clocked_is_compared_nowhere() {
    let test = "what_a_run_clocked_is_compared_nowhere";
    assert_equal(test, "7-runs.jsonl", STAMPED, |_| {
        answer(stamped(
            "dawn",
            text("2026-12-20T10:00:00+00:00"),
            number("7"),
        ))
    });
    assert_equal(test, "7-runs.jsonl", STAMPED, |_| {
        answer(stamped(
            "dawn",
            text("2026-12-20T10:00:01.5Z"),
            number("1.25e+3"),
        ))
    });

    let unequal: [(Slot, &str); 3] = [
        (
            |_| answer(stamped("dawn", object(&[]), number("7"))),
            "/out/returned/at",
        ),
        (
            |_| {
                let at = text("2026-12-20T10:00:00+00:00");
                answer(stamped("dawn", at, text("never")))
            },
            "/out/returned/duration_ms",
        ),
        (
            |_| {
                let at = text("2026-12-20T10:00:00+00:00");
                answer(stamped("dusk", at, number("7")))
            },
            "/out/returned/label",
        ),
    ];
    for (slot, at) in unequal {
        let said = judged(test, "7-runs.jsonl", STAMPED, slot);
        assert_eq!(unequal_at(&said).as_deref(), Some(at), "{}", said.out);
    }
    let keyed: [Slot; 2] = [
        |_| answer(object(&[("2026-12-20T10:00:00+00:00", text("fired"))])),
        |_| answer(object(&[("2000-01-01T00:00:00+00:00", text("misfired"))])),
    ];
    for slot in keyed {
        let said = judged(test, "7-runs.jsonl", TIMED_KEY, slot);
        assert_eq!(
            unequal_at(&said).as_deref(),
            Some("/out/returned/2000-01-01T00:00:00+00:00"),
            "{}",
            said.out
        );
    }
}

/// An id that a run drew is numbered after the question's own, in the order met, whether it is written as a version-4 UUID or stands where the slot says its engine drew one.
///
/// Scenario: the case whose answer holds the question's id and a drawn one is answered with a fresh UUID, with a number at a place where the slot says it drew one, and with the question's id in the drawn one's place; the case of a set of members with drawn ids is answered in another order, with fresh UUIDs; the case keyed by a drawn id is answered keyed by a fresh one; the case of two drawn ids outside a set is answered with one fresh id twice.
///
/// Expected behavior:
/// - the fresh UUID, the number drawn, the set in another order and the fresh key make their cases equal;
/// - the question's id in the drawn one's place is unequal at `/out/returned/child`;
/// - the one id twice is unequal at `/out/returned/1`, where the second id was numbered apart.
#[test]
fn an_id_that_a_run_drew_is_numbered_in_the_order_met() {
    let test = "an_id_that_a_run_drew_is_numbered_in_the_order_met";
    assert_equal(test, "9-records.jsonl", DRAWN, |_| {
        answer(child(text("6f9619ff-8b86-4011-b42d-00cf4fc964ff")))
    });
    assert_equal(test, "9-records.jsonl", DRAWN, |_| {
        let drawn = vec!["/out/returned/child".to_owned()];
        Answer::Returned(Returned {
            drawn,
            ..returned(child(number("17")))
        })
    });
    assert_equal(test, "9-records.jsonl", DRAWN_IN_A_SET, |_| {
        let member = |id: &str, name: &str| object(&[("id", text(id)), ("name", text(name))]);
        let beta = member("0f0e0d0c-0b0a-4908-8706-050403020100", "beta");
        let alpha = member("a1b2c3d4-e5f6-4a7b-9c8d-0e1f2a3b4c5d", "alpha");
        typed(Json::Array(vec![beta, alpha]), "/out/returned", Type::Set)
    });
    assert_equal(test, "9-records.jsonl", KEYED, |_| {
        answer(object(&[(
            "5b0e2a9c-7f41-4c3d-9e8a-1d2c3b4a5f60",
            text("fired"),
        )]))
    });

    let said = judged(test, "9-records.jsonl", DRAWN, |_| {
        answer(child(text(FIXED)))
    });
    let twice = judged(test, "9-records.jsonl", TWINS, |_| {
        let id = text("5b0e2a9c-7f41-4c3d-9e8a-1d2c3b4a5f60");
        answer(Json::Array(vec![id.clone(), id]))
    });

    assert_eq!(unequal_at(&said).as_deref(), Some("/out/returned/child"));
    assert_eq!(unequal_at(&twice).as_deref(), Some("/out/returned/1"));
}

/// The ids that the question holds are compared as they are written, and rank the members of a set: only an id that the run drew is numbered, or taken out of a member's line.
///
/// Scenario: the case that picks the left of the question's two ids is answered with the left one, then with the right one; the case of a set of the question's two ids is answered with them in the other order.
///
/// Expected behavior:
/// - the left one, and the set in the other order, make their cases equal;
/// - the right one is unequal at `/out/returned`.
#[test]
fn the_question_s_own_ids_are_compared_as_written() {
    let test = "the_question_s_own_ids_are_compared_as_written";
    assert_equal(test, "9-records.jsonl", PICKED, |_| answer(text(FIXED)));
    assert_equal(test, "9-records.jsonl", BOTH, |_| {
        let both = vec![text(FIXED), text("00000000-0000-4000-8000-000000000002")];
        typed(Json::Array(both), "/out/returned", Type::Set)
    });

    let said = judged(test, "9-records.jsonl", PICKED, |_| {
        answer(text("00000000-0000-4000-8000-000000000002"))
    });

    assert_eq!(unequal_at(&said).as_deref(), Some("/out/returned"));
}
