// SPDX-License-Identifier: Apache-2.0
//! `differences.toml`: each case that this engine answers otherwise on purpose, with the reason. An entry explains a case that a filled slot answers otherwise, or it is refused.

use replay::{Answer, Json, Slot, Slots};

use crate::cases::ADDS;
use crate::folder::Folder;
use crate::stand_in::{answer, number};

/// The id of the case that adds 1 and 2.5.
const ADDS_ID: &str = "3/add/1519e2f276";

/// Answers the case that adds 1 and 2.5 otherwise than recorded.
fn otherwise(_: &Json) -> Answer {
    answer(number("3.50"))
}

/// A case answered otherwise is a finding until an entry names it with its reason, and then holds.
///
/// Scenario: a slot answers the case that adds 1 and 2.5 with 3.50 while `differences.toml` is empty; then `differences.toml` names the case, and says why.
///
/// Expected behavior:
/// - with the empty list, the run exits 1 with one finding of the rule `unequal`, at the case's line;
/// - with the entry, the run exits 0 and prints no finding, and says that the case is unequal.
#[test]
fn a_difference_with_its_reason_holds() {
    let folder = Folder::new("a_difference_with_its_reason_holds");
    folder.vectors("3-expressions.jsonl", &[ADDS]);

    let unexplained = folder.judge("check", &|_, _| Some(otherwise as Slot));
    folder.write("differences.toml", format!("[[difference]]\ncases = [\"{ADDS_ID}\"]\nwhy = \"This engine writes the digits it was given.\"\n"));
    let said = folder.judge("check", &|_, _| Some(otherwise as Slot));

    let line = format!("{}:1", folder.path("vectors/3-expressions.jsonl"));
    assert_eq!(unexplained.exit, Some(1));
    assert_eq!(unexplained.places(), [("unequal".to_owned(), line)]);
    assert_eq!((said.exit, said.out.as_str()), (Some(0), ""));
    assert!(
        said.err.ends_with("1 cases: 0 equal, 1 unequal, 0 open\n"),
        "{}",
        said.err
    );
}

/// An entry that explains no case answered otherwise is refused, and so is one that names no case, gives no reason, or is not of the list's form.
///
/// Scenario: in turn, an entry names the case while its slot is not filled; names an id of no case; names the case while a slot answers it as recorded; gives an empty reason; and holds a member the list does not know.
///
/// Expected behavior:
/// - each run exits 1 with findings of the rule `differences` in `differences.toml`;
/// - they say, in turn: it explains no case; it names no case; the case is answered as recorded; it gives no reason; it is not a list of differences.
#[test]
fn an_entry_that_explains_nothing_is_refused() {
    let named =
        |id: &str, why: &str| format!("[[difference]]\ncases = [\"{id}\"]\nwhy = \"{why}\"\n");
    let none = |_: usize, _: &str| None;
    let other = |_: usize, _: &str| Some(otherwise as Slot);
    let recorded = |_: usize, _: &str| Some((|_: &Json| answer(number("3.5"))) as Slot);
    let planted: [(String, Slots<'_>, &str); 5] = [
        (named(ADDS_ID, "a reason"), &none, "explains no case"),
        (
            named("3/add/0000000000", "a reason"),
            &other,
            "names no case",
        ),
        (
            named(ADDS_ID, "a reason"),
            &recorded,
            "is answered as recorded",
        ),
        (named(ADDS_ID, " "), &other, "gives no reason"),
        (
            format!("{}since = 2026\n", named(ADDS_ID, "a reason")),
            &other,
            "is not a list of differences",
        ),
    ];
    for (list, slots, says) in planted {
        let folder = Folder::new("an_entry_that_explains_nothing_is_refused");
        folder.vectors("3-expressions.jsonl", &[ADDS]);
        folder.write("differences.toml", &list);

        let said = folder.judge("check", slots);

        let file = folder.path("differences.toml");
        let found: Vec<(String, String, String)> = said
            .findings()
            .into_iter()
            .filter(|(rule, _, _)| rule == "differences")
            .collect();
        assert_eq!(said.exit, Some(1));
        assert!(
            found.iter().all(|(_, place, _)| place.starts_with(&file)),
            "{found:?}"
        );
        assert!(
            found.iter().any(|(_, _, message)| message.contains(says)),
            "{list}: {found:?}"
        );
    }
}
