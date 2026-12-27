// SPDX-License-Identifier: Apache-2.0
//! How the folder is read: every line of a vector file is a case, or a finding at its line, and the folder holds its three lists.

use crate::cases::{ADDS, LEFT, REFUSES};
use crate::folder::Folder;

/// Cases in the recorded form are read, and each is open while its slot is not filled.
///
/// Scenario: a vector file of set 3 holds a case that returned and one that refused, with its note; one of set 5 holds a case that returned and left an argument changed; the three lists stand beside them, empty.
///
/// Expected behavior:
/// - the program exits 0 and prints no finding;
/// - it says that it read three cases, all open.
#[test]
fn cases_of_the_recorded_form_are_read_and_open() {
    let folder = Folder::new("cases_of_the_recorded_form_are_read_and_open");
    folder.write(
        "vectors/3-expressions.jsonl",
        format!("{ADDS}\n{REFUSES}\n"),
    );
    folder.write("vectors/5-decisions.jsonl", format!("{LEFT}\n"));

    let said = folder.check();

    assert_eq!(said.exit, Some(0), "{}", said.out);
    assert_eq!(said.out, "");
    assert_eq!(said.err, "replay: 3 cases: 0 equal, 0 unequal, 3 open\n");
}

/// A line that is not strict JSON in printable ASCII is refused at its line, by the rule `case`, saying what is wrong.
///
/// Scenario: each planted line stands as the second line of a vector file whose first is a sound case. Each breaks JSON in one way, among them each that the reader could be set to allow: a cut line, a comment, a trailing comma, a missing comma, a key twice, a key with no quotes, a text in single quotes, a plus sign, a hexadecimal number, a number with no digit before its point, one with a zero before its digits, `NaN`, an escape that JSON has not, a character outside printable ASCII, a tab, a carriage return, and nothing.
///
/// Expected behavior:
/// - the program exits 1;
/// - it prints one finding of the rule `case`, at line 2 of the file;
/// - the finding says what the line breaks; where the reader refuses it, in the reader's words, with the column alone, since the finding's place is the line.
#[test]
fn a_line_that_is_no_json_is_refused_at_its_line() {
    let no_json = |line: String| (line, "it is not JSON");
    let planted = [
        (
            "{\"id\":".to_owned(),
            "it is not JSON: Expected value after colon in object property at column 7\nhelp:",
        ),
        no_json(ADDS.replacen("\"call\"", "/* a comment */\"call\"", 1)),
        no_json(ADDS.replacen('}', ",}", 1)),
        no_json(ADDS.replacen(",\"call\"", " \"call\"", 1)),
        (
            ADDS.replacen("2.5", "2.5,\"left\":2", 1),
            "holds the key `left` twice",
        ),
        (
            ADDS.replacen("\"call\"", "call", 1),
            "it is not JSON: Expected string for object property at column 26",
        ),
        no_json(ADDS.replacen("2.5", "'x'", 1)),
        no_json(ADDS.replacen("2.5", "+2.5", 1)),
        no_json(ADDS.replacen("2.5", "0x2", 1)),
        no_json(ADDS.replacen("2.5", ".5", 1)),
        no_json(ADDS.replacen("2.5", "02.5", 1)),
        no_json(ADDS.replacen("2.5", "NaN", 1)),
        no_json(ADDS.replacen("Two numbers", "Two\\x41numbers", 1)),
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
/// Scenario: each planted line stands as the second line of a vector file whose first is a sound case, and breaks one part of the form other than its id and its answer.
///
/// Expected behavior:
/// - the program exits 1;
/// - it prints one finding of the rule `case`, at line 2 of the file;
/// - the finding says what the line breaks.
#[test]
fn json_that_is_no_case_is_refused_at_its_line() {
    let test = "its `test` is not an object of the four texts";
    let planted = [
        ("[]".to_owned(), "it is not an object"),
        (
            ADDS.replacen("\"add\",", "\"add\",\"extra\":1,", 1),
            "the member `extra`, which a case has not",
        ),
        (
            ADDS.replacen(",\"moves\":{}", "", 1),
            "lacks the member `moves`",
        ),
        (
            ADDS.replacen("\"call\":\"add\"", "\"call\":\"\"", 1),
            "its `call` is no text, or an empty one",
        ),
        (
            ADDS.replacen("{\"left\":1,\"right\":2.5}", "[1,2.5]", 1),
            "its `in` is no object",
        ),
        (
            ADDS.replacen("\"types\":{}", "\"types\":[]", 1),
            "its `types` is no object",
        ),
        (
            ADDS.replacen("\"moves\":{}", "\"moves\":\"time\"", 1),
            "its `moves` is no object",
        ),
        (
            ADDS.replacen("\"types\":{}", "\"types\":{\"/in/left\":\"whole\"}", 1),
            "a value that is none of",
        ),
        (
            ADDS.replacen("\"moves\":{}", "\"moves\":{\"/test/name\":\"id\"}", 1),
            "which is no place in `in` or in `out`",
        ),
        (ADDS.replacen("\"expected\"", "\"expects\"", 1), test),
        (
            ADDS.replacen("\"expected\":", "\"more\":\"x\",\"expected\":", 1),
            test,
        ),
        (ADDS.replacen("\"Two numbers add up.\"", "2", 1), test),
        (
            ADDS.replacen("\"moves\":{}", "\"moves\":{},\"company\":false", 1),
            "its `company` is not `true`",
        ),
    ];
    refused_on_line_two("json_that_is_no_case_is_refused_at_its_line", &planted);
}

/// An id that is not of the form `<set>/<call>/<digest>` is refused at its line.
///
/// Scenario: each planted line is a sound case but for its id, which is no text, holds capital digits, names another call, writes its set with a zero before it, names a set past 10, or holds nine digits.
///
/// Expected behavior:
/// - the program exits 1 with one finding of the rule `case`, at line 2 of the file, which says what is wrong with the id.
#[test]
fn an_id_out_of_its_form_is_refused_at_its_line() {
    let id = "is not `<set>/add/<digest>`, the digest 10 lowercase hexadecimal digits";
    let planted = [
        (
            ADDS.replacen("\"3/add/1519e2f276\"", "31519", 1),
            "its `id` is no text",
        ),
        (ADDS.replacen("1519e2f276", "1519E2F276", 1), id),
        (ADDS.replacen("3/add", "3/sum", 1), id),
        (ADDS.replacen("3/add", "03/add", 1), id),
        (ADDS.replacen("3/add", "11/add", 1), id),
        (ADDS.replacen("1519e2f276", "1519e2f27", 1), id),
    ];
    refused_on_line_two("an_id_out_of_its_form_is_refused_at_its_line", &planted);
}

/// An answer that is neither of the two forms of `out`, in the order that the export writes, is refused at its line.
///
/// Scenario: each planted line is a sound case but for its `out`, which holds both forms, a `left` beside a refusal, a second member in `refused`, an `error` that is no text, a `left` that is no object, a `note` that is no text, `left` before `returned`, or `note` before `refused`.
///
/// Expected behavior:
/// - the program exits 1 with one finding of the rule `case`, at line 2 of the file, which says the two forms and their order.
#[test]
fn an_answer_out_of_its_form_is_refused_at_its_line() {
    let out = "its `out` is neither `{\"returned\": …}`, then an object `left` or none, nor `{\"refused\": {\"error\": <text>}}`, then a text `note` or none, in that order";
    let returned = "{\"returned\":3.5}";
    let refused = "{\"refused\":{\"error\":\"NoSum\"},\"note\":\"no sum of a number and a text\"}";
    let planted = [
        ADDS.replacen("3.5}", "3.5,\"refused\":{\"error\":\"NoSum\"}}", 1),
        REFUSES.replacen("\"note\"", "\"left\"", 1),
        REFUSES.replacen("\"NoSum\"", "\"NoSum\",\"code\":1", 1),
        REFUSES.replacen("\"NoSum\"", "1", 1),
        ADDS.replacen(returned, "{\"returned\":3.5,\"left\":[]}", 1),
        REFUSES.replacen("\"no sum of a number and a text\"", "1", 1),
        ADDS.replacen(returned, "{\"left\":{\"left\":2},\"returned\":3.5}", 1),
        REFUSES.replacen(
            refused,
            "{\"note\":\"no sum of a number and a text\",\"refused\":{\"error\":\"NoSum\"}}",
            1,
        ),
    ]
    .map(|line| (line, out));
    refused_on_line_two("an_answer_out_of_its_form_is_refused_at_its_line", &planted);
}

/// A case that may never leave the repository it was recorded in is refused in this one, at its line.
///
/// Scenario: the second line of a vector file is a sound case that says `"company":true`.
///
/// Expected behavior:
/// - the program exits 1 with one finding of the rule `case`, at line 2 of the file;
/// - it says that such a case stands here, and that the line is taken out.
#[test]
fn a_case_that_may_not_leave_its_repository_is_refused() {
    let planted = [(
        ADDS.replacen("\"moves\":{}", "\"moves\":{},\"company\":true", 1),
        "a case that may never leave the repository it was recorded in stands in this one\nhelp: Take the line out; it is replayed where it was recorded.",
    )];
    refused_on_line_two(
        "a_case_that_may_not_leave_its_repository_is_refused",
        &planted,
    );
}

/// Asserts that each planted line, put after a sound case in the folder of the test `test`, is refused at line 2 by the rule `case`, with a message that holds its words.
fn refused_on_line_two(test: &str, planted: &[(String, &str)]) {
    for (line, says) in planted {
        let folder = Folder::new(test);
        folder.write("vectors/3-expressions.jsonl", format!("{ADDS}\n{line}\n"));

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
    folder.write("vectors/4-bindings.jsonl", format!("{ADDS}\n"));
    let said = folder.check();
    assert_eq!(said.exit, Some(1));
    let findings = said.findings();
    let [(rule, place, message)] = findings.as_slice() else {
        panic!("{findings:?}");
    };
    assert_eq!(
        (rule.as_str(), place.clone()),
        (
            "case",
            format!("{}:1", folder.path("vectors/4-bindings.jsonl"))
        )
    );
    assert!(
        message.contains("is of set 3, and the file holds set 4"),
        "{message}"
    );

    folder.remove("vectors/4-bindings.jsonl");
    folder.write(
        "vectors/3-expressions.jsonl",
        format!("{ADDS}\n{REFUSES}\n{ADDS}\n"),
    );
    let said = folder.check();
    assert_eq!(said.exit, Some(1));
    let findings = said.findings();
    let [(rule, place, message)] = findings.as_slice() else {
        panic!("{findings:?}");
    };
    assert_eq!(
        (rule.as_str(), place.clone()),
        (
            "case",
            format!("{}:3", folder.path("vectors/3-expressions.jsonl"))
        )
    );
    assert!(message.contains("stands on line 1 too"), "{message}");
}

/// A file of `vectors/` that is no set's file is refused, since none of its cases would be read; so is a last line with no end.
///
/// Scenario: beside a sound file of set 3, `vectors/` holds a file misnamed in four ways and a folder named as a set's file; then the sound file loses its last line's end.
///
/// Expected behavior:
/// - the first run exits 1 with a finding of the rule `vectors` for each of the five;
/// - the second exits 1 with one finding of the rule `case`, at the last line.
#[test]
fn what_no_case_could_be_read_from_is_refused() {
    let folder = Folder::new("what_no_case_could_be_read_from_is_refused");
    folder.write("vectors/3-expressions.jsonl", format!("{ADDS}\n"));
    let misnamed = [
        "3-expression.jsonl",
        "03-expressions.jsonl",
        "11-answers.jsonl",
        "notes.txt",
        "4-bindings.jsonl/1-documents.jsonl",
    ];
    for name in misnamed {
        folder.write(&format!("vectors/{name}"), format!("{ADDS}\n"));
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
        "4-bindings.jsonl",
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
    folder.write("vectors/3-expressions.jsonl", format!("{ADDS}\n{REFUSES}"));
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

/// A file that is not UTF-8 is read on, and what is not UTF-8 in it is refused at its line, beside the findings of the other files.
///
/// Scenario: the file of set 3 holds a sound case with one byte 0xE9, which is no UTF-8; the file of set 4 holds the line `x`.
///
/// Expected behavior:
/// - the program exits 1 with two findings of the rule `case`, each at line 1 of its file;
/// - the first says that the line holds a character outside printable ASCII, the second that it is not JSON.
#[test]
fn a_file_that_is_not_utf_8_is_refused_at_its_line() {
    let folder = Folder::new("a_file_that_is_not_utf_8_is_refused_at_its_line");
    let mut bytes = ADDS.replacen("Two numbers", "Two numb?rs", 1).into_bytes();
    for byte in &mut bytes {
        if *byte == b'?' {
            *byte = 0xE9;
        }
    }
    bytes.push(b'\n');
    folder.write("vectors/3-expressions.jsonl", bytes);
    folder.write("vectors/4-bindings.jsonl", "x\n");

    let said = folder.check();

    assert_eq!(said.exit, Some(1));
    let findings = said.findings();
    let [
        (first, at_first, says_first),
        (second, at_second, says_second),
    ] = findings.as_slice()
    else {
        panic!("{findings:?}");
    };
    assert_eq!(
        (
            first.as_str(),
            at_first.clone(),
            second.as_str(),
            at_second.clone()
        ),
        (
            "case",
            format!("{}:1", folder.path("vectors/3-expressions.jsonl")),
            "case",
            format!("{}:1", folder.path("vectors/4-bindings.jsonl"))
        )
    );
    assert!(
        says_first.contains("outside printable ASCII"),
        "{says_first}"
    );
    assert!(says_second.contains("it is not JSON"), "{says_second}");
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
