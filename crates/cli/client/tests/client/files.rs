// SPDX-License-Identifier: Apache-2.0
//! The caller's files that a leaf reads and writes: an option's object or its value of any form, as JSON text, `@<path>` or `@-`, and the file that `--out` names.

use std::io::{Cursor, Read};
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use cli_runtime::Expected;
use kinegraph_cli_client::{AnyValue, Files, Object, within, written_out};
use output::{FileRefused, FileUnreadable, InvalidArgument, NoFile, ProgramRefusal};
use serde_json::{Map, Value, json};

/// Returns a folder of its own for a test, under the build's own folder for them.
fn folder(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// The time that a leaf that reads its object is given in these tests, in whole seconds.
const PATIENT: NonZeroU32 = NonZeroU32::new(30).unwrap();

/// Returns what the object that `value` gives for `--event` reads as, within `time`, with `folder` the folder that the program was started in and `input` its standard input; none where the time is up first.
fn read_within(
    time: NonZeroU32,
    value: &str,
    folder: &Path,
    input: Box<dyn Read + Send>,
) -> Option<Result<Map<String, Value>, ProgramRefusal>> {
    let started = || Some(folder.to_owned());
    let mut files = Files {
        folder: &started,
        input: Some(input),
    };
    let object = Object::of("event", value);
    within(time, async move { object?.read("event", &mut files).await }).unwrap()
}

/// Returns what the object that `value` gives for `--event` reads as, with `folder` the folder that the program was started in and `input` its standard input.
fn read(value: &str, folder: &Path, input: &[u8]) -> Result<Map<String, Value>, ProgramRefusal> {
    read_within(
        PATIENT,
        value,
        folder,
        Box::new(Cursor::new(input.to_vec())),
    )
    .unwrap()
}

/// A reader that ends only when its sender is let go, or, so that a test whose read is not ended by the leaf's time ends, after 5 seconds, with an error.
struct Endless(Receiver<()>);

impl Read for Endless {
    fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
        let ended = self.0.recv_timeout(Duration::from_secs(5));
        Err(std::io::Error::other(format!(
            "the reader ended: {ended:?}"
        )))
    }
}

/// Returns the text of an object that nests `levels` deep, each level an object under `a`.
fn nested(levels: usize) -> String {
    format!(
        "{}{{}}{}",
        r#"{"a":"#.repeat(levels - 1),
        "}".repeat(levels - 1)
    )
}

/// Returns `invalid_argument` of `--event`.
fn invalid() -> ProgramRefusal {
    ProgramRefusal::InvalidArgument(InvalidArgument {
        argument: "--event".to_owned(),
        expected: "a JSON object: its JSON text, `@` and the path of a file that holds it, or `@-` to read it from standard input".to_owned(),
        valid: None,
    })
}

/// An option's object is its JSON text, the file that `@` names, from the folder that the program was started in, or standard input for `@-`.
///
/// Scenario: `--event` is given an object's text, `@event.json` of a file in the folder, and `@-` with the object on standard input; then a text that is a list, and a file and standard input that hold a list; then an object that nests 256 deep, as deep as anything read nests (bounds §1), and one that nests 257.
///
/// Expected behavior:
/// - the first three read the object;
/// - the next three are `invalid_argument` of `--event`, saying the three forms;
/// - the object 256 deep is read, and the one 257 deep is `invalid_argument` of `--event`.
#[test]
fn an_object_is_its_text_its_file_or_standard_input() {
    let folder = folder("an_object_is_its_text_its_file_or_standard_input");
    std::fs::write(folder.join("event.json"), r#"{"order": "A-1"}"#).unwrap();
    std::fs::write(folder.join("list.json"), "[1]").unwrap();
    let object = json!({"order": "A-1"}).as_object().unwrap().clone();

    let read = [
        read(r#"{"order": "A-1"}"#, &folder, b""),
        read("@event.json", &folder, b""),
        read("@-", &folder, br#"{"order": "A-1"}"#),
        read("[1]", &folder, b""),
        read("@list.json", &folder, b""),
        read("@-", &folder, b"[1]"),
        read(&nested(256), &folder, b""),
        read(&nested(257), &folder, b""),
    ];
    let deepest: Map<String, Value> =
        serde_json::from_value(nesting::read_json(nested(256).as_bytes()).unwrap()).unwrap();

    assert_eq!(
        read,
        [
            Ok(object.clone()),
            Ok(object.clone()),
            Ok(object),
            Err(invalid()),
            Err(invalid()),
            Err(invalid()),
            Ok(deepest),
            Err(invalid()),
        ]
    );
}

/// An option that takes a JSON value of any form takes each form, by the same three ways, and its word is judged as it is read.
///
/// Scenario: `--payload` is given the JSON text of an object, a list, a text, a number, a boolean and null; then `@list.json` of a file that holds a list, and `@-` with a text on standard input; then `paid`, a word that is no JSON text, and a file that holds it; a file that holds a list of 2,097,153 bytes; and an object that nests 256 deep, as deep as anything read nests (bounds §1), and one that nests 257.
///
/// Expected behavior:
/// - each of the first eight is judged as it is written, and reads as its value;
/// - `paid` is refused as its word is judged and as it is read, and so is its file, as `invalid_argument` of `--payload`, saying a JSON value and the three ways;
/// - the long file is `invalid_argument` of `--payload`, saying a JSON value within the bound;
/// - the object 256 deep is judged as it is written, and reads as its value, and the one 257 deep is refused as `paid` is.
#[test]
fn a_value_of_any_form_is_its_text_its_file_or_standard_input() {
    let folder = folder("a_value_of_any_form_is_its_text_its_file_or_standard_input");
    std::fs::write(folder.join("list.json"), "[1, 2]").unwrap();
    std::fs::write(folder.join("word.json"), "paid").unwrap();
    let long = format!("[\"{}\"]", "x".repeat(2_097_149));
    std::fs::write(folder.join("long.json"), long).unwrap();
    let started = || Some(folder.clone());
    let read = |value: &str| {
        let mut files = Files {
            folder: &started,
            input: Some(Box::new(Cursor::new(b"\"paid\"".to_vec()))),
        };
        let value = AnyValue::of("payload", value);
        within(
            PATIENT,
            async move { value?.read("payload", &mut files).await },
        )
        .unwrap()
        .unwrap()
    };
    let refused = |expected: &str| {
        Err(ProgramRefusal::InvalidArgument(InvalidArgument {
            argument: "--payload".to_owned(),
            expected: expected.to_owned(),
            valid: None,
        }))
    };
    let ways = "a JSON value: its JSON text, `@` and the path of a file that holds it, or `@-` to read it from standard input";

    for (word, value) in [
        (r#"{"cents": 5}"#, json!({"cents": 5})),
        ("[1]", json!([1])),
        (r#""paid""#, json!("paid")),
        ("1.5", json!(1.5)),
        ("true", json!(true)),
        ("null", Value::Null),
        ("@list.json", json!([1, 2])),
        ("@-", json!("paid")),
    ] {
        assert_eq!(AnyValue::form(word), Ok(json!(word)));
        assert_eq!(read(word), Ok(value), "{word}");
    }
    let deepest = nested(256);
    let value: Value = nesting::read_json(deepest.as_bytes()).unwrap();
    assert_eq!(AnyValue::form(&deepest), Ok(json!(deepest)));
    assert_eq!(read(&deepest), Ok(value));
    for word in ["paid", &nested(257)] {
        assert_eq!(AnyValue::form(word), Err(Expected(ways.to_owned())));
        assert_eq!(read(word), refused(ways));
    }
    assert_eq!(read("@word.json"), refused(ways));
    assert_eq!(
        read("@long.json"),
        refused("a JSON value of 2,097,152 bytes at most, the bound of a call's body")
    );
}

/// A file that cannot be read as text is refused by why, naming the path as the system resolves it.
///
/// Scenario: `--event` names a file that is not there, a folder, and a file that is not UTF-8; then standard input that is not UTF-8.
///
/// Expected behavior:
/// - the first is `no_file`, the second `file_unreadable` of a folder and the third of what is not UTF-8, each with the path resolved from the folder;
/// - standard input that is not UTF-8 is `file_unreadable` of `@-`, the word that names it;
/// - each path is cut as a text that the caller gave is, the build's folder for tests being longer than a line holds.
#[test]
fn a_file_that_cannot_be_read_as_text_is_refused_by_why() {
    let folder = folder("a_file_that_cannot_be_read_as_text_is_refused_by_why");
    std::fs::create_dir(folder.join("inside")).unwrap();
    std::fs::write(folder.join("bytes.json"), [0xff]).unwrap();
    let path = |name: &str| cli_runtime::cut(&folder.join(name).to_string_lossy());

    let read = [
        read("@missing.json", &folder, b""),
        read("@inside", &folder, b""),
        read("@bytes.json", &folder, b""),
        read("@-", &folder, &[0xff]),
    ];

    assert_eq!(
        read,
        [
            Err(ProgramRefusal::NoFile(NoFile {
                path: path("missing.json")
            })),
            Err(ProgramRefusal::FileUnreadable(FileUnreadable::Folder {
                path: path("inside")
            })),
            Err(ProgramRefusal::FileUnreadable(FileUnreadable::NotUtf8 {
                path: path("bytes.json")
            })),
            Err(ProgramRefusal::FileUnreadable(FileUnreadable::NotUtf8 {
                path: "@-".to_owned()
            })),
        ]
    );
}

/// A file or standard input is read no further than the bound of a call's body, 2,097,152 bytes, and one that holds more is refused.
///
/// Scenario: `--event` names a file that holds an object of 2,097,152 bytes, then one of a byte more; then `@-`, standard input holding the same byte more.
///
/// Expected behavior:
/// - the first is read;
/// - the second and the third are `invalid_argument` of `--event`, whose `expected` says the bound.
#[test]
fn a_file_or_standard_input_past_the_bound_of_a_body_is_refused() {
    let folder = folder("a_file_or_standard_input_past_the_bound_of_a_body_is_refused");
    let sized = |bytes: usize| format!(r#"{{"a":"{}"}}"#, "x".repeat(bytes - 8));
    std::fs::write(folder.join("at.json"), sized(2_097_152)).unwrap();
    std::fs::write(folder.join("past.json"), sized(2_097_153)).unwrap();

    let at = read("@at.json", &folder, b"");
    let past = read("@past.json", &folder, b"");
    let input = read("@-", &folder, sized(2_097_153).as_bytes());

    assert_eq!(
        at.map(|object| object["a"].as_str().map(str::len)),
        Ok(Some(2_097_144))
    );
    let refused = ProgramRefusal::InvalidArgument(InvalidArgument {
        argument: "--event".to_owned(),
        expected: "a JSON object of 2,097,152 bytes at most, the bound of a call's body".to_owned(),
        valid: None,
    });
    assert_eq!((past, input), (Err(refused.clone()), Err(refused)));
}

/// A read of standard input that does not end is ended by the leaf's time: the read is on a thread of its own, which the leaf does not wait for.
///
/// Scenario: `--event` is `@-`, and standard input never ends while the test holds its sender; the read is given 1 second.
///
/// Expected behavior:
/// - the time is up, and no object or refusal is given, which the program says as `leaf_timed_out`.
#[test]
fn a_read_that_does_not_end_is_ended_by_the_leafs_time() {
    let folder = folder("a_read_that_does_not_end_is_ended_by_the_leafs_time");
    let (held, endless) = channel();

    let read = read_within(NonZeroU32::MIN, "@-", &folder, Box::new(Endless(endless)));

    assert_eq!(read, None);
    drop(held);
}

/// `--out` writes the whole result to its file, and the line holds the file, its bytes and their SHA-256 in its place.
///
/// Scenario: a result is written to `record.json`, a path relative to the folder that the program was started in; then to a file in a folder whose own name is 150 characters long; then to a file in a folder that is not there; and to `record.json` where the folder that the program was started in cannot be read.
///
/// Expected behavior:
/// - the file holds the result as one JSON value, and the line names it whole, as resolved, with its 27 bytes and `sha256:` and the digits of their hash, as `sha256sum` writes them;
/// - the second line names its file whole too, past 128 characters;
/// - the third is `write_refused`, naming the path, cut as a text that the caller gave is;
/// - the last is `write_refused` of `record.json`, which says that the folder cannot be read and what to do.
#[test]
fn out_writes_the_whole_result_and_names_its_file() {
    let folder = folder("out_writes_the_whole_result_and_names_its_file");
    let started = || Some(folder.clone());
    let result = json!({"number": 3, "events": ["a"]});

    let deep = folder.join("x".repeat(150));
    std::fs::create_dir(&deep).unwrap();

    let out = written_out(Path::new("record.json"), &result, &started).unwrap();
    let long = written_out(&deep.join("record.json"), &result, &started).unwrap();
    let refused = written_out(Path::new("none/record.json"), &result, &started).unwrap_err();

    let written = std::fs::read(folder.join("record.json")).unwrap();
    assert_eq!(written, br#"{"number":3,"events":["a"]}"#);
    assert_eq!(out.out, folder.join("record.json").to_string_lossy());
    assert_eq!(long.out, deep.join("record.json").to_string_lossy());
    assert!(Path::new(&long.out).is_file());
    assert_eq!(out.bytes, 27);
    assert_eq!(
        out.sha256,
        "sha256:a95e1f71b6f88c0176b943168282da5ba1ffdf8cd752ba47ff377d6cc2ae8e23"
    );
    let ProgramRefusal::WriteRefused(FileRefused { path, .. }) = refused else {
        panic!("{refused:?} is no refusal to write");
    };
    assert_eq!(
        path,
        cli_runtime::cut(&folder.join("none/record.json").to_string_lossy())
    );
    let gone = written_out(Path::new("record.json"), &result, &|| None).unwrap_err();
    let why = cli_runtime::NO_START_FOLDER.to_owned();
    let path = "record.json".to_owned();
    assert_eq!(
        gone,
        ProgramRefusal::WriteRefused(FileRefused { path, why })
    );
}

/// `--out` replaces an earlier file whole, and a path that names a folder is refused.
///
/// Scenario: a folder holds `record.json`, longer than the result; a result is written to it; then a result is written to `inside`, a folder.
///
/// Expected behavior:
/// - `record.json` holds the result alone, and the folder holds nothing else but `inside`;
/// - the second is `write_refused`, and leaves the folder as it was.
#[test]
fn out_replaces_an_earlier_file_whole() {
    let folder = folder("out_replaces_an_earlier_file_whole");
    std::fs::write(folder.join("record.json"), "x".repeat(100)).unwrap();
    std::fs::create_dir(folder.join("inside")).unwrap();
    let started = || Some(folder.clone());
    let listed = || {
        let mut names: Vec<String> = (std::fs::read_dir(&folder).unwrap())
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    };

    written_out(Path::new("record.json"), &json!({"number": 1}), &started).unwrap();
    let after_written = listed();
    let refused = written_out(Path::new("inside"), &json!({"number": 1}), &started);

    assert_eq!(
        std::fs::read(folder.join("record.json")).unwrap(),
        br#"{"number":1}"#
    );
    assert_eq!(after_written, ["inside", "record.json"]);
    assert!(
        matches!(refused, Err(ProgramRefusal::WriteRefused(_))),
        "{refused:?}"
    );
    assert_eq!(listed(), ["inside", "record.json"]);
}
