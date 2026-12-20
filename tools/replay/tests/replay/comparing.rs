// SPDX-License-Identifier: Apache-2.0
//! How a case is judged once its slot is filled: what a slot answers is compared with what was recorded, as the line writes it, apart from what a run makes.

use replay::{Answer, Json, Kind, Returned, Slot};

use crate::cases::{ADDS, DRAWN, DRAWN_IN_A_SET, PICKED, REFUSES, STAMPED};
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

/// Returns the answer of the case that stamps `dawn`, with `label` and the instant `at`.
fn stamped(label: &str, at: Json) -> Json {
    object(&[
        ("label", text(label)),
        ("at", at),
        ("duration_ms", number("7")),
    ])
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
/// Scenario: a stand-in slot answers the case that adds 1 and 2.5 with 3.50, with the text `3.5`, with a refusal, and with 3.5 and an argument it changed.
///
/// Expected behavior:
/// - each answer is a finding of the rule `unequal`, and the run exits 1;
/// - the finding names where the answer first differs: `/out/returned` for the number, the text and the refusal, which holds nothing there, and `/out/left` for what was left.
#[test]
fn a_slot_that_answers_otherwise_makes_its_case_unequal() {
    let planted: [(Slot, &str); 4] = [
        (|_| answer(number("3.50")), "/out/returned"),
        (|_| answer(text("3.5")), "/out/returned"),
        (|_| Answer::Refused("NoSum".to_owned()), "/out/returned"),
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

/// What a run clocked is compared nowhere: neither the places that the case marks as a time or a duration, nor those that the slot says its engine clocked, whatever they hold.
///
/// Scenario: the case that stamps `dawn` with an instant and a span of its run is answered with another instant and span; then with `null` for the instant and an instant for the label, which the slot says it clocked; then with another label.
///
/// Expected behavior:
/// - the first two answers make the case equal;
/// - the third is unequal at `/out/returned/label`.
#[test]
fn what_a_run_clocked_is_compared_nowhere() {
    let test = "what_a_run_clocked_is_compared_nowhere";
    assert_equal(test, "7-runs.jsonl", STAMPED, |_| {
        answer(stamped("dawn", text("2026-12-20T10:00:00+00:00")))
    });
    assert_equal(test, "7-runs.jsonl", STAMPED, |_| {
        let clocked = vec!["/out/returned/label".to_owned()];
        let value = stamped("2026-12-20T10:00:01Z", Json::Null);
        Answer::Returned(Returned {
            clocked,
            ..returned(value)
        })
    });

    let said = judged(test, "7-runs.jsonl", STAMPED, |_| {
        answer(stamped("dusk", text("2026-12-20T10:00:00+00:00")))
    });

    assert_eq!(unequal_at(&said).as_deref(), Some("/out/returned/label"));
}

/// An id that a run drew is numbered after the question's own, in the order met, whether it is written as a version-4 UUID or stands where the slot says its engine drew one.
///
/// Scenario: the case whose answer holds the question's id and a drawn one is answered with a fresh UUID, with a number at a place where the slot says it drew one, and with the question's id in the drawn one's place; the case of a set of members with drawn ids is answered in another order, with fresh UUIDs.
///
/// Expected behavior:
/// - the fresh UUID, the number drawn and the set in another order make their cases equal;
/// - the question's id in the drawn one's place is unequal at `/out/returned/child`.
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
        typed(Json::Array(vec![beta, alpha]), "/out/returned", Kind::Set)
    });

    let said = judged(test, "9-records.jsonl", DRAWN, |_| {
        answer(child(text(FIXED)))
    });

    assert_eq!(unequal_at(&said).as_deref(), Some("/out/returned/child"));
}

/// The ids that the question holds are compared as they are written: only an id that the run drew is numbered.
///
/// Scenario: the case that picks the left of the question's two ids is answered with the left one, then with the right one.
///
/// Expected behavior:
/// - the left one makes the case equal;
/// - the right one is unequal at `/out/returned`.
#[test]
fn the_question_s_own_ids_are_compared_as_written() {
    let test = "the_question_s_own_ids_are_compared_as_written";
    assert_equal(test, "9-records.jsonl", PICKED, |_| answer(text(FIXED)));

    let said = judged(test, "9-records.jsonl", PICKED, |_| {
        answer(text("00000000-0000-4000-8000-000000000002"))
    });

    assert_eq!(unequal_at(&said).as_deref(), Some("/out/returned"));
}
