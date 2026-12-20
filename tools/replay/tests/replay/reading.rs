// SPDX-License-Identifier: Apache-2.0
//! How the folder is read: every line of a vector file is a case, or a finding at its line, and the folder holds its three lists.

use crate::cases::{ADDS, REFUSES};
use crate::folder::{Folder, run};

/// Cases in the recorded form are read, and each is open while no slot is filled.
///
/// Scenario: a vector file of set 3 holds a case that returned and one that refused, beside the three empty lists.
///
/// Expected behavior:
/// - the program exits 0 and prints no finding;
/// - it says that it read two cases, both open.
#[test]
fn cases_of_the_recorded_form_are_read_and_open() {
    let folder = Folder::new("cases_of_the_recorded_form_are_read_and_open");
    folder.write(
        "vectors/3-expressions.jsonl",
        &format!("{ADDS}\n{REFUSES}\n"),
    );

    let said = folder.check();

    assert_eq!(said.exit, Some(0), "{}", said.out);
    assert_eq!(said.out, "");
    assert_eq!(said.err, "replay: 2 cases: 0 equal, 0 unequal, 2 open\n");
}

/// A line that is not strict JSON in printable ASCII is refused at its line, by the rule `case`, saying what is wrong.
///
/// Scenario: each planted line stands as the second line of a vector file whose first is a sound case: a cut line, a comment, a trailing comma, a key twice, a plus sign, a character outside printable ASCII, a carriage return, and nothing.
///
/// Expected behavior:
/// - the program exits 1;
/// - it prints one finding of the rule `case`, at line 2 of the file;
/// - the finding says what the line breaks.
#[test]
fn a_line_that_is_no_json_is_refused_at_its_line() {
    let planted = [
        ("{\"id\":".to_owned(), "it is not JSON"),
        (
            ADDS.replacen("\"call\"", "/* a comment */\"call\"", 1),
            "it is not JSON",
        ),
        (ADDS.replacen('}', ",}", 1), "it is not JSON"),
        (
            ADDS.replacen("2.5", "2.5,\"left\":2", 1),
            "holds the key `left` twice",
        ),
        (ADDS.replacen("2.5", "+2.5", 1), "it is not JSON"),
        (
            ADDS.replacen("Two numbers", "Two numb\u{e9}rs", 1),
            "column 170 holds a character outside printable ASCII",
        ),
        (
            ADDS.replacen("Two numbers", "Two\tnumbers", 1),
            "outside printable ASCII",
        ),
        (format!("{ADDS}\r"), "outside printable ASCII"),
        (String::new(), "it holds no JSON value"),
    ];
    refused_on_line_two("a_line_that_is_no_json_is_refused_at_its_line", &planted);
}

/// JSON that is not a case of the recorded form is refused at its line, by the rule `case`, saying what is wrong.
///
/// Scenario: each planted line stands as the second line of a vector file whose first is a sound case, and breaks one part of the form.
///
/// Expected behavior:
/// - the program exits 1;
/// - it prints one finding of the rule `case`, at line 2 of the file;
/// - the finding says what the line breaks.
#[test]
fn json_that_is_no_case_is_refused_at_its_line() {
    let id = "is not `<set>/add/<digest>`";
    let planted = [
        (
            ADDS.replacen("\"add\",", "\"add\",\"extra\":1,", 1),
            "the member `extra`, which a case has not",
        ),
        (
            ADDS.replacen(",\"moves\":{}", "", 1),
            "lacks the member `moves`",
        ),
        (ADDS.replacen("1519e2f276", "1519E2F276", 1), id),
        (ADDS.replacen("3/add", "3/sum", 1), id),
        (ADDS.replacen("3/add", "03/add", 1), id),
        (ADDS.replacen("3/add", "11/add", 1), id),
        (
            ADDS.replacen("3.5}", "3.5,\"refused\":{\"error\":\"NoSum\"}}", 1),
            "its `out` is neither",
        ),
        (
            REFUSES.replacen("\"note\"", "\"left\"", 1),
            "its `out` is neither",
        ),
        (
            ADDS.replacen("\"types\":{}", "\"types\":{\"/in/left\":\"whole\"}", 1),
            "a value that is none of",
        ),
        (
            ADDS.replacen("\"moves\":{}", "\"moves\":{\"/test/name\":\"id\"}", 1),
            "which is no place in `in` or in `out`",
        ),
        (
            ADDS.replacen("\"expected\"", "\"expects\"", 1),
            "its `test` is not an object of the four texts",
        ),
        (
            ADDS.replacen("\"moves\":{}", "\"moves\":{},\"company\":false", 1),
            "its `company` is not `true`",
        ),
        ("[]".to_owned(), "it is not an object"),
    ];
    refused_on_line_two("json_that_is_no_case_is_refused_at_its_line", &planted);
}

/// Asserts that each planted line, put after a sound case in the folder of the test `test`, is refused at line 2 by the rule `case`, with a message that holds its words.
fn refused_on_line_two(test: &str, planted: &[(String, &str)]) {
    for (line, says) in planted {
        let folder = Folder::new(test);
        folder.write("vectors/3-expressions.jsonl", &format!("{ADDS}\n{line}\n"));

        let said = folder.check();

        assert_eq!(said.exit, Some(1), "{line}");
        let findings = said.findings();
        let [(rule, place, message)] = findings.as_slice() else {
            panic!("{line}: {findings:?}");
        };
        assert_eq!(rule, "case", "{line}");
        let file = folder.path("vectors/3-expressions.jsonl");
        assert_eq!(*place, format!("{file}:2"), "{line}");
        assert!(message.contains(says), "{line}: {message}");
    }
}

/// A case in another set's file, and a case that stands twice, are refused.
///
/// Scenario: a file of set 4 holds a case of set 3; a file of set 3 holds one case on two lines.
///
/// Expected behavior:
/// - each run exits 1 with one finding of the rule `case`, at the line that breaks it;
/// - the first says the two sets, the second the line on which the case first stands.
#[test]
fn a_case_out_of_its_set_or_twice_is_refused() {
    let folder = Folder::new("a_case_out_of_its_set_or_twice_is_refused");
    folder.write("vectors/4-bindings.jsonl", &format!("{ADDS}\n"));
    let said = folder.check();
    assert_eq!(said.exit, Some(1));
    let findings = said.findings();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(
        findings[0]
            .2
            .contains("is of set 3, and the file holds set 4"),
        "{findings:?}"
    );

    folder.remove("vectors/4-bindings.jsonl");
    folder.write(
        "vectors/3-expressions.jsonl",
        &format!("{ADDS}\n{REFUSES}\n{ADDS}\n"),
    );
    let said = folder.check();
    assert_eq!(said.exit, Some(1));
    let findings = said.findings();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(
        findings[0].1,
        format!("{}:3", folder.path("vectors/3-expressions.jsonl"))
    );
    assert!(
        findings[0].2.contains("stands on line 1 too"),
        "{findings:?}"
    );
}

/// A file of `vectors/` that is no set's file is refused, since none of its cases would be read; so is a last line with no end.
///
/// Scenario: beside a sound file of set 3, `vectors/` holds a file misnamed in four ways and a folder; then the sound file loses its last line's end.
///
/// Expected behavior:
/// - the first run exits 1 with a finding of the rule `vectors` for each of the five;
/// - the second exits 1 with one finding of the rule `case`, at the last line.
#[test]
fn what_no_case_could_be_read_from_is_refused() {
    let folder = Folder::new("what_no_case_could_be_read_from_is_refused");
    folder.write("vectors/3-expressions.jsonl", &format!("{ADDS}\n"));
    let misnamed = [
        "3-expression.jsonl",
        "03-expressions.jsonl",
        "11-answers.jsonl",
        "notes.txt",
        "kept/1-documents.jsonl",
    ];
    for name in misnamed {
        folder.write(&format!("vectors/{name}"), &format!("{ADDS}\n"));
    }

    let said = folder.check();

    assert_eq!(said.exit, Some(1));
    let mut refused: Vec<_> = said
        .findings()
        .into_iter()
        .map(|(rule, place, _)| (rule, place))
        .collect();
    refused.sort();
    let mut expected: Vec<_> = [
        "3-expression.jsonl",
        "03-expressions.jsonl",
        "11-answers.jsonl",
        "notes.txt",
        "kept",
    ]
    .into_iter()
    .map(|name| {
        (
            "vectors".to_owned(),
            format!("{}:1", folder.path(&format!("vectors/{name}"))),
        )
    })
    .collect();
    expected.sort();
    assert_eq!(refused, expected);

    let folder = Folder::new("what_no_case_could_be_read_from_is_refused");
    folder.write("vectors/3-expressions.jsonl", &format!("{ADDS}\n{REFUSES}"));
    let said = folder.check();
    assert_eq!(said.exit, Some(1));
    let findings = said.findings();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(
        (findings[0].0.as_str(), findings[0].1.clone()),
        (
            "case",
            format!("{}:2", folder.path("vectors/3-expressions.jsonl"))
        )
    );
}

/// The folder holds its three lists, and one that is missing is refused.
///
/// Scenario: each list in turn is taken out of a folder that holds no vector file.
///
/// Expected behavior:
/// - each run exits 1 with one finding of the rule `lists`, which names the list.
#[test]
fn a_folder_that_lacks_a_list_is_refused() {
    for list in ["passed.txt", "differences.toml", "closed.toml"] {
        let folder = Folder::new("a_folder_that_lacks_a_list_is_refused");
        folder.remove(list);

        let said = folder.check();

        assert_eq!(said.exit, Some(1), "{list}");
        let findings = said.findings();
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert_eq!(
            (findings[0].0.as_str(), findings[0].1.clone()),
            ("lists", format!("{}:1", folder.path(list)))
        );
    }
}

/// Words that ask for nothing, and a folder that is not there, are not judged.
///
/// Scenario: the program runs with no word, with an unknown command, with a folder too many, and over a folder that is not there.
///
/// Expected behavior:
/// - each exits 2 and prints no finding;
/// - each says on standard error why it judged nothing.
#[test]
fn what_cannot_be_judged_is_not_judged() {
    let absent = format!("{}/nothing-here", env!("CARGO_TARGET_TMPDIR"));
    let asked: [&[&str]; 4] = [
        &[],
        &["judge", "conformance"],
        &["check", "conformance", "more"],
        &["check", &absent],
    ];
    for words in asked {
        let said = run(words);

        assert_eq!(said.exit, Some(2), "{words:?}");
        assert_eq!(said.out, "", "{words:?}");
        assert!(said.err.starts_with("replay: "), "{words:?}: {}", said.err);
    }
}
