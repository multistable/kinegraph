// SPDX-License-Identifier: Apache-2.0
//! That `test` takes its paths by the rule that it shares with `check`, in the runtime, which `check`'s tests hold whole (command line §8): with `.scenario.json` as the ending of the files that it takes of a folder, a file whatever its name, the folder in which the program was started where it is given none, a scenario that two paths give once, `no_file` of a folder that holds none and `read_refused` of one that the system refuses to list, each named as the system resolves it, and an empty path refused as its word is read.

use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use cli_runtime::Expected;
use kinegraph_cli_rehearsals::Leaf;
use output::{FileRefused, NoFile, ProgramRefusal, Tested};
use serde_json::Value;

use crate::aids::{at, completing, plain, refusal, tested, written};
use crate::shared::folder;

/// A file that `test` is given is a scenario whatever its name, and of a folder it takes as its scenarios the files whose names end in `.scenario.json`, and no other.
///
/// Scenario: a folder holds two scenarios, `a.scenario.json` and `b.scenario.json`, of its document `d.workflow.json`, beside `notes.json`, which is not JSON; `test` is given the folder; then a scenario written as `notes.json` in another folder, beside its document, is given as that file.
///
/// Expected behavior:
/// - of the folder, it rehearsed two scenarios, each of which passed, and read neither the document nor `notes.json` as a scenario;
/// - of the file, it rehearsed one.
#[test]
fn a_file_is_a_scenario_whatever_its_name_and_a_folder_s_end_in_scenario_json() {
    let folder = folder("afiaswinaafeisj");
    written(&folder, "d.workflow.json", plain("d"));
    written(
        &folder,
        "a.scenario.json",
        completing("a", "d.workflow.json"),
    );
    written(
        &folder,
        "b.scenario.json",
        completing("b", "d.workflow.json"),
    );
    written(&folder, "notes.json", "{");
    let other = folder.join("other");
    written(&other, "d.workflow.json", plain("d"));
    let notes = written(&other, "notes.json", completing("n", "d.workflow.json"));

    let of_folder = tested(&[&folder], &folder);
    let of_file = tested(&[&notes], &folder);

    assert_eq!(of_folder, Ok(Tested { passed: 2 }));
    assert_eq!(of_file, Ok(Tested { passed: 1 }));
}

/// Given no path, `test` rehearses the scenarios of the folder in which the program was started.
///
/// Scenario: a folder holds a document and one scenario of it; `test` is given no path, started in that folder.
///
/// Expected behavior:
/// - it rehearsed one scenario, which passed.
#[test]
fn given_no_path_the_folder_in_which_the_program_was_started_is_rehearsed() {
    let folder = folder("gnptfiwtpwsir");
    written(&folder, "d.workflow.json", plain("d"));
    written(
        &folder,
        "a.scenario.json",
        completing("a", "d.workflow.json"),
    );

    let ran = tested(&[], &folder);

    assert_eq!(ran, Ok(Tested { passed: 1 }));
}

/// `test` takes each of several paths, and a scenario that two of them give once.
///
/// Scenario: two folders each hold a document and one scenario of it; `test` is given both folders, then the first's scenario by its file.
///
/// Expected behavior:
/// - it rehearsed two scenarios, each of which passed.
#[test]
fn several_paths_are_each_taken_and_a_scenario_that_two_give_once() {
    let folder = folder("spaetaastgo");
    let (one, two) = (folder.join("one"), folder.join("two"));
    for each in [&one, &two] {
        written(each, "d.workflow.json", plain("d"));
    }
    let scenario = written(&one, "a.scenario.json", completing("a", "d.workflow.json"));
    written(&two, "b.scenario.json", completing("b", "d.workflow.json"));

    let ran = tested(&[&one, &two, &scenario], &folder);

    assert_eq!(ran, Ok(Tested { passed: 2 }));
}

/// A folder that holds no scenario is refused as `no_file`, with the folder's path.
///
/// Scenario: a folder holds a document and no scenario; `test` is given the folder.
///
/// Expected behavior:
/// - it is refused as `no_file` of the folder's path.
#[test]
fn a_folder_that_holds_no_scenario_is_no_file_with_its_path() {
    let folder = folder("afthnsinfwip");
    written(&folder, "d.workflow.json", plain("d"));

    let ran = tested(&[&folder], &folder);

    let no_file = NoFile { path: at(&folder) };
    assert_eq!(refusal(ran), ProgramRefusal::NoFile(no_file));
}

/// A folder that holds no scenario, named as `.` or through a link, is refused as `no_file` with the folder's path as the system resolves it.
///
/// Scenario: a folder holds the folder `empty`, which holds nothing, and `linked`, a link to `empty`; `test` is given `.` from inside `empty`, then `linked` from the first folder.
///
/// Expected behavior:
/// - each is refused as `no_file` of `empty`'s path as the system resolves it, with no `.` and no link.
#[test]
fn a_folder_named_as_dot_or_through_a_link_is_no_file_as_the_system_resolves_it() {
    let folder = folder("afnadoatlinfatsri");
    let empty = folder.join("empty");
    std::fs::create_dir(&empty).unwrap();
    std::os::unix::fs::symlink(&empty, folder.join("linked")).unwrap();

    let dot = refusal(tested(&[Path::new(".")], &empty));
    let linked = refusal(tested(&[Path::new("linked")], &folder));

    let no_file = ProgramRefusal::NoFile(NoFile {
        path: at(&std::fs::canonicalize(&empty).unwrap()),
    });
    assert_eq!(dot, no_file.clone());
    assert_eq!(linked, no_file);
}

/// A folder that may be entered and not listed, named as `.` or through a link, is refused as `read_refused` with the folder's path as the system resolves it, and what the system said.
///
/// Scenario: a folder holds the folder `locked`, which its owner may search and not list, and `linked`, a link to `locked`; `test` is given `.` from inside `locked`, then `linked` from the first folder. The test needs a user whom the system holds to a folder's mode, and so not root: where `locked` can be listed all the same, it fails, and says so.
///
/// Expected behavior:
/// - each is refused as `read_refused` of `locked`'s path as the system resolves it, with no `.` and no link, and with what the system said.
#[test]
fn a_folder_that_may_be_entered_and_not_listed_is_read_refused_as_the_system_resolves_it() {
    let folder = folder("aftmbeanlirratsri");
    let locked = folder.join("locked");
    std::fs::create_dir(&locked).unwrap();
    std::os::unix::fs::symlink(&locked, folder.join("linked")).unwrap();
    let resolved = at(&std::fs::canonicalize(&locked).unwrap());
    std::fs::set_permissions(&locked, Permissions::from_mode(0o300)).unwrap();

    let listed = std::fs::read_dir(&locked).is_ok();
    let dot = refusal(tested(&[Path::new(".")], &locked));
    let linked = refusal(tested(&[Path::new("linked")], &folder));
    std::fs::set_permissions(&locked, Permissions::from_mode(0o700)).unwrap();

    assert!(
        !listed,
        "the test needs a user whom the system holds to a folder's mode, and so not root"
    );
    for refused in [dot, linked] {
        assert!(
            matches!(
                &refused,
                ProgramRefusal::ReadRefused(FileRefused { path, why }) if *path == resolved && !why.is_empty()
            ),
            "{refused:?}"
        );
    }
}

/// An empty path is refused as its word is read, by the rule that `test` shares with `check`, and any other path is taken as it is written.
///
/// Scenario: `test`'s argument `path` is judged of an empty word, then of `refunds`.
///
/// Expected behavior:
/// - the empty word is to be a path that is not empty;
/// - `refunds` is the text `refunds`.
#[test]
fn an_empty_path_is_refused_by_the_rule_that_test_shares() {
    let empty = Leaf::Test.judged("path", "");
    let refunds = Leaf::Test.judged("path", "refunds");

    assert_eq!(empty, Err(Expected("a path that is not empty".to_owned())));
    assert_eq!(refunds, Ok(Value::from("refunds")));
}
