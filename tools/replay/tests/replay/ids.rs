// SPDX-License-Identifier: Apache-2.0
//! The id that a question gives: the referee gives each question the id that the code which writes the recorded cases gave it, and refuses a line whose question was changed after.

use crate::cases::{
    ADDS, BIG, BOTH, DRAWN, DRAWN_IN_A_SET, ESCAPES, KEYED, LEFT, NESTED, NO_ARGUMENTS, NUMBERS,
    PAIRED, PAIRS, PICKED, REFUSES, SET, STAMPED, TIMED_BESIDE, TIMED_KEY, TIMED_SET, TWINS, TYPED,
};
use crate::folder::Folder;

/// Each case that the recorded form's code wrote is read, its id the one that the referee gives its question.
///
/// Scenario: a vector file of nine of the sets holds the invented cases: texts that a line escapes, numbers as Python writes them, types of arguments, no argument, and answers of each form.
///
/// Expected behavior:
/// - the program exits 0 and prints no finding;
/// - it says that it read all 22 cases, each open.
#[test]
fn the_id_is_the_one_that_the_question_gives() {
    let folder = Folder::new("the_id_is_the_one_that_the_question_gives");
    folder.vectors("1-documents.jsonl", &[ESCAPES]);
    folder.vectors("2-normalised.jsonl", &[NUMBERS]);
    folder.vectors("3-expressions.jsonl", &[ADDS, REFUSES, SET, PAIRS, NESTED]);
    folder.vectors("4-bindings.jsonl", &[TYPED]);
    folder.vectors("5-decisions.jsonl", &[LEFT, PAIRED]);
    folder.vectors("6-simulations.jsonl", &[BIG]);
    folder.vectors(
        "7-runs.jsonl",
        &[STAMPED, TIMED_SET, TIMED_KEY, TIMED_BESIDE],
    );
    folder.vectors(
        "9-records.jsonl",
        &[DRAWN, DRAWN_IN_A_SET, PICKED, TWINS, KEYED, BOTH],
    );
    folder.vectors("10-answers.jsonl", &[NO_ARGUMENTS]);

    let said = folder.check();

    assert_eq!(said.exit, Some(0), "{}", said.out);
    assert_eq!(said.out, "");
    assert!(
        said.err
            .ends_with("replay: 22 cases: 0 equal, 0 unequal, 22 open\n"),
        "{}",
        said.err
    );
}

/// A case whose question was changed after it was recorded is refused by its id; one whose answer or test was changed is not, since the id covers the question alone.
///
/// Scenario: in turn, a letter, a number's text, the order of two keys and an argument's type are changed in a question; then an answer, a moving place and a test's name are changed.
///
/// Expected behavior:
/// - each changed question is refused by one finding of the rule `case`, at its line, that says its id is not the one its question gives;
/// - each other change is read without a finding.
#[test]
fn a_question_changed_by_hand_is_refused_by_its_id() {
    let name = "a_question_changed_by_hand_is_refused_by_its_id";
    let changed = [
        (
            "1-documents.jsonl",
            ESCAPES.replacen("caf\\u00e9", "caf\\u00e8", 1),
        ),
        ("2-normalised.jsonl", NUMBERS.replacen("2.0", "2", 1)),
        ("2-normalised.jsonl", NUMBERS.replacen("1e+16", "1e16", 1)),
        (
            "4-bindings.jsonl",
            TYPED.replacen(
                "\"z\":1,\"a\":{\"y\":null,\"b\":false}",
                "\"a\":{\"y\":null,\"b\":false},\"z\":1",
                1,
            ),
        ),
        (
            "4-bindings.jsonl",
            TYPED.replacen("\"/in/tags\":\"set\"", "\"/in/tags\":\"pairs\"", 1),
        ),
    ];
    for (file, line) in changed {
        let folder = Folder::new(name);
        folder.vectors(file, &[&line]);

        let said = folder.check();

        let findings = said.findings();
        let [(rule, place, message)] = findings.as_slice() else {
            panic!("{line}: {findings:?}");
        };
        let at = format!("{}:1", folder.path(&format!("vectors/{file}")));
        assert_eq!((rule.as_str(), place.clone()), ("case", at));
        assert!(
            message.contains("is not the one that its question gives"),
            "{message}"
        );
    }
    let kept = [
        (
            "3-expressions.jsonl",
            ADDS.replacen("\"returned\":3.5", "\"returned\":4", 1),
        ),
        (
            "7-runs.jsonl",
            STAMPED.replacen(",\"/out/returned/duration_ms\":\"duration\"", "", 1),
        ),
        (
            "3-expressions.jsonl",
            ADDS.replacen("test_adds_two_numbers", "test_adds_three", 1),
        ),
    ];
    for (file, line) in kept {
        let folder = Folder::new(name);
        folder.vectors(file, &[&line]);

        let said = folder.check();

        assert_eq!((said.exit, said.out.as_str()), (Some(0), ""), "{line}");
    }
}
