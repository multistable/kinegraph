// SPDX-License-Identifier: Apache-2.0
//! The recorded lists under `lists/`: every line of a list is a row of its kinds, or a finding at its line, and a list holds its rows in order, each id once.

use crate::folder::Folder;

/// The file of the capabilities.
pub(crate) const CAPABILITIES: &str = "lists/capabilities.jsonl";

/// The file of the explanations.
pub(crate) const EXPLANATIONS: &str = "lists/explanations.jsonl";

/// Invented capabilities, in their order: a code, a constant, a module that gives nothing else, and the two options of a roast.
pub(crate) const CAPABLE: [&str; 5] = [
    r#"{"row":"code","id":"1a2b3c4d5e","name":"brew.too_hot"}"#,
    r#"{"row":"constant","id":"0f0f0f0f0f","name":"MOST_CUPS","value":12,"unit":"cups"}"#,
    r#"{"row":"nothing","id":"5e5e5e5e5e"}"#,
    r#"{"row":"option","id":"2b2b2b2b2b","name":"Roast.DARK","value":"dark"}"#,
    r#"{"row":"option","id":"3c3c3c3c3c","name":"Roast.LIGHT","value":"light"}"#,
];

/// Invented explanations, in their order: a module and a record, neither with its name.
pub(crate) const EXPLAINED: [&str; 2] = [
    r#"{"row":"module","id":"7a7a7a7a7a"}"#,
    r#"{"row":"record","id":"8b8b8b8b8b"}"#,
];

/// Rows of the recorded form are read, and each is open while `closed.toml` names none.
///
/// Scenario: both lists hold rows of several kinds, among them kinds that hold no name; `write` makes their tables.
///
/// Expected behavior:
/// - `check` then exits 0 and prints no finding;
/// - it says that it read seven rows, all open.
#[test]
fn rows_of_the_recorded_form_are_read_and_open() {
    let folder = Folder::new("rows_of_the_recorded_form_are_read_and_open");
    folder.lines(CAPABILITIES, &CAPABLE);
    folder.lines(EXPLANATIONS, &EXPLAINED);

    let written = folder.judge("write", &|_, _| None);
    let said = folder.check();

    assert_eq!(written.exit, Some(0), "{}", written.out);
    assert_eq!((said.exit, said.out.as_str()), (Some(0), ""));
    assert!(
        said.err.contains("replay: 7 rows: 0 closed, 7 open\n"),
        "{}",
        said.err
    );
}

/// A line that is not a row of its list's form is refused at its line, by the rule `row`, saying what is wrong.
///
/// Scenario: each planted line stands as the second line of a list whose first is a sound row. It is no JSON; no object; holds the file it was read from, or where it may go; a kind that is no text, or of the other list; an id of capitals, or of nine digits; no name where its kind holds one; a name where its kind's name is an address or a title; an empty name, or one of spaces; or a unit that is no text.
///
/// Expected behavior:
/// - the program exits 1 with one finding of the rule `row`, at line 2 of the list, which says what the line breaks;
/// - a kind of the other list is told the kinds of its own.
#[test]
fn a_line_that_is_no_row_is_refused_at_its_line() {
    let capabilities = [
        ("x", "it is not JSON"),
        ("[]", "it is not an object"),
        (
            r#"{"row":"option","id":"2b2b2b2b2b","name":"Roast.DARK","at":"brew/roast.py"}"#,
            "the member `at`, which a row has not",
        ),
        (
            r#"{"row":"option","id":"2b2b2b2b2b","name":"Roast.DARK","place":"general"}"#,
            "the member `place`, which a row has not",
        ),
        (
            r#"{"row":1,"id":"2b2b2b2b2b","name":"Roast.DARK"}"#,
            "its `row` is no text",
        ),
        (
            r#"{"row":"module","id":"2b2b2b2b2b"}"#,
            "its `row` is `module`, which is no kind of `lists/capabilities.jsonl`: its kinds are `code`, `constant`, `field`, `kind`, `nothing`, `operator`, `option`, `port`, `provider`, `route` and `trigger`",
        ),
        (
            r#"{"row":"option","id":"2B2B2B2B2B","name":"Roast.DARK"}"#,
            "its `id` is not ten lowercase hexadecimal digits",
        ),
        (
            r#"{"row":"option","id":"2b2b2b2b2","name":"Roast.DARK"}"#,
            "its `id` is not ten lowercase hexadecimal digits",
        ),
        (
            r#"{"row":"option","id":"2b2b2b2b2b"}"#,
            "it lacks the member `name`, which a row of the kind `option` holds",
        ),
        (
            r#"{"row":"nothing","id":"2b2b2b2b2b","name":"brew/roast.py"}"#,
            "it holds a `name`, which a row of the kind `nothing` has not",
        ),
        (
            r#"{"row":"option","id":"2b2b2b2b2b","name":""}"#,
            "its `name` is no text, or one that is empty or of spaces alone",
        ),
        (
            r#"{"row":"option","id":"2b2b2b2b2b","name":"  "}"#,
            "its `name` is no text, or one that is empty or of spaces alone",
        ),
        (
            r#"{"row":"option","id":"2b2b2b2b2b","name":"Roast.DARK","unit":3}"#,
            "its `unit` is no text",
        ),
    ];
    let test = "a_line_that_is_no_row_is_refused_at_its_line";
    for (line, says) in capabilities {
        refused_on_line_two(test, CAPABILITIES, line, says);
    }
    let record = r#"{"row":"record","id":"8b8b8b8b8b","name":"0001-roast-darker"}"#;
    refused_on_line_two(
        test,
        EXPLANATIONS,
        record,
        "it holds a `name`, which a row of the kind `record` has not",
    );
}

/// Asserts that `line`, put in `list` after a sound row of it in the folder of the test `test`, is refused at line 2 by the rule `row`, with a message that holds `says`.
fn refused_on_line_two(test: &str, list: &str, line: &str, says: &str) {
    let folder = Folder::new(test);
    let first = if list == CAPABILITIES {
        CAPABLE[0]
    } else {
        EXPLAINED[0]
    };
    folder.lines(list, &[first, line]);

    let said = folder.check();

    assert_eq!(said.exit, Some(1), "{line}");
    let findings = said.findings();
    let [(rule, place, message)] = findings.as_slice() else {
        panic!("{line}: {findings:?}");
    };
    assert_eq!(
        (rule.as_str(), place.clone()),
        ("row", format!("{}:2", folder.path(list))),
        "{line}"
    );
    assert!(message.contains(says), "{line}: {message}");
}

/// A list holds its rows in the order of their kinds, then of their ids, each id once, and its last line ends.
///
/// Scenario: a list holds an option before a code; then a code and an option of one id; then a sound row whose line has no end.
///
/// Expected behavior:
/// - each run exits 1 with one finding of the rule `row` at line 2: out of order; the id stands on line 1 too; the last line has no end.
#[test]
fn rows_out_of_order_or_twice_are_refused() {
    let test = "rows_out_of_order_or_twice_are_refused";
    let twice = r#"{"row":"option","id":"1a2b3c4d5e","name":"Roast.DARK"}"#;
    let planted = [
        (
            format!("{}\n{}\n", CAPABLE[3], CAPABLE[0]),
            "stands out of order",
        ),
        (
            format!("{}\n{twice}\n", CAPABLE[0]),
            "the id `1a2b3c4d5e` stands on line 1 too",
        ),
        (
            format!("{}\n{}", CAPABLE[0], CAPABLE[1]),
            "the file's last line has no end",
        ),
    ];
    for (text, says) in planted {
        let folder = Folder::new(test);
        folder.write(CAPABILITIES, &text);

        let said = folder.check();

        assert_eq!(said.exit, Some(1), "{text}");
        let findings = said.findings();
        let [(rule, place, message)] = findings.as_slice() else {
            panic!("{text}: {findings:?}");
        };
        assert_eq!(
            (rule.as_str(), place.clone()),
            ("row", format!("{}:2", folder.path(CAPABILITIES)))
        );
        assert!(message.contains(says), "{message}");
    }
}

/// A file of `lists/` that is neither recorded list is refused, since no row of it would be read.
///
/// Scenario: beside a sound list of capabilities, `lists/` holds `capabilities.json`, a name one letter short of the list's.
///
/// Expected behavior:
/// - the program exits 1 with one finding of the rule `lists`, at line 1 of that file, which says that it is neither recorded list.
#[test]
fn a_file_of_lists_that_is_neither_list_is_refused() {
    let folder = Folder::new("a_file_of_lists_that_is_neither_list_is_refused");
    folder.lines(CAPABILITIES, &CAPABLE);
    folder.lines("lists/capabilities.json", &CAPABLE);
    folder.judge("write", &|_, _| None);

    let said = folder.check();

    assert_eq!(said.exit, Some(1));
    let findings = said.findings();
    let [(rule, place, message)] = findings.as_slice() else {
        panic!("{findings:?}");
    };
    assert_eq!(
        (rule.as_str(), place.clone()),
        (
            "lists",
            format!("{}:1", folder.path("lists/capabilities.json"))
        )
    );
    assert!(
        message.contains("it is neither recorded list, so no row of it would be read"),
        "{message}"
    );
}
