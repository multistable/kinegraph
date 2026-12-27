// SPDX-License-Identifier: Apache-2.0
//! Why `init` is refused (project §3), and what is on the disk after each refusal: a name that is no workflow's name or opens with a digit, and both switches, as the words are read; anything that stands at the new folder's path, `path_taken`; and a write that the system refuses, `write_refused`, after which no folder of the leaf's own is left.

use std::ffi::OsString;
use std::fs::{self, Permissions};
use std::io;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use cli_runtime::{Asked, Expected, Tree, read_judged};
use kinegraph_cli_init::{description, judged, written_by};
use output::{FileRefused, LeafDescription, PathTaken, ProgramRefusal};
use serde_json::{Map, Value, json};

use crate::aids::{initialized, standing};
use crate::shared::folder;

/// What a name that `init` does not take is to be.
const NAME_FORM: &str = "a workflow's name that opens with a letter: groups of lower-case letters and digits, joined by single hyphens, such as `order-refunds`";

/// A name is taken where it is a workflow's name that opens with a letter, and refused as its word is read where it is not, with what it is to be.
///
/// Scenario: the leaf's form judges `refunds`, `order-refunds`, `a1-2b` and `a`, then `Refunds`, `a--b`, `-a`, `a-`, an empty name, `a_b`, `a.b`, `1refunds` and `9`.
///
/// Expected behavior:
/// - the first four are taken, as they are written;
/// - each of the others is refused, as a workflow's name that opens with a letter.
#[test]
fn a_name_is_taken_where_it_is_a_workflows_name_that_opens_with_a_letter() {
    for name in ["refunds", "order-refunds", "a1-2b", "a"] {
        assert_eq!(judged("name", name), Ok(json!(name)), "{name}");
    }
    for name in [
        "Refunds", "a--b", "-a", "a-", "", "a_b", "a.b", "1refunds", "9",
    ] {
        assert_eq!(
            judged("name", name),
            Err(Expected(NAME_FORM.to_owned())),
            "{name}"
        );
    }
}

/// The two switches together are refused as `invalid_argument` of the second that is given, as the leaf's description states under `not`, and each alone is taken.
///
/// Scenario: the reader of the words, over a tree of `init` alone and with its forms, reads `init refunds --python --rust`, `init refunds --rust --python`, `init refunds --python` and `init refunds --rust`.
///
/// Expected behavior:
/// - the first names `--rust` and the second `--python`, each "not given" since the other excludes it;
/// - the description's parameters say under `not` that `python` and `rust` exclude each other;
/// - each switch alone runs with the name and the switch.
#[test]
fn both_switches_are_refused_as_the_words_are_read() {
    let leaf = description().unwrap();
    let tree = Tree::new(vec![vec![leaf.clone()]], &[]).unwrap();
    let mut forms = |_: &LeafDescription, member: &str, value: &str| judged(member, value);
    let mut asked = |line: &str| {
        let words: Vec<OsString> = line.split(' ').map(OsString::from).collect();
        let invocation = read_judged(&tree, &words, &mut forms).unwrap();
        let Asked::Run { leaf: _, args } = invocation.asked() else {
            panic!("{line} runs no leaf");
        };
        (args.clone().map(Value::Object))
            .map_err(|misread| Value::Object(misread.refusal().details()))
    };
    let refused = |argument: &str, other: &str| {
        Err(
            json!({"argument": argument, "expected": format!("not given, since `{other}` excludes it")}),
        )
    };

    assert_eq!(
        asked("init refunds --python --rust"),
        refused("--rust", "--python")
    );
    assert_eq!(
        asked("init refunds --rust --python"),
        refused("--python", "--rust")
    );
    assert_eq!(
        leaf.leaf().parameters["not"],
        json!({"required": ["python", "rust"]})
    );
    assert_eq!(
        asked("init refunds --python"),
        Ok(json!({"name": "refunds", "python": true}))
    );
    assert_eq!(
        asked("init refunds --rust"),
        Ok(json!({"name": "refunds", "rust": true}))
    );
}

/// Anything that stands at the new folder's path refuses the leaf as `path_taken`, with that path as the system resolves it, and is left as it was: a file, a folder that holds a file, a link to nothing and a link to a folder.
///
/// Scenario: four start folders each hold, at `refunds`, a file; a folder with the file `keep`; a link to a path at which nothing stands; and a link to a folder that holds `keep`; `init refunds` is run in each.
///
/// Expected behavior:
/// - each is refused as `path_taken`, with the start folder's `refunds` as the system resolves the start folder;
/// - the file holds what it held, the folders hold `keep` alone, and each link leads where it led; nothing else stands in any start folder.
#[test]
fn anything_at_the_new_folders_path_is_path_taken_and_left_as_it_was() {
    let started = folder("aatnfpiptalaiw");
    let at = |name: &str| {
        let start = started.join(name);
        fs::create_dir_all(&start).unwrap();
        start
    };
    let file = at("file");
    fs::write(file.join("refunds"), "mine").unwrap();
    let full = at("folder");
    fs::create_dir(full.join("refunds")).unwrap();
    fs::write(full.join("refunds/keep"), "mine").unwrap();
    let dangling = at("dangling");
    std::os::unix::fs::symlink(dangling.join("nowhere"), dangling.join("refunds")).unwrap();
    let linked = at("linked");
    let elsewhere = at("elsewhere");
    fs::write(elsewhere.join("keep"), "mine").unwrap();
    std::os::unix::fs::symlink(&elsewhere, linked.join("refunds")).unwrap();

    let refusals = [&file, &full, &dangling, &linked]
        .map(|start| (start, initialized(&json!({"name": "refunds"}), start)));

    for (start, refusal) in &refusals {
        let path = fs::canonicalize(start).unwrap().join("refunds");
        assert_eq!(
            refusal,
            &Err(ProgramRefusal::PathTaken(PathTaken {
                path: path.to_string_lossy().into_owned()
            })),
            "{}",
            start.display()
        );
    }
    assert_eq!(fs::read_to_string(file.join("refunds")).unwrap(), "mine");
    assert_eq!(standing(&file), ["refunds"]);
    assert_eq!(standing(&full), ["refunds/", "refunds/keep"]);
    assert_eq!(
        fs::read_link(dangling.join("refunds")).unwrap(),
        dangling.join("nowhere")
    );
    assert_eq!(standing(&dangling), ["refunds"]);
    assert_eq!(fs::read_link(linked.join("refunds")).unwrap(), elsewhere);
    assert_eq!(standing(&linked), ["refunds"]);
    assert_eq!(standing(&elsewhere), ["keep"]);
}

/// A start folder in which the user may not write refuses the leaf as `write_refused`, with the new folder's path and the system's words, and nothing is left in it.
///
/// Scenario: a start folder that its owner may read and enter and not write; `init refunds` is run there. The test needs a user whom the system holds to a folder's mode, and so not root: where a folder can be made in it all the same, it fails, and says so.
///
/// Expected behavior:
/// - the leaf is refused as `write_refused`, with the start folder's `refunds` and what the system said, "Permission denied" among it;
/// - the start folder holds nothing.
#[test]
fn a_start_folder_that_may_not_be_written_is_write_refused() {
    let started = folder("asftmnbwiwr");
    let path = fs::canonicalize(&started).unwrap().join("refunds");
    fs::set_permissions(&started, Permissions::from_mode(0o500)).unwrap();

    let held = fs::create_dir(started.join("probe")).is_err();
    let refusal = initialized(&json!({"name": "refunds"}), &started);
    fs::set_permissions(&started, Permissions::from_mode(0o700)).unwrap();

    assert!(
        held,
        "the test needs a user whom the system holds to a folder's mode, and so not root"
    );
    let Err(ProgramRefusal::WriteRefused(FileRefused { path: refused, why })) = refusal else {
        panic!("not write_refused: {refusal:?}");
    };
    assert_eq!(refused, path.to_string_lossy());
    assert!(why.contains("Permission denied"), "{why}");
    assert_eq!(standing(&started), Vec::<String>::new());
}

/// A write that the system refuses once the folder is made refuses the leaf as `write_refused` of that write, with its path and the system's words, and the folder that the leaf made is removed, so that the same invocation may be given again.
///
/// Scenario: `init refunds --rust` is run with a write that refuses `src/main.rs`, the third file, then `init refunds` with one that refuses the first; then `init refunds` with the system's own write.
///
/// Expected behavior:
/// - the first is `write_refused` of `refunds/src/main.rs`, and the second of `refunds/kinegraph.toml`, each with what the write said;
/// - after each, the start folder holds nothing;
/// - the third writes the project.
#[test]
fn a_write_refused_after_the_folder_is_made_leaves_no_folder() {
    let started = folder("awrattfimlnf");
    let made = fs::canonicalize(&started).unwrap().join("refunds");
    let refusing = |refused: &'static str| {
        move |path: &Path, bytes: &[u8]| {
            if path.ends_with(refused) {
                return Err(io::Error::other("the disk is full"));
            }
            fs::write(path, bytes)
        }
    };
    let args = |value: Value| -> Map<String, Value> { value.as_object().cloned().unwrap() };
    let start = || Ok(started.clone());

    let rust = written_by(
        &args(json!({"name": "refunds", "rust": true})),
        &start,
        &mut refusing("src/main.rs"),
    );
    let rust_left = standing(&started);
    let python = written_by(
        &args(json!({"name": "refunds"})),
        &start,
        &mut refusing("kinegraph.toml"),
    );
    let python_left = standing(&started);
    let again = initialized(&json!({"name": "refunds"}), &started);

    let refused = |file: &str| {
        Err(ProgramRefusal::WriteRefused(FileRefused {
            path: made.join(file).to_string_lossy().into_owned(),
            why: "the disk is full".to_owned(),
        }))
    };
    assert_eq!(rust.map(|written| written.project), refused("src/main.rs"));
    assert_eq!(
        python.map(|written| written.project),
        refused("kinegraph.toml")
    );
    assert_eq!((rust_left, python_left), (Vec::new(), Vec::new()));
    assert!(again.is_ok(), "{again:?}");
    assert_eq!(standing(&made).len(), 8);
}

/// A start folder that cannot be read refuses the leaf as `write_refused`, with what the system said: the name where the folder is not found at all, and the new folder's path under it where it is not there.
///
/// Scenario: `init refunds` is run where the folder in which the program was started cannot be read, and then in a start folder that does not stand.
///
/// Expected behavior:
/// - the first is `write_refused` of `refunds`, with the system's words;
/// - the second is `write_refused` of the folder's `refunds`, with the system's words, and nothing is made.
#[test]
fn a_start_folder_that_cannot_be_read_is_write_refused() {
    let started = folder("asftcbriwr");
    let gone = started.join("gone");
    let args: Map<String, Value> = json!({"name": "refunds"}).as_object().cloned().unwrap();

    let unread = written_by(
        &args,
        &|| Err(io::Error::other("the folder was removed")),
        &mut |path, bytes| fs::write(path, bytes),
    );
    let missing = initialized(&json!({"name": "refunds"}), &gone);

    assert_eq!(
        unread.map(|written| written.project),
        Err(ProgramRefusal::WriteRefused(FileRefused {
            path: "refunds".to_owned(),
            why: "the folder was removed".to_owned(),
        }))
    );
    let Err(ProgramRefusal::WriteRefused(FileRefused { path, why })) = missing else {
        panic!("not write_refused: {missing:?}");
    };
    assert_eq!(path, gone.join("refunds").to_string_lossy());
    assert!(why.contains("No such file or directory"), "{why}");
    assert_eq!(standing(&started), Vec::<String>::new());
}
