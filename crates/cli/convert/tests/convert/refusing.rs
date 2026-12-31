// SPDX-License-Identifier: Apache-2.0
//! Why `convert` is refused (converting §2, §5), each reason alone and two at once, of which the first in the page's order is given; and that a refusal writes no file.

use std::ffi::OsString;
use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};

use cli_runtime::{Asked, Tree, cut_path, read_judged};
use kinegraph_cli_convert::{description, judged};
use output::{LeafDescription, NotConverted, NotConvertedWhy, ProgramRefusal};
use serde_json::{Value, json};

use crate::aids::{WAIT, beside, converted, of_node};
use crate::shared::folder;

/// A folder that the system lets no one write in for as long as this stands. It is opened again where the test fails too, so that the next run can empty it.
struct Closed<'f>(&'f Path);

impl<'f> Closed<'f> {
    /// Closes `folder`.
    fn of(folder: &'f Path) -> Self {
        fs::set_permissions(folder, Permissions::from_mode(0o500)).unwrap();
        Self(folder)
    }
}

impl Drop for Closed<'_> {
    fn drop(&mut self) {
        // A test that fails is not to panic once more here.
        let _opened = fs::set_permissions(self.0, Permissions::from_mode(0o700));
    }
}

/// Returns the reason of the refusal of `convert` run with `args` in `at`, with its details.
fn refused(args: &Value, at: &Path) -> (String, Value) {
    let refusal = converted(args, at).unwrap_err();
    let reason = json!(refusal.reason());
    (
        reason.as_str().unwrap().to_owned(),
        Value::Object(refusal.details()),
    )
}

/// Returns the reason alone, and for `invalid_argument` the argument, of the refusal of `convert` run with `args` in `at`.
fn reason(args: &Value, at: &Path) -> String {
    let (reason, details) = refused(args, at);
    match details.get("argument").and_then(Value::as_str) {
        Some(argument) => format!("{reason} {argument}"),
        None => reason,
    }
}

/// An old document of the workflow `refunds`, with no node.
fn old() -> String {
    of_node("")
}

/// Writes in the folder `at` the files of these tests, and returns the folder as the system resolves it: `old.json`, a document of the old format; `late.json`, a scenario of it; `refunds.workflow.json`, a document of this format, with its lock file; `refused.json`, one that the check refuses; `mapped.json`, one whose start maps its event; `words.json`, which is no JSON; `list.json`, a list; `bytes.json`, no text; `taken`, a folder in which the new files' names are taken; and `file`, a file.
fn files(at: &Path) -> PathBuf {
    beside(at, WAIT);
    let mapped = r#"{"kinegraph":1,"name":"refunds","nodes":[{"id":"start","kind":"on_start@1","with":{"event_schema":{"type":"object"},"input_mapping":{}}},{"id":"pause","kind":"wait@1","with":{"duration_seconds":60}}],"edges":[{"from":"start","to":"pause"}]}"#;
    fs::create_dir(at.join("taken")).unwrap();
    for (name, text) in [
        ("old.json", old().as_str()),
        ("late.json", r#"{"name":"late"}"#),
        (
            "refused.json",
            r#"{"kinegraph":1,"name":"refunds","colour":"red"}"#,
        ),
        ("mapped.json", mapped),
        ("words.json", "refunds"),
        ("list.json", "[]"),
        ("file", ""),
        ("taken/refunds.workflow.json", ""),
        ("taken/late.scenario.json", ""),
    ] {
        fs::write(at.join(name), text).unwrap();
    }
    fs::write(at.join("bytes.json"), b"{\"name\":\"\xff\"}").unwrap();
    fs::canonicalize(at).unwrap()
}

/// Returns what stands in the folder `at` and beneath it, in order, each by its path with what it holds: a file its bytes, and a folder or a link nothing.
fn held(at: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut found = Vec::new();
    for entry in fs::read_dir(at).unwrap() {
        let entry = entry.unwrap();
        let (path, kind) = (entry.path(), entry.file_type().unwrap());
        let bytes = if kind.is_file() {
            fs::read(&path).unwrap()
        } else {
            Vec::new()
        };
        if kind.is_dir() {
            found.extend(held(&path));
        }
        found.push((path, bytes));
    }
    found.sort();
    found
}

/// Invocations for each of which one reason alone holds, each a line of two cells: the arguments, over the files of [`files`] and of the test, and the reason, with the argument of `invalid_argument`.
const ALONE: &str = r#"
    {"file":"old.json","dir":"file"} | invalid_argument --dir
    {"file":"old.json","kind":["wait=shop.wait@1"]} | invalid_argument --kind
    {"file":"old.json","kind":["source=shop.start@1"]} | invalid_argument --kind
    {"file":"old.json","kind":["ctx_shop_tell=shop.tell@1"]} | invalid_argument --kind
    {"file":"old.json","kind":["agent=shop.a@1","agent=shop.b@1"]} | invalid_argument --kind
    {"file":"old.json","kind":["agent=shop.a"]} | invalid_argument --kind
    {"file":"none.json","dir":"new"} | no_file
    {"file":"shut.json","dir":"new"} | read_refused
    {"file":"taken","dir":"new"} | file_unreadable
    {"file":"bytes.json","dir":"new"} | file_unreadable
    {"file":"late.json","document":"none.json","dir":"new"} | no_file
    {"file":"late.json","document":"shut.json","dir":"new"} | read_refused
    {"file":"late.json","document":"taken","dir":"new"} | file_unreadable
    {"file":"late.json","document":"bytes.json","dir":"new"} | file_unreadable
    {"file":"words.json","dir":"new"} | not_converted
    {"file":"late.json","dir":"new"} | not_converted
    {"file":"old.json","document":"refunds.workflow.json","dir":"new"} | not_converted
    {"file":"late.json","document":"refused.json","dir":"new"} | document_refused
    {"file":"late.json","document":"locks/refunds.workflow.json","dir":"new"} | document_refused
    {"file":"late.json","document":"unread/refunds.workflow.json","dir":"new"} | read_refused
    {"file":"late.json","document":"mapped.json","dir":"new"} | not_converted
    {"file":"old.json","dir":"new","out":"old.json"} | invalid_argument --out
"#;

/// Each reason of the page refuses the leaf where it alone holds, and no file is written.
///
/// Scenario: the leaf runs with `--dir` naming a file; with `--kind` naming a type that has a kind, a type twice, and a kind with no version; over a file and a document that do not stand, that are folders, that may not be read and that hold no text; over each file that is not converted; beside a document that the check refuses, one whose lock file it refuses, one whose lock file may not be read, and one whose start maps its event; with `--out` naming the file; and with a new file whose name is taken, in the old file's folder, and in one that may not be written. The test needs a user whom the system holds to a file's mode, and so not root.
///
/// Expected behavior:
/// - each is refused for its reason, `invalid_argument` with its argument;
/// - the folder holds the files that it held, and no folder of `--dir` is made for a refusal that comes before `path_taken`.
#[test]
fn each_reason_refuses_where_it_alone_holds() {
    let at = folder("alone");
    let real = files(&at);
    for name in [
        "shut.json",
        "locks/refunds.workflow.json",
        "unread/refunds.workflow.json",
        "unread/kinds.lock.json",
    ] {
        fs::create_dir_all(at.join(name).parent().unwrap()).unwrap();
        fs::copy(at.join("refunds.workflow.json"), at.join(name)).unwrap();
    }
    fs::write(at.join("locks/kinds.lock.json"), "{}").unwrap();
    for shut in ["shut.json", "unread/kinds.lock.json"] {
        fs::set_permissions(at.join(shut), Permissions::from_mode(0o000)).unwrap();
    }
    assert!(
        fs::read(at.join("shut.json")).is_err(),
        "the test needs a user whom the system holds to a file's mode, and so not root"
    );
    let entries = |at: &Path| fs::read_dir(at).unwrap().count();
    let stood = entries(&at);

    for line in ALONE.lines().filter(|line| !line.trim().is_empty()) {
        let (args, expected) = line.split_once('|').unwrap();
        let args = serde_json::from_str(args).unwrap();
        assert_eq!(reason(&args, &at), expected.trim(), "{args}");
    }
    assert!(!at.join("new").exists());
    assert_eq!(
        refused(&json!({"file": "old.json"}), &at),
        (
            "path_taken".to_owned(),
            json!({"path": cut_path(&real.join("refunds.workflow.json"))})
        )
    );

    let closed = at.join("closed");
    fs::create_dir(&closed).unwrap();
    let shut = Closed::of(&closed);
    let in_it = refused(&json!({"file": "old.json", "dir": "closed"}), &at);
    let under_it = refused(&json!({"file": "old.json", "dir": "closed/new"}), &at);
    let left = entries(&closed);
    drop(shut);
    for (reason, details) in [in_it, under_it] {
        assert_eq!(reason, "write_refused");
        assert!(
            details["why"]
                .as_str()
                .unwrap()
                .contains("Permission denied"),
            "{details}"
        );
    }
    assert_eq!(left, 0);
    assert_eq!(entries(&at), stood + 1);
}

/// Where two reasons hold at once, the first of the page's order is given.
///
/// Scenario: for each reason of the page's order and the one after it, in turn, an invocation in which both hold: `--kind` naming a type that has a kind and `--dir` a file; that `--dir` and a file that does not stand; a file and a document that do not stand; a document that does not stand and a file that is no JSON; a file that is no old scenario and a document that the check refuses; a document that the check refuses and whose start maps its event; a start that maps its event and `--out` naming the scenario; `--out` naming the old file and a new file whose name is taken; and a new file whose name is taken in a folder that may not be written.
///
/// Expected behavior:
/// - each invocation is refused for the first of its two.
#[test]
fn of_two_reasons_the_first_in_the_pages_order_is_given() {
    let at = folder("order2");
    let real = files(&at);
    let mapped = fs::read_to_string(at.join("mapped.json")).unwrap();
    let mapped = mapped.replacen('{', r#"{"colour":"red","#, 1);
    fs::write(at.join("both.json"), mapped).unwrap();
    let kind = json!(["wait=shop.wait@1"]);

    assert_eq!(
        reason(
            &json!({"file": "old.json", "dir": "file", "kind": kind}),
            &at
        ),
        "invalid_argument --kind"
    );
    assert_eq!(
        reason(&json!({"file": "none.json", "dir": "file"}), &at),
        "invalid_argument --dir"
    );
    let none = refused(&json!({"file": "none.json", "document": "gone.json"}), &at);
    assert_eq!(
        none,
        (
            "no_file".to_owned(),
            json!({"path": cut_path(&real.join("none.json"))})
        )
    );
    let gone = refused(&json!({"file": "words.json", "document": "gone.json"}), &at);
    assert_eq!(
        gone,
        (
            "no_file".to_owned(),
            json!({"path": cut_path(&real.join("gone.json"))})
        )
    );
    let why = |file: &str, document: &str| {
        let args = json!({"file": file, "document": document, "dir": "taken", "out": file});
        let (reason, details) = refused(&args, &at);
        (reason, details["why"].clone())
    };
    assert_eq!(why("words.json", "refused.json").0, "not_converted");
    assert_eq!(
        why("old.json", "refused.json"),
        ("not_converted".to_owned(), json!("not_old"))
    );
    assert_eq!(why("late.json", "both.json").0, "document_refused");
    assert_eq!(
        why("late.json", "mapped.json"),
        ("not_converted".to_owned(), json!("input_by_mapping"))
    );
    assert_eq!(
        reason(
            &json!({"file": "old.json", "dir": "taken", "out": "old.json"}),
            &at
        ),
        "invalid_argument --out"
    );

    let taken = at.join("taken");
    let shut = Closed::of(&taken);
    let of_both = [
        json!({"file": "old.json", "dir": "taken"}),
        json!({"file": "late.json", "document": "refunds.workflow.json", "dir": "taken"}),
    ]
    .map(|args| reason(&args, &at));
    drop(shut);
    assert_eq!(of_both, ["path_taken", "path_taken"]);
}

/// The result that `--out` asks for is written over no file of its invocation: the leaf is refused, before anything is written, where `--out` names the file that is converted, the document given or the new file, by whatever path.
///
/// Scenario: a document and a scenario are each converted into a folder that is missing, with `--out` naming in turn the old file, the document and the new file, each by its own path, and some up through a folder, through a link, and through a link that leads to where the new file is to stand; a document is converted in its own folder, with `--out` naming the new file there; and then one is with `--out` naming a link that leads to itself.
///
/// Expected behavior:
/// - each but the last is `invalid_argument` of `--out`;
/// - every file holds what it held, and nothing else stands, no folder of `--dir` among it;
/// - the last names none of the three, and is converted.
#[test]
fn the_result_is_written_over_no_file_of_its_invocation() {
    let at = folder("out");
    let _real = files(&at);
    fs::create_dir(at.join("own")).unwrap();
    fs::write(at.join("own/old.json"), old()).unwrap();
    for (leads, link) in [
        ("old.json", "to-old"),
        ("refunds.workflow.json", "to-document"),
        ("new/refunds.workflow.json", "to-new"),
        ("to-itself", "to-itself"),
    ] {
        symlink(leads, at.join(link)).unwrap();
    }
    let stood = held(&at);

    let document = json!({"file": "old.json", "dir": "new"});
    let scenario = json!({"file": "late.json", "document": "refunds.workflow.json", "dir": "new"});
    let own = json!({"file": "own/old.json"});
    for (args, outs) in [
        (&document, &["old.json", "taken/../old.json", "to-old"][..]),
        (
            &document,
            &[
                "new/refunds.workflow.json",
                "new/../new/refunds.workflow.json",
                "to-new",
            ],
        ),
        (&own, &["own/refunds.workflow.json"]),
        (&scenario, &["late.json"]),
        (&scenario, &["refunds.workflow.json", "to-document"]),
        (&scenario, &["new/late.scenario.json"]),
    ] {
        for out in outs {
            let mut args = args.clone();
            args["out"] = json!(out);
            assert_eq!(reason(&args, &at), "invalid_argument --out", "{args}");
        }
    }
    assert_eq!(held(&at), stood);

    let mut args = document;
    args["out"] = json!("to-itself");
    assert!(converted(&args, &at).is_ok());
}

/// Each cause of `not_converted` is named with its details.
///
/// Scenario: files that are no JSON, that name a key twice and that nest deeper than a file may, each with characters of several bytes before the place; a file that is no document of the old format, for each way of being none; one that is no old scenario; and a scenario whose trigger, named or the document's first, maps its event.
///
/// Expected behavior:
/// - the first three are `not_json`, with the line and the column, in code points, at which each stops being such a file, a comma with nothing after it at the comma, as the check places it;
/// - the next are `not_old`;
/// - the last are `input_by_mapping`, with the trigger's id;
/// - each names the file as the system resolves it.
#[test]
fn each_cause_of_not_converted_is_named_with_its_details() {
    let at = folder("causes");
    let real = files(&at);
    let path = cut_path(&real.join("given.json"));
    let given = |text: &str, document: Option<&str>| {
        fs::write(at.join("given.json"), text).unwrap();
        let mut args = json!({"file": "given.json"});
        if let Some(document) = document {
            args["document"] = json!(document);
        }
        let ProgramRefusal::NotConverted(refused) = converted(&args, &at).unwrap_err() else {
            panic!("{text} is refused for another reason");
        };
        assert_eq!(refused.path, path);
        refused
    };
    let deep = format!("{{\"é\":\n \"é\", \"deep\": {}", "[".repeat(300));
    for (text, line, column) in [
        ("", 1, 1),
        ("refunds", 1, 1),
        ("{\"é\": \"é\",}", 1, 10),
        ("{\n  \"name\": \"é\", 7\n}", 2, 16),
        ("{\"é\": 1,\n \"é\": 2}", 2, 2),
        ("{} {}", 1, 4),
    ] {
        let details = Value::Object(ProgramRefusal::NotConverted(given(text, None)).details());
        assert_eq!(
            details,
            json!({"path": path, "why": "not_json", "line": line, "column": column}),
            "{text}"
        );
    }
    let NotConverted {
        path: _,
        why: NotConvertedWhy::NotJson { line, column },
    } = given(&deep, None)
    else {
        panic!("a file that nests too deep is refused for another cause");
    };
    assert_eq!(line.get(), 2);
    assert_eq!(
        usize::try_from(column.get()).unwrap(),
        " \"é\", \"deep\": ".chars().count() + nesting::DEEPEST
    );

    let not_old = json!({"path": path, "why": "not_old"});
    for text in [
        "[]",
        "3",
        "{}",
        r#"{"agent_spec_version":3}"#,
        r#"{"agent_spec_version":"4"}"#,
        r#"{"name":"late"}"#,
    ] {
        let details = ProgramRefusal::NotConverted(given(text, None)).details();
        assert_eq!(Value::Object(details), not_old, "{text}");
    }
    for text in [
        "[]",
        "3",
        r#"{"agent_spec_version":4}"#,
        r#"{"agent_spec_version":3,"name":"late"}"#,
    ] {
        let details =
            ProgramRefusal::NotConverted(given(text, Some("refunds.workflow.json"))).details();
        assert_eq!(Value::Object(details), not_old, "{text}");
    }
    for text in [r#"{"name":"late"}"#, r#"{"name":"late","source":"start"}"#] {
        let details = ProgramRefusal::NotConverted(given(text, Some("mapped.json"))).details();
        assert_eq!(
            Value::Object(details),
            json!({"path": path, "why": "input_by_mapping", "trigger": "start"}),
            "{text}"
        );
    }
}

/// The words of `convert` are judged as they are read: a kind of its form for a type to which the leaf gives none, and never beside a document.
///
/// Scenario: the reader of the words, over a tree of `convert` alone and with its forms, reads an invocation with each option; one with two of `--kind`; one of a type that has a kind, one of no type, and one of a kind with no version; one with an empty `--dir`; and `--kind` beside `--document`, in either order.
///
/// Expected behavior:
/// - the first two run, with a list of what `--kind` names;
/// - each of the others is refused as `invalid_argument` of the option at fault, and of the two together of the second that is given.
#[test]
fn the_words_are_judged_as_they_are_read() {
    let leaf = description().unwrap();
    let tree = Tree::new(vec![vec![leaf]], &[]).unwrap();
    let mut forms = |_: &LeafDescription, member: &str, value: &str| judged(member, value);
    let mut asked = |words: &[&str]| {
        let words: Vec<OsString> = ["convert", "old.json"]
            .iter()
            .chain(words)
            .map(OsString::from)
            .collect();
        let invocation = read_judged(&tree, &words, &mut forms).unwrap();
        let Asked::Run { leaf: _, args } = invocation.asked() else {
            panic!("{words:?} runs no leaf");
        };
        (args.clone().map(Value::Object))
            .map_err(|misread| misread.refusal().details()["argument"].clone())
    };
    assert_eq!(
        asked(&[
            "--dir",
            "new",
            "--document",
            "refunds.workflow.json",
            "--out",
            "out.json"
        ]),
        Ok(
            json!({"file": "old.json", "dir": "new", "document": "refunds.workflow.json", "out": "out.json"})
        )
    );
    assert_eq!(
        asked(&[
            "--kind",
            "agent=shop.a@1",
            "--kind",
            "http_request=http_request@1"
        ]),
        Ok(json!({"file": "old.json", "kind": ["agent=shop.a@1", "http_request=http_request@1"]}))
    );
    for words in [
        "switch=shop.a@1",
        "=shop.a@1",
        "agent=shop.a",
        "agent",
        "ctx_shop_a=shop.a@1",
    ] {
        assert_eq!(asked(&["--kind", words]), Err(json!("--kind")), "{words}");
    }
    assert_eq!(asked(&["--dir", ""]), Err(json!("--dir")));
    let (kind, document) = (["--kind", "agent=shop.a@1"], ["--document", "a.json"]);
    assert_eq!(asked(&[kind, document].concat()), Err(json!("--document")));
    assert_eq!(asked(&[document, kind].concat()), Err(json!("--kind")));
}
