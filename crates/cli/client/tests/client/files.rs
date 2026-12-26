// SPDX-License-Identifier: Apache-2.0
//! The caller's files that a leaf reads and writes: an option's object, as JSON text, `@<path>` or `@-`, and the file that `--out` names.

use std::path::{Path, PathBuf};

use kinegraph_cli_client::{Files, Object, written_out};
use output::{FileRefused, FileUnreadable, InvalidArgument, NoFile, ProgramRefusal};
use serde_json::{Map, Value, json};

/// Returns a folder of its own for a test, under the build's own folder for them.
fn folder(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// Returns what the object that `value` gives for `--event` reads as, with `folder` the folder that the program was started in and `input` its standard input.
fn read(value: &str, folder: &Path, input: &[u8]) -> Result<Map<String, Value>, ProgramRefusal> {
    let started = || Some(folder.to_owned());
    let mut input = input;
    let mut files = Files {
        folder: &started,
        input: &mut input,
    };
    Object::of("event", value)?.read("event", &mut files)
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

/// `--out` writes the whole result to its file, and the line holds the file, its bytes and their digest in its place.
///
/// Scenario: a result is written to `record.json`, a path relative to the folder that the program was started in; then to a file in a folder whose own name is 150 characters long; then to a file in a folder that is not there.
///
/// Expected behavior:
/// - the file holds the result as one JSON value, and the line names it whole, as resolved, with its 27 bytes and `sha256:` and the digits of their hash, as `sha256sum` writes them;
/// - the second line names its file whole too, past 128 characters;
/// - the third is `write_refused`, naming the path, cut as a text that the caller gave is.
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
}
