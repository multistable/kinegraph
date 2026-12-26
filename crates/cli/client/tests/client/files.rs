// SPDX-License-Identifier: Apache-2.0
//! The caller's files that a leaf reads and writes: an option's object, as JSON text, `@<path>` or `@-`, and the file that `--out` names.

use std::io::{Cursor, Read};
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use kinegraph_cli_client::{Files, Object, within, written_out};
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

/// `--out` writes its file beside the one that it names and renames it over it, so that an earlier file is replaced whole, and nothing is left beside it.
///
/// Scenario: a folder holds `record.json`, longer than the result, and `kept.json`, another name of the same file; a result is written to `record.json`; then a result is written to `inside`, a folder.
///
/// Expected behavior:
/// - `record.json` holds the result alone, and `kept.json` the earlier text still, since the file was renamed over the name and not written in place;
/// - the folder holds nothing else but `inside`;
/// - the second is `write_refused`, and leaves the folder as it was.
#[test]
fn out_replaces_an_earlier_file_whole_and_leaves_nothing_beside_it() {
    let folder = folder("out_replaces_an_earlier_file_whole_and_leaves_nothing_beside_it");
    std::fs::write(folder.join("record.json"), "x".repeat(100)).unwrap();
    std::fs::hard_link(folder.join("record.json"), folder.join("kept.json")).unwrap();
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
    assert_eq!(
        std::fs::read(folder.join("kept.json")).unwrap(),
        "x".repeat(100).into_bytes()
    );
    assert_eq!(after_written, ["inside", "kept.json", "record.json"]);
    assert!(
        matches!(refused, Err(ProgramRefusal::WriteRefused(_))),
        "{refused:?}"
    );
    assert_eq!(listed(), ["inside", "kept.json", "record.json"]);
}
