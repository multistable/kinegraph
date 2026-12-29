// SPDX-License-Identifier: Apache-2.0
//! Why `init` is refused (project §3), and what is on the disk after each refusal: a name that is no workflow's name or opens with a digit, and both switches, as the words are read; anything that stands at the new folder's path, `path_taken`; and a write that the system refuses, `write_refused`. A write refused after the folder is made, and a start folder that the system does not give, are held beside the code, in `src/written.rs`.

use std::ffi::OsString;
use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt as _;

use cli_runtime::{Asked, Expected, Tree, cut_path, read_judged};
use kinegraph_cli_init::{description, judged};
use output::{FileRefused, LeafDescription, PathTaken, ProgramRefusal};
use serde_json::{Value, json};

use crate::aids::{initialized, standing};
use crate::shared::folder;

/// What a name that `init` does not take is to be.
const NAME_FORM: &str = "a workflow's name that opens with a letter: groups of lower-case letters and digits, joined by single hyphens, 63 characters at most, such as `order-refunds`";

/// A name is taken where it is a workflow's name that opens with a letter, and refused as its word is read where it is not, with what it is to be.
///
/// Scenario: the leaf's form judges `refunds`, `order-refunds`, `a1-2b`, `a` and a name of 63 letters, then `Refunds`, `a--b`, `-a`, `a-`, an empty name, `a_b`, `a.b`, `1refunds`, `9` and a name of 64 letters; and the leaf's description is read.
///
/// Expected behavior:
/// - the first five are taken, as they are written;
/// - each of the others is refused, as a workflow's name that opens with a letter;
/// - the description states 63 as the most characters of the name.
#[test]
fn a_name_is_taken_where_it_is_a_workflows_name_that_opens_with_a_letter() {
    let (longest, past) = ("a".repeat(63), "a".repeat(64));
    for name in ["refunds", "order-refunds", "a1-2b", "a", &longest] {
        assert_eq!(judged("name", name), Ok(json!(name)), "{name}");
    }
    for name in [
        "Refunds", "a--b", "-a", "a-", "", "a_b", "a.b", "1refunds", "9", &past,
    ] {
        assert_eq!(
            judged("name", name),
            Err(Expected(NAME_FORM.to_owned())),
            "{name}"
        );
    }
    let described = description().unwrap();
    assert_eq!(
        described.leaf().parameters["properties"]["name"]["maxLength"],
        json!(63)
    );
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
/// - each is refused as `path_taken`, with the start folder's `refunds` as the system resolves the start folder, carried as a line carries a path;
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
                path: cut_path(&path)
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
    assert_eq!(refused, cut_path(&path));
    assert!(why.contains("Permission denied"), "{why}");
    assert_eq!(standing(&started), Vec::<String>::new());
}

/// A start folder that does not stand refuses the leaf as `write_refused`, with the new folder's path under it and the system's words, and nothing is made.
///
/// Scenario: `init refunds` is run in a start folder `gone`, which does not stand.
///
/// Expected behavior:
/// - it is `write_refused` of `gone/refunds`, with "No such file or directory" among what the system said;
/// - the folder that would hold `gone` holds nothing.
#[test]
fn a_start_folder_that_does_not_stand_is_write_refused() {
    let started = folder("asftdnsiwr");
    let gone = started.join("gone");

    let missing = initialized(&json!({"name": "refunds"}), &gone);

    let Err(ProgramRefusal::WriteRefused(FileRefused { path, why })) = missing else {
        panic!("not write_refused: {missing:?}");
    };
    assert_eq!(path, cut_path(&gone.join("refunds")));
    assert!(why.contains("No such file or directory"), "{why}");
    assert_eq!(standing(&started), Vec::<String>::new());
}
