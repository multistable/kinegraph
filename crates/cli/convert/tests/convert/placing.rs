// SPDX-License-Identifier: Apache-2.0
//! Where `convert` writes, and where it writes nothing (converting §2): the new file's name and its folder, over nothing that stands (law G3), and no file for one of this format (law G4).

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use cli_runtime::{NO_START_FOLDER, cut_path};
use kinegraph_cli_convert::{Gave, PATH, description, ran};
use output::{Converted, ConvertedWhat, FileRefused, PathTaken, ProgramRefusal};
use serde_json::{Value, json};

use crate::aids::{WAIT, beside, converted, current, of_node};
use crate::shared::folder;

/// An old document of the workflow `refunds`: a start.
fn old() -> String {
    of_node(r#"{"node_id":"start","type":"source","source":{"type":"direct"}}"#)
}

/// Returns the paths of what stands in the folder `at`, in order, a folder with `/` after it.
fn standing(at: &Path) -> Vec<String> {
    let mut found = Vec::new();
    for entry in fs::read_dir(at).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().to_string_lossy().into_owned();
        if entry.file_type().unwrap().is_dir() {
            let within = standing(&entry.path()).into_iter();
            found.extend(within.map(|path| format!("{name}/{path}")));
            found.push(format!("{name}/"));
        } else {
            found.push(name);
        }
    }
    found.sort();
    found
}

/// The leaf stands in the program's tree as `convert`, and its description names it.
///
/// Scenario: the leaf's description is read.
///
/// Expected behavior:
/// - it is a description, of the path `convert`.
#[test]
fn the_leaf_describes_itself() {
    assert_eq!(description().unwrap().leaf().path, PATH);
}

/// A relative `--dir` where the folder that the program was started in cannot be read is `write_refused`, which says so and what to do.
///
/// Scenario: an old file is named by its whole path, and `--dir` is `new`, where the program has no start folder.
///
/// Expected behavior:
/// - it is `write_refused` of `new`, with that sentence, and nothing is written beside the old file.
#[test]
fn a_relative_dir_with_no_start_folder_says_what_to_do() {
    let at = folder("ardwnsfswtd");
    fs::write(at.join("old.json"), old()).unwrap();
    let args = json!({"file": at.join("old.json"), "dir": "new"});

    let refused = ran(args.as_object().unwrap(), &|| None).unwrap_err();

    assert_eq!(
        refused,
        ProgramRefusal::WriteRefused(FileRefused {
            path: "new".to_owned(),
            why: NO_START_FOLDER.to_owned(),
        })
    );
    assert_eq!(standing(&at), ["old.json"]);
}

/// Writes in the folder `at` what is converted there: `old.json`, a document named `refunds`, and a copy of it in `own`; `said.json`, one whose name is a sentence; and `late.json`, a scenario, with the document that it rehearses.
fn placed_files(at: &Path) {
    beside(at, WAIT);
    fs::create_dir(at.join("own")).unwrap();
    let said = old().replace("\"refunds\"", "\"Order refunds\"");
    for (name, text) in [
        ("old.json", old().as_str()),
        ("own/old.json", &old()),
        ("said.json", &said),
        ("late.json", r#"{"name":"A late refund"}"#),
    ] {
        fs::write(at.join(name), text).unwrap();
    }
}

/// A new file stands in the old file's folder, or in the one that `--dir` names, which is made where it is missing, under the name of the document's workflow, or under the old file's where it has none, and a scenario's under the old file's.
///
/// Scenario: a document named `refunds` in `old.json` is converted, then with `--dir` naming a folder two deep that is missing, and again into that one's parent; a document whose name is a sentence; and a scenario in `late.json`.
///
/// Expected behavior:
/// - the files that then stand are those five, each where its invocation says, and the folders on the way;
/// - each result names the old file and the new one, as the system resolves them, and what the file is;
/// - each next action is the judge of the new file: `check` of a document and `test` of a scenario.
#[test]
fn a_new_file_stands_where_the_invocation_says() {
    let at = folder("placed");
    placed_files(&at);
    let real = fs::canonicalize(&at).unwrap();
    let cases = [
        (
            json!({"file": "own/old.json"}),
            "own/old.json",
            "own/refunds.workflow.json",
            "check",
        ),
        (
            json!({"file": "old.json", "dir": "new/deep"}),
            "old.json",
            "new/deep/refunds.workflow.json",
            "check",
        ),
        (
            json!({"file": "old.json", "dir": "new"}),
            "old.json",
            "new/refunds.workflow.json",
            "check",
        ),
        (
            json!({"file": "said.json"}),
            "said.json",
            "said.workflow.json",
            "check",
        ),
        (
            json!({"file": "late.json", "document": "refunds.workflow.json"}),
            "late.json",
            "late.scenario.json",
            "test",
        ),
    ];
    for (args, from, to, judge) in cases {
        let gave = converted(&args, &at).unwrap();
        let (from, to) = (real.join(from), real.join(to));
        assert!(to.is_file(), "{args}");
        assert_eq!(gave.converted.from, cut_path(&from));
        let what = if judge == "test" {
            ConvertedWhat::Scenario
        } else {
            ConvertedWhat::Document
        };
        assert_eq!(gave.converted.what, what);
        assert_eq!(gave.converted.new.unwrap().to, cut_path(&to));
        let commands: Vec<&str> = gave
            .next_actions
            .iter()
            .map(|action| action.command.as_str())
            .collect();
        assert_eq!(commands, [format!("kinegraph {judge} {}", to.display())]);
    }
    assert_eq!(
        standing(&at),
        [
            "kinds.lock.json",
            "late.json",
            "late.scenario.json",
            "new/",
            "new/deep/",
            "new/deep/refunds.workflow.json",
            "new/refunds.workflow.json",
            "old.json",
            "own/",
            "own/old.json",
            "own/refunds.workflow.json",
            "refunds.workflow.json",
            "said.json",
            "said.workflow.json",
        ]
    );
}

/// A new file is written over nothing: where anything stands at its path the leaf is refused as `path_taken`, and what stands there is left as it was, the old file among it.
///
/// Scenario: a document named `refunds` is converted where, at `refunds.workflow.json`, stand a file, a folder, and a link to nothing; where the old file is itself `refunds.workflow.json`; where the folder of `--dir` holds the file; and a scenario in `late.scenario.json` is converted, whose new file would be itself.
///
/// Expected behavior:
/// - each is refused as `path_taken`, with the new file's path as the system resolves it;
/// - each file holds what it held, the folder is empty, and the link leads where it led.
#[test]
fn the_new_file_is_written_over_nothing() {
    let at = folder("over");
    let mine = "mine";
    let name = "refunds.workflow.json";
    for within in ["file", "folder", "link", "itself", "scenario", "dir"] {
        fs::create_dir_all(at.join(within)).unwrap();
        fs::write(at.join(within).join("old.json"), old()).unwrap();
    }
    fs::write(at.join("file").join(name), mine).unwrap();
    fs::create_dir(at.join("folder").join(name)).unwrap();
    symlink(at.join("nowhere"), at.join("link").join(name)).unwrap();
    fs::write(at.join("itself").join(name), old()).unwrap();
    fs::create_dir(at.join("dir/new")).unwrap();
    fs::write(at.join("dir/new").join(name), mine).unwrap();
    let document = beside(&at.join("scenario"), WAIT);
    let late = r#"{"name":"late"}"#;
    fs::write(at.join("scenario/late.scenario.json"), late).unwrap();

    let taken = |args: &Value, started: &str, path: &str| {
        let path = fs::canonicalize(at.join(started)).unwrap().join(path);
        let refused = ProgramRefusal::PathTaken(PathTaken {
            path: cut_path(&path),
        });
        assert_eq!(
            converted(args, &at.join(started)),
            Err(refused),
            "{started}"
        );
    };
    for started in ["file", "folder", "link"] {
        taken(&json!({"file": "old.json"}), started, name);
    }
    taken(&json!({"file": name}), "itself", name);
    taken(
        &json!({"file": "old.json", "dir": "new"}),
        "dir",
        &format!("new/{name}"),
    );
    let scenario = json!({"file": "late.scenario.json", "document": document["document"]});
    taken(&scenario, "scenario", "late.scenario.json");

    let read = |path: &str| fs::read_to_string(at.join(path)).unwrap();
    assert_eq!(read(&format!("file/{name}")), mine);
    assert_eq!(
        standing(&at.join("folder").join(name)),
        Vec::<String>::new()
    );
    assert_eq!(
        fs::read_link(at.join("link").join(name)).unwrap(),
        at.join("nowhere")
    );
    assert!(!at.join("nowhere").exists());
    assert_eq!(read(&format!("itself/{name}")), old());
    assert_eq!(read(&format!("dir/new/{name}")), mine);
    assert_eq!(read("scenario/late.scenario.json"), late);
}

/// Holds that `convert` of `file`, which holds a file of this format that is `what`, writes nothing in the folder `at` with any of `options`, each a JSON object, and is not refused for it.
fn converts_no_further(at: &Path, file: &str, what: ConvertedWhat, options: &[Value]) {
    let (held, stood) = (fs::read_to_string(at.join(file)).unwrap(), standing(at));
    let from = cut_path(&fs::canonicalize(at.join(file)).unwrap());
    for more in options {
        let mut args = json!({"file": file});
        args.as_object_mut()
            .unwrap()
            .extend(more.as_object().cloned().unwrap());
        let nothing = Gave {
            converted: Converted {
                from: from.clone(),
                what,
                new: None,
            },
            next_actions: Vec::new(),
        };
        assert_eq!(converted(&args, at), Ok(nothing), "{args}");
    }
    assert_eq!(fs::read_to_string(at.join(file)).unwrap(), held);
    assert_eq!(standing(at), stood);
}

/// A document of this format is converted no further: nothing is written, whatever the options, and the leaf is not refused.
///
/// Scenario: the document that `convert` made of an old one is given to it again: alone, with `--dir` naming a missing folder, with `--kind`, with `--out`, and with `--document` naming a document that the check refuses; and so is an object of `kinegraph` beside `agent_spec_version` and `scenario`.
///
/// Expected behavior:
/// - each result holds the file's path and `document` alone, with no next action;
/// - the file holds what it held, and nothing else stands in the folder, no folder of `--dir` and no file of `--out` among it.
#[test]
fn a_document_of_this_format_is_converted_no_further() {
    let at = folder("again");
    fs::write(at.join("old.json"), old()).unwrap();
    converted(&json!({"file": "old.json"}), &at).unwrap();
    fs::write(at.join("refused.json"), r#"{"kinegraph":1}"#).unwrap();
    let both = r#"{"kinegraph":2,"scenario":1,"agent_spec_version":4}"#;
    fs::write(at.join("both.json"), both).unwrap();
    let options = [
        json!({}),
        json!({"dir": "missing"}),
        json!({"kind": ["agent=shop.greet@1"]}),
        json!({"out": "out.json"}),
        json!({"document": "refused.json"}),
    ];
    for file in ["refunds.workflow.json", "both.json"] {
        converts_no_further(&at, file, ConvertedWhat::Document, &options);
    }
}

/// A scenario of this format is converted no further: nothing is written, whatever the options, and the leaf is not refused.
///
/// Scenario: the scenario that `convert` made of an old one is given to it again: alone, beside its document, with `--dir` naming a missing folder, with `--kind` and with `--out`.
///
/// Expected behavior:
/// - each result holds the file's path and `scenario` alone, with no next action;
/// - the file holds what it held, and nothing else stands in the folder.
#[test]
fn a_scenario_of_this_format_is_converted_no_further() {
    let at = folder("stays");
    let document = beside(&at, WAIT);
    fs::write(at.join("late.json"), r#"{"name":"late"}"#).unwrap();
    let args = json!({"file": "late.json", "document": document["document"]});
    converted(&args, &at).unwrap();
    let options = [
        json!({}),
        document,
        json!({"dir": "missing"}),
        json!({"kind": ["agent=shop.greet@1"]}),
        json!({"out": "out.json"}),
    ];
    converts_no_further(&at, "late.scenario.json", ConvertedWhat::Scenario, &options);
}

/// `--document` says that the file is a scenario, and reads its document's folder and no other for a lock file.
///
/// Scenario: a scenario in one folder is converted beside a document in another, whose kinds the lock file of the document's folder holds and that of the scenario's does not.
///
/// Expected behavior:
/// - the scenario is converted, and names the document from its own folder.
#[test]
fn a_documents_lock_file_stands_beside_the_document() {
    let at = folder("locks");
    let shop = at.join("shop");
    fs::create_dir(&shop).unwrap();
    beside(&shop, crate::aids::REFUND);
    fs::create_dir(at.join("tests")).unwrap();
    fs::write(at.join("tests/late.json"), r#"{"name":"late"}"#).unwrap();
    let args = json!({"file": "tests/late.json", "document": "shop/refunds.workflow.json"});
    converted(&args, &at).unwrap();
    let new = fs::read_to_string(at.join("tests/late.scenario.json")).unwrap();
    let new: Value = serde_json::from_str(&new).unwrap();
    assert_eq!(new["document"], json!("../shop/refunds.workflow.json"));
    assert_eq!(
        fs::read_to_string(shop.join("refunds.workflow.json")).unwrap(),
        current(crate::aids::REFUND[0], crate::aids::REFUND[1])
    );
}
