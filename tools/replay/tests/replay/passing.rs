// SPDX-License-Identifier: Apache-2.0
//! `passed.txt`: the id of each case that this engine answers as recorded, in order, once each; it only grows, and an id leaves it only with its case.

use replay::{Answer, Json, Slot, Slots};

use crate::cases::{ADDS, LEFT, REFUSES};
use crate::folder::{Folder, run_with};
use crate::stand_in::{answer, number, text};

/// The id of the case that adds 1 and 2.5.
const ADDS_ID: &str = "3/add/1519e2f276";

/// The id of the case that refused to add a text to a number.
const REFUSES_ID: &str = "3/add/0d6f0be849";

/// The id of the case that left an argument changed.
const LEFT_ID: &str = "5/fire/a4a193f851";

/// The findings of the rule `passed` that a run is expected to print: each by its file of the folder and its line, and words of its message.
type Expected<'a> = &'a [(&'a str, usize, &'a str)];

/// Answers the case that adds 1 and 2.5 as recorded, and the one that refused with another error.
fn adds_one(arguments: &Json) -> Answer {
    match adds(arguments) {
        Answer::Refused(_) => Answer::Refused("NoNumber".to_owned()),
        returned @ Answer::Returned(_) => returned,
    }
}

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
/// Scenario: with a slot that answers both cases of `add` as recorded, `passed.txt` holds an id of no case, then holds the two ids out of order, then holds one id twice, then is empty; then no slot is filled; then the slot answers one case otherwise.
///
/// Expected behavior:
/// - each is a finding of the rule `passed` at the line that breaks it, and one of the rule `unequal` where a case is answered otherwise;
/// - the messages say: names no case, out of order, out of order or twice, `passed.txt` lacks each case at its line of the vector file, not filled now, and now answered otherwise.
#[test]
fn each_line_of_passed_names_a_case_that_passes() {
    let test = "each_line_of_passed_names_a_case_that_passes";
    let filled = |_: usize, _: &str| Some(adds as Slot);
    let wrong = |_: usize, _: &str| Some((|_: &Json| answer(number("3.50"))) as Slot);
    let both = format!("{REFUSES_ID}\n{ADDS_ID}\n");
    let (list, vectors) = ("passed.txt", "vectors/3-expressions.jsonl");
    let planted: [(String, Slots<'_>, Expected<'_>); 6] = [
        (
            format!("{both}3/add/ffffffffff\n"),
            &filled,
            &[(list, 3, "names no case")],
        ),
        (
            format!("{ADDS_ID}\n{REFUSES_ID}\n"),
            &filled,
            &[(list, 2, "out of order")],
        ),
        (
            format!("{REFUSES_ID}\n{REFUSES_ID}\n{ADDS_ID}\n"),
            &filled,
            &[(list, 2, "out of order, or twice")],
        ),
        (
            String::new(),
            &filled,
            &[
                (vectors, 1, "`passed.txt` lacks it"),
                (vectors, 2, "`passed.txt` lacks it"),
            ],
        ),
        (
            both.clone(),
            &|_, _| None,
            &[(list, 1, "not filled now"), (list, 2, "not filled now")],
        ),
        (
            both,
            &wrong,
            &[
                (list, 1, "now at `/out/refused`"),
                (list, 2, "now at `/out/returned`"),
            ],
        ),
    ];
    for (passed, slots, expected) in planted {
        let folder = folder(test, &passed);

        let said = folder.judge("check", slots);

        let found: Vec<(String, String)> = said
            .findings()
            .into_iter()
            .filter(|(rule, _, _)| rule == "passed")
            .map(|(_, place, message)| (place, message))
            .collect();
        assert_eq!(found.len(), expected.len(), "{passed}: {found:?}");
        for ((place, message), (file, line, says)) in found.iter().zip(expected) {
            assert_eq!(*place, format!("{}:{line}", folder.path(file)));
            assert!(message.contains(says), "{message}");
        }
        assert_eq!(said.exit, Some(1));
    }
}

/// `passed.txt` only grows: an id that it held at the merge-base with `origin/main` may leave it only with its case, and one that `origin/main` gained since is not owed.
///
/// Scenario: at the base, both cases of `add` stand in `vectors/` and in `passed.txt`; on a branch, one id is taken out of `passed.txt` while its case stays, and committed, and the program checks the folder also with `GIT_DIR` naming another repository's, as a hook of git's own would; then the id and its case are taken out together. In a second folder, after the branch was cut, `origin/main` gains a commit whose `passed.txt` lists the case that left an argument changed, which the branch holds open.
///
/// Expected behavior:
/// - the first is a finding of the rule `passed` at line 1 of `passed.txt`, which names the id and `origin/main`'s commit, the merge-base, and so is the program's with another repository's `GIT_DIR`: it reads the repository that holds the folder;
/// - the second is no finding: the run exits 0 and says on standard error that the id left with its case;
/// - the branch that lacks the id `origin/main` gained is no finding: the run exits 0.
#[test]
fn passed_only_grows() {
    let test = "passed_only_grows";
    let folder = folder(test, &format!("{REFUSES_ID}\n{ADDS_ID}\n"));
    folder.based();
    let base = folder.git(&["rev-parse", "origin/main"]);
    folder.git(&["checkout", "--quiet", "-b", "change"]);
    folder.write("passed.txt", format!("{REFUSES_ID}\n"));
    folder.commit("shrink");
    let ahead = Folder::new("passed_only_grows_behind_main");
    ahead.vectors("3-expressions.jsonl", &[ADDS, REFUSES]);
    ahead.vectors("5-decisions.jsonl", &[LEFT]);
    ahead.write("passed.txt", format!("{REFUSES_ID}\n{ADDS_ID}\n"));
    ahead.based();
    ahead.git(&["checkout", "--quiet", "-b", "change"]);
    ahead.git(&["checkout", "--quiet", "--detach", "origin/main"]);
    ahead.write(
        "passed.txt",
        format!("{REFUSES_ID}\n{ADDS_ID}\n{LEFT_ID}\n"),
    );
    ahead.commit("main lists a case");
    ahead.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    ahead.git(&["checkout", "--quiet", "change"]);

    let shrunk = folder.judge("check", &|_, _| Some(adds as Slot));
    let elsewhere = run_with(
        &["check", &folder.root()],
        &[("GIT_DIR", &ahead.path(".git"))],
    );
    folder.vectors("3-expressions.jsonl", &[REFUSES]);
    let left = folder.judge("check", &|_, _| Some(adds as Slot));
    let behind = ahead.judge("check", &|set, _| (set == 3).then_some(adds as Slot));

    let found = shrunk
        .findings()
        .into_iter()
        .find(|(_, _, message)| message.contains("merge-base"));
    let (rule, place, message) = found.unwrap();
    assert_eq!(
        (rule.as_str(), place),
        ("passed", format!("{}:1", folder.path("passed.txt")))
    );
    assert!(message.contains(ADDS_ID), "{message}");
    assert!(message.contains(base.trim()), "{message}");
    let found = elsewhere
        .findings()
        .into_iter()
        .find(|(_, _, message)| message.contains("merge-base"));
    assert!(
        found.is_some_and(|(_, _, message)| message.contains(base.trim())),
        "{}{}",
        elsewhere.out,
        elsewhere.err
    );
    assert_eq!((behind.exit, behind.out.as_str()), (Some(0), ""));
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
/// Scenario: `passed.txt` holds the id of a case that is no longer in the folder and the id of the case that refused; a slot answers the case that adds 1 and 2.5 as recorded, and the one that refused with another error.
///
/// Expected behavior:
/// - `passed.txt` holds the two ids of `add`, in order, and nothing else: the id of the case answered otherwise stays;
/// - the run exits 0 and says that the list holds 2 ids, 1 of them new, and nothing of tables, since no list stands.
#[test]
fn write_adds_each_case_that_passes() {
    let folder = folder(
        "write_adds_each_case_that_passes",
        &format!("3/add/0000000000\n{REFUSES_ID}\n"),
    );

    let said = folder.judge("write", &|_, _| Some(adds_one as Slot));

    assert_eq!(
        folder.read("passed.txt"),
        format!("{REFUSES_ID}\n{ADDS_ID}\n")
    );
    assert_eq!(said.exit, Some(0));
    assert_eq!(
        said.err,
        "replay: `passed.txt` holds 2 ids, 1 of them new\n"
    );
}

/// A `passed.txt` that cannot be put in its place is left as it was: the list is written beside it and renamed.
///
/// Scenario: `passed.txt` holds the id of the case that refused; a folder stands where the list would be written beside it; a slot answers the case that adds 1 and 2.5 as recorded, and `write` runs.
///
/// Expected behavior:
/// - the run exits 2;
/// - `passed.txt` holds the id of the case that refused alone, as it did.
#[test]
fn a_list_that_cannot_be_written_is_left_as_it_was() {
    let folder = folder(
        "a_list_that_cannot_be_written_is_left_as_it_was",
        &format!("{REFUSES_ID}\n"),
    );
    folder.write("passed.txt.new/inside", "");

    let said = folder.judge("write", &|_, _| Some(adds_one as Slot));

    assert_eq!(said.exit, Some(2), "{}", said.err);
    assert_eq!(folder.read("passed.txt"), format!("{REFUSES_ID}\n"));
}
