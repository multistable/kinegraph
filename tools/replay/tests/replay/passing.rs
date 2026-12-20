// SPDX-License-Identifier: Apache-2.0
//! `passed.txt`: the id of each case that this engine answers as recorded, in order, once each; it only grows, and an id leaves it only with its case.

use replay::{Answer, Json, Slot, Slots};

use crate::cases::{ADDS, REFUSES};
use crate::folder::Folder;
use crate::stand_in::{answer, number, text};

/// The id of the case that adds 1 and 2.5.
const ADDS_ID: &str = "3/add/1519e2f276";

/// The id of the case that refused to add a text to a number.
const REFUSES_ID: &str = "3/add/0d6f0be849";

/// The findings of the rule `passed` that a run is expected to print: each by its line of `passed.txt`, and words of its message.
type Expected<'a> = &'a [(usize, &'a str)];

/// Answers both cases of `add` as recorded.
fn adds(arguments: &Json) -> Answer {
    let right = match arguments {
        Json::Object(members) => members
            .iter()
            .find(|(name, _)| name == "right")
            .map(|(_, value)| value),
        Json::Null | Json::Bool(_) | Json::Number(_) | Json::Text(_) | Json::Array(_) => None,
    };
    if right == Some(&text("two")) {
        Answer::Refused("NoSum".to_owned())
    } else {
        answer(number("3.5"))
    }
}

/// Returns a folder of the test `test` whose vectors hold the two cases of `add`, and whose `passed.txt` holds `passed`.
fn folder(test: &str, passed: &str) -> Folder {
    let folder = Folder::new(test);
    folder.vectors("3-expressions.jsonl", &[ADDS, REFUSES]);
    folder.write("passed.txt", passed);
    folder
}

/// Each line of `passed.txt` is the id of a case that passes, in order, once.
///
/// Scenario: with a slot that answers both cases of `add` as recorded, `passed.txt` holds an id of no case, then holds the two ids out of order; then no slot is filled; then the slot answers one case otherwise.
///
/// Expected behavior:
/// - each is one finding of the rule `passed` at the line that breaks it, and one of the rule `unequal` where a case is answered otherwise;
/// - the messages say: names no case, out of order, not filled now, and now answered otherwise.
#[test]
fn each_line_of_passed_names_a_case_that_passes() {
    let test = "each_line_of_passed_names_a_case_that_passes";
    let filled = |_: usize, _: &str| Some(adds as Slot);
    let wrong = |_: usize, _: &str| Some((|_: &Json| answer(number("3.50"))) as Slot);
    let both = format!("{REFUSES_ID}\n{ADDS_ID}\n");
    let planted: [(String, Slots<'_>, Expected<'_>); 4] = [
        (
            format!("{both}3/add/ffffffffff\n"),
            &filled,
            &[(3, "names no case")],
        ),
        (
            format!("{ADDS_ID}\n{REFUSES_ID}\n"),
            &filled,
            &[(2, "out of order")],
        ),
        (
            both.clone(),
            &|_, _| None,
            &[(1, "not filled now"), (2, "not filled now")],
        ),
        (
            both,
            &wrong,
            &[(1, "now at `/out/refused`"), (2, "now at `/out/returned`")],
        ),
    ];
    for (passed, slots, expected) in planted {
        let folder = folder(test, &passed);

        let said = folder.judge("check", slots);

        let list = folder.path("passed.txt");
        let found: Vec<(String, String)> = said
            .findings()
            .into_iter()
            .filter(|(rule, _, _)| rule == "passed")
            .map(|(_, place, message)| (place, message))
            .collect();
        assert_eq!(found.len(), expected.len(), "{passed}: {found:?}");
        for ((place, message), (line, says)) in found.iter().zip(expected) {
            assert_eq!(*place, format!("{list}:{line}"));
            assert!(message.contains(says), "{message}");
        }
        assert_eq!(said.exit, Some(1));
    }
}

/// `passed.txt` only grows: an id that it held at the base may leave it only with its case.
///
/// Scenario: at the base, both cases of `add` stand in `vectors/` and in `passed.txt`; one id is then taken out of `passed.txt` while its case stays; then the id and its case are taken out together.
///
/// Expected behavior:
/// - the first is a finding of the rule `passed` at line 1 of `passed.txt`, which names the id and the base;
/// - the second is no finding: the run exits 0 and says on standard error that the id left with its case.
#[test]
fn passed_only_grows() {
    let test = "passed_only_grows";
    let folder = folder(test, &format!("{REFUSES_ID}\n{ADDS_ID}\n"));
    folder.based();
    folder.write("passed.txt", format!("{REFUSES_ID}\n"));

    let shrunk = folder.judge("check", &|_, _| Some(adds as Slot));
    folder.vectors("3-expressions.jsonl", &[REFUSES]);
    let left = folder.judge("check", &|_, _| Some(adds as Slot));

    let base = shrunk
        .findings()
        .into_iter()
        .find(|(_, _, message)| message.contains("merge-base"));
    let (rule, place, message) = base.unwrap();
    assert_eq!(
        (rule.as_str(), place),
        ("passed", format!("{}:1", folder.path("passed.txt")))
    );
    assert!(message.contains(ADDS_ID), "{message}");
    assert_eq!((left.exit, left.out.as_str()), (Some(0), ""));
    assert!(
        left.err
            .contains(&format!("`{ADDS_ID}` left `passed.txt` with its case")),
        "{}",
        left.err
    );
}

/// `write` adds each case that is answered as recorded, keeps each id of a case in the folder, and drops each id of none, in order.
///
/// Scenario: `passed.txt` holds the id of a case that is no longer in the folder and the id of the case that refused; a slot answers both cases of `add` as recorded.
///
/// Expected behavior:
/// - `passed.txt` holds the two ids of `add`, in order, and nothing else;
/// - the run exits 0 and says that the list holds 2 ids, 1 of them new.
#[test]
fn write_adds_each_case_that_passes() {
    let folder = folder(
        "write_adds_each_case_that_passes",
        &format!("3/add/0000000000\n{REFUSES_ID}\n"),
    );

    let said = folder.judge("write", &|_, _| Some(adds as Slot));

    assert_eq!(
        folder.read("passed.txt"),
        format!("{REFUSES_ID}\n{ADDS_ID}\n")
    );
    assert_eq!(said.exit, Some(0));
    assert_eq!(
        said.err,
        "replay: `passed.txt` holds 2 ids, 1 of them new; the tables are written\n"
    );
}
