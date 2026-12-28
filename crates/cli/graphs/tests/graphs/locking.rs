// SPDX-License-Identifier: Apache-2.0
//! `kinds lock`: the lock file written from what the workers' programs give, once; with `--check`, judged and never written; and its refusals, in project §4's order.

use std::fs;
use std::time::Duration;

use kinegraph_cli_graphs::Leaf;
use output::{
    FileRefused, InvalidArgument, LeafTimedOut, LockStale, LockedKinds, ManifestsNotGiven, NoFile,
    NotGivenWhy, ProgramRefusal,
};
use serde_json::{Map, Value};

use crate::kinds::{
    Checking, effect, lock, locked, printing, process, project, resolved, saying, written_lock,
};
use crate::shared::folder;

/// Returns the refusal of `manifests_not_given` that `refused` is, or panics where it is another.
fn not_given(refused: ProgramRefusal) -> ManifestsNotGiven {
    let ProgramRefusal::ManifestsNotGiven(given) = refused else {
        panic!("not manifests_not_given: {refused:?}");
    };
    *given
}

/// The lock file is written from what the workers' programs give, by kind and then by version, a kind and version that two give with one digest once; a second invocation writes nothing, and `--check` then passes.
///
/// Scenario: a project names two programs: the first gives `shop.refund@1` and `shop.flow@2`, the second `shop.flow@10` and `shop.refund@1` again, alike; `kinds lock` runs, then runs again, then runs with `--check`.
///
/// Expected behavior:
/// - the first writes the lock file, holding `shop.flow@10`, `shop.flow@2` and `shop.refund@1` in that order, with two spaces of indentation and a line feed at its end, and gives its path, the count 3 and `written` true;
/// - the second and the third give the count 3 and `written` false, and the file is as the first wrote it.
#[test]
fn the_lock_file_is_written_from_the_programs_once() {
    let folder = folder("written");
    let refund = effect("shop.refund", "1", "Refund an order.");
    let (flow, tenth) = (process("shop.flow", "2"), process("shop.flow", "10"));
    let first = printing(
        &folder,
        "first.json",
        &lock(&[refund.clone(), flow.clone()]),
        None,
    );
    let second = printing(
        &folder,
        "second.json",
        &lock(&[tenth.clone(), refund.clone()]),
        None,
    );
    project(&folder, &[first, second]);

    let wrote = locked(&folder, Checking::Write);
    let text = fs::read_to_string(folder.join("kinds.lock.json")).unwrap();
    let again = locked(&folder, Checking::Write);
    let checked = locked(&folder, Checking::Check);

    let path = resolved(&folder.join("kinds.lock.json"));
    let result = |written: bool| LockedKinds {
        path: path.clone(),
        count: 3,
        written,
    };
    assert_eq!(wrote, Ok(result(true)));
    assert_eq!(text, written_lock(&[tenth, flow, refund]));
    assert_eq!((again, checked), (Ok(result(false)), Ok(result(false))));
    assert_eq!(
        fs::read_to_string(folder.join("kinds.lock.json")).unwrap(),
        text
    );
}

/// With `--check` the leaf writes nothing, and is refused as `lock_stale` where the lock file is not what the programs give: by kind, version and digest, each list by kind and then by version, beside its count; a lock file that cannot be read as one is as none.
///
/// Scenario: a project's one program gives `shop.a@1`, `shop.b@1` and `shop.c@1`; its lock file holds `shop.b@1` with another description, `shop.c@1` as given and `shop.d@1`, written in another order and with other spaces; `kinds lock --check` runs; then the lock file is no JSON, and it runs again.
///
/// Expected behavior:
/// - the first is `lock_stale` of the lock file's path, with `shop.a@1` added, `shop.b@1` changed and `shop.d@1` removed, each count 1, and the file is unchanged;
/// - the second is `lock_stale` with all three added, and the file is still no JSON.
#[test]
fn check_says_how_a_stale_lock_file_differs_and_writes_nothing() {
    let folder = folder("stale");
    let kind = |name: &str, said: &str| effect(name, "1", said);
    let given = [
        kind("shop.a", "A."),
        kind("shop.b", "B."),
        kind("shop.c", "C."),
    ];
    project(
        &folder,
        &[printing(&folder, "given.json", &lock(&given), None)],
    );
    let kept = format!(
        "{{ \"kinds\": [{}, {}, {}], \"lock\": 1 }}",
        kind("shop.d", "D."),
        kind("shop.c", "C."),
        kind("shop.b", "Bee."),
    );
    let path = folder.join("kinds.lock.json");
    fs::write(&path, &kept).unwrap();

    let stale = locked(&folder, Checking::Check);
    let unchanged = fs::read_to_string(&path).unwrap();
    fs::write(&path, "{").unwrap();
    let unread = locked(&folder, Checking::Check);

    let names = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect();
    let refusal = |added: Vec<String>, changed: Vec<String>, removed: Vec<String>| {
        let count = |list: &Vec<String>| u32::try_from(list.len()).unwrap();
        ProgramRefusal::LockStale(Box::new(LockStale {
            path: resolved(&path),
            added_count: count(&added),
            changed_count: count(&changed),
            removed_count: count(&removed),
            added,
            changed,
            removed,
        }))
    };
    let expected = refusal(
        names(&["shop.a@1"]),
        names(&["shop.b@1"]),
        names(&["shop.d@1"]),
    );
    assert_eq!(stale, Err(expected));
    assert_eq!(unchanged, kept);
    let all = names(&["shop.a@1", "shop.b@1", "shop.c@1"]);
    assert_eq!(unread, Err(refusal(all, Vec::new(), Vec::new())));
    assert_eq!(fs::read_to_string(&path).unwrap(), "{");
}

/// A project of no workers and no lock file is stale with three empty lists, whose fix says what the three empty mean, and without `--check` its lock file is written with no manifest.
///
/// Scenario: a project file names no worker, and the folder holds no lock file; `kinds lock --check` runs, then `kinds lock`.
///
/// Expected behavior:
/// - the first is `lock_stale` with three empty lists and three counts of 0, and its fix says that the three empty mean that the folder holds no lock file that can be read as one;
/// - the second writes a lock file of no manifest, and gives the count 0 and `written` true.
#[test]
fn a_project_of_no_kinds_writes_a_lock_file_of_none() {
    let folder = folder("none");
    project(&folder, &[]);

    let stale = locked(&folder, Checking::Check);
    let wrote = locked(&folder, Checking::Write);

    let path = resolved(&folder) + "/kinds.lock.json";
    let fix = stale.as_ref().err().map(|refusal| refusal.reason().fix());
    let Err(ProgramRefusal::LockStale(stale)) = stale else {
        panic!("{stale:?}");
    };
    assert_eq!(
        fix,
        Some(
            "Write the lock file by giving the same invocation without `--check`: `added`, `changed` and `removed` say how it differs, and, where the three are empty, the folder holds no lock file that can be read as one."
        )
    );
    let counts = (stale.added_count, stale.changed_count, stale.removed_count);
    assert_eq!(
        (
            stale.added.len(),
            stale.changed.len(),
            stale.removed.len(),
            counts
        ),
        (0, 0, 0, (0, 0, 0))
    );
    assert_eq!(
        wrote,
        Ok(LockedKinds {
            path,
            count: 0,
            written: true
        })
    );
    assert_eq!(
        fs::read_to_string(folder.join("kinds.lock.json")).unwrap(),
        written_lock(&[])
    );
}

/// A program that gives no lock file refuses the leaf as `manifests_not_given`, with the words that started it, `--manifests` last, why, and the last lines that it wrote on standard error; no program after it is started.
///
/// Scenario: projects whose first program is each of: one that is not there; one that says two lines and ends with status 3; one that writes two lines on standard output; one that writes a lock file with no line feed; one whose lock file the check refuses, a kind with no namespace; and one that gives `shop.a@1` before a second that gives it with another digest. Each but the last is followed by a program that would mark that it ran.
///
/// Expected behavior:
/// - the first is `not_started`, with neither `said` nor `said_count`;
/// - the second is `ended` with status 3, its two lines and the count 2;
/// - the third, fourth and fifth are `not_a_lock`;
/// - the last is `differs`, of `shop.a@1`, with the second program's words;
/// - each holds the program's words with `--manifests` last, and no mark was made.
#[test]
fn a_program_that_gives_no_lock_file_refuses_the_leaf_and_stops_it() {
    let folder = folder("notgiven");
    let mark = folder.join("ran");
    let marking = printing(&folder, "after.json", &lock(&[]), Some(&mark));
    let a = effect("shop.a", "1", "A.");
    let firsts = [
        vec!["/nowhere/no-such-program".to_owned()],
        saying(3, &["no such kind", "giving up"]),
        printing(
            &folder,
            "two.json",
            &format!("{}{}", lock(&[]), lock(&[])),
            None,
        ),
        printing(&folder, "open.json", lock(&[]).trim_end(), None),
        printing(
            &folder,
            "bare.json",
            &lock(&[effect("refund", "1", "R.")]),
            None,
        ),
    ];
    let whys = |first: &Vec<String>| {
        project(&folder, &[first.clone(), marking.clone()]);
        not_given(locked(&folder, Checking::Write).unwrap_err())
    };
    let given: Vec<ManifestsNotGiven> = firsts.iter().map(whys).collect();
    let other = printing(
        &folder,
        "other.json",
        &lock(&[effect("shop.a", "1", "Other.")]),
        None,
    );
    project(
        &folder,
        &[
            printing(&folder, "a.json", &lock(&[a]), None),
            other.clone(),
        ],
    );
    let differs = not_given(locked(&folder, Checking::Write).unwrap_err());

    let with = |words: &[String]| [words, &["--manifests".to_owned()]].concat();
    assert_eq!(
        (&given[0].why, &given[0].said, given[0].said_count),
        (&NotGivenWhy::NotStarted, &None, None)
    );
    assert_eq!(given[1].why, NotGivenWhy::Ended { status: Some(3) });
    assert_eq!(
        (given[1].said.clone(), given[1].said_count),
        (
            Some(vec!["no such kind".to_owned(), "giving up".to_owned()]),
            Some(2)
        )
    );
    for refused in &given[2..] {
        assert_eq!(refused.why, NotGivenWhy::NotALock, "{refused:?}");
    }
    for (refused, first) in given.iter().zip(&firsts) {
        assert_eq!(refused.command, with(first));
    }
    let kind = graphs::KindAndVersion::written("shop.a@1").unwrap();
    assert_eq!(
        (differs.why, differs.command),
        (NotGivenWhy::Differs { kind }, with(&other))
    );
    assert!(!mark.exists());
}

/// The words of a program that `manifests_not_given` holds are carried as a line carries a list among an invocation's arguments: the first that fit, then `…`.
///
/// Scenario: a project's program is started by a name that is not there and 30 words of 100 characters.
///
/// Expected behavior:
/// - `command` holds the name and the first words, fewer than all, then the item `…`, and no text in it is longer than 129 characters.
#[test]
fn the_words_of_a_program_are_carried_as_a_list_is() {
    let folder = folder("carried");
    let mut words = vec!["/nowhere/no-such-program".to_owned()];
    words.extend((0..30).map(|number| format!("{number:02}{}", "w".repeat(98))));
    project(&folder, &[words.clone()]);

    let refused = not_given(locked(&folder, Checking::Write).unwrap_err());

    let kept = refused.command.len() - 1;
    assert!(kept < words.len() && kept > 1, "{kept}");
    assert_eq!(refused.command[..kept], words[..kept]);
    assert_eq!(refused.command.last().map(String::as_str), Some("…"));
}

/// The leaf's folder and project file are judged before any program is started, and a lock file that cannot be written is `write_refused`.
///
/// Scenario: `kinds lock` is given a folder that is not there; a file; a folder with no project file; a folder whose project file names a key that project §2 does not state, beside a program that would mark that it ran; and a folder whose `kinds.lock.json` is a folder.
///
/// Expected behavior:
/// - the first is `no_file`, with the folder's path; the second `invalid_argument` of `folder`, which is to be a folder; the third `no_file`, with the path at which the project file would stand;
/// - the fourth is `project_refused`, and no mark was made;
/// - the fifth is `write_refused`, with the lock file's path.
#[test]
fn the_folder_and_the_project_file_are_judged_first_and_a_refused_write_is_said() {
    let root = folder("judged");
    let gone = root.join("gone");
    let file = root.join("file");
    fs::write(&file, "").unwrap();
    let empty = root.join("empty");
    let unread = root.join("unread");
    let unwritten = root.join("unwritten");
    for made in [&empty, &unread, &unwritten] {
        fs::create_dir(made).unwrap();
    }
    let mark = root.join("ran");
    project(
        &unread,
        &[printing(&root, "marking.json", &lock(&[]), Some(&mark))],
    );
    let text = fs::read_to_string(unread.join("kinegraph.toml")).unwrap();
    fs::write(
        unread.join("kinegraph.toml"),
        format!("{text}name = \"x\"\n"),
    )
    .unwrap();
    project(&unwritten, &[]);
    fs::create_dir(unwritten.join("kinds.lock.json")).unwrap();

    let ran = |folder: &std::path::Path| locked(folder, Checking::Write).unwrap_err();

    assert_eq!(
        ran(&gone),
        ProgramRefusal::NoFile(NoFile {
            path: cli_runtime::cut_path(&gone)
        })
    );
    assert_eq!(
        ran(&file),
        ProgramRefusal::InvalidArgument(InvalidArgument {
            argument: "folder".to_owned(),
            expected: "a folder".to_owned(),
            valid: None,
        })
    );
    let at = resolved(&empty) + "/kinegraph.toml";
    assert_eq!(ran(&empty), ProgramRefusal::NoFile(NoFile { path: at }));
    assert!(matches!(ran(&unread), ProgramRefusal::ProjectRefused(_)));
    assert!(!mark.exists());
    let ProgramRefusal::WriteRefused(FileRefused { path, why: _ }) = ran(&unwritten) else {
        panic!("not write_refused");
    };
    assert_eq!(path, resolved(&unwritten.join("kinds.lock.json")));
}

/// A program that writes on standard output more than a body of `deploy` may hold, 16,777,216 bytes, gave no lock file, even where what it wrote reads as one.
///
/// Scenario: a project's one program writes a lock file of `shop.a@1` as one line, spaced out after its first comma so that the line with its line feed is 16,777,217 bytes; `kinds lock` runs.
///
/// Expected behavior:
/// - the leaf is refused as `manifests_not_given` with `not_a_lock`;
/// - no lock file is written.
#[test]
fn a_program_that_writes_past_a_deployment_s_body_gives_no_lock_file() {
    let folder = folder("past");
    let line = lock(&[effect("shop.a", "1", "A.")]);
    let spaces = " ".repeat(16_777_217 - line.len());
    let text = line.replacen(',', &format!(",{spaces}"), 1);
    project(&folder, &[printing(&folder, "long.json", &text, None)]);

    let refused = not_given(locked(&folder, Checking::Write).unwrap_err());

    assert_eq!(refused.why, NotGivenWhy::NotALock);
    assert!(!folder.join("kinds.lock.json").exists());
}

/// A program that writes on standard output exactly as many bytes as a body of `deploy` may hold, 16,777,216, gives its lock file.
///
/// Scenario: a project's one program writes a lock file of `shop.a@1` as one line, spaced out after its first comma so that the line with its line feed is 16,777,216 bytes; `kinds lock` runs.
///
/// Expected behavior:
/// - it gives the lock file's path, the count 1 and `written` true;
/// - the project's lock file holds `shop.a@1`.
#[test]
fn a_program_that_writes_a_deployment_s_body_exactly_gives_its_lock_file() {
    let folder = folder("atbound");
    let manifest = effect("shop.a", "1", "A.");
    let line = lock(std::slice::from_ref(&manifest));
    let spaces = " ".repeat(16_777_216 - line.len());
    let text = line.replacen(',', &format!(",{spaces}"), 1);
    project(&folder, &[printing(&folder, "long.json", &text, None)]);

    let wrote = locked(&folder, Checking::Write);

    assert_eq!(
        wrote,
        Ok(LockedKinds {
            path: resolved(&folder) + "/kinds.lock.json",
            count: 1,
            written: true,
        })
    );
    assert_eq!(
        fs::read_to_string(folder.join("kinds.lock.json")).unwrap(),
        written_lock(&[manifest])
    );
}

/// A project file with a key far longer than a line may carry is refused as `project_refused` on one line within a refusal's bound.
///
/// Scenario: a project file writes a key of 5,000 characters beside `project = 1`; `kinds lock` runs, and the program's line of its refusal is made.
///
/// Expected behavior:
/// - the leaf is refused as `project_refused`;
/// - its line is made, one line of no more than 4,096 bytes.
#[test]
fn a_long_key_of_the_project_file_is_refused_on_one_line() {
    let folder = folder("longkey");
    project(&folder, &[]);
    let file = folder.join("kinegraph.toml");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, format!("{text}{} = 1\n", "k".repeat(5_000))).unwrap();

    let refused = locked(&folder, Checking::Write).unwrap_err();

    assert!(
        matches!(refused, ProgramRefusal::ProjectRefused(_)),
        "{refused:?}"
    );
    let args = Map::from_iter([(
        "folder".to_owned(),
        Value::from(folder.to_string_lossy().into_owned()),
    )]);
    let leaf = Leaf::KindsLock.description().unwrap();
    let line = cli_runtime::refusal_line(&leaf, &args, &refused).unwrap();
    let text = line.text().unwrap();
    assert!(
        text.len() <= 4096 && text.lines().count() == 1,
        "{}",
        text.len()
    );
}

/// A program that has not ended when the leaf's time is up refuses the leaf as `leaf_timed_out`, with the time that the leaf was given.
///
/// Scenario: a project's one program is `/bin/sh` waiting 30 seconds; `kinds lock` runs within a time of one second.
///
/// Expected behavior:
/// - it is refused as `leaf_timed_out`, with `timeout_seconds` 1;
/// - no lock file is written.
#[test]
fn a_program_past_the_time_refuses_the_leaf_as_timed_out() {
    let folder = folder("timedout");
    let waiting = ["/bin/sh", "-c", "exec sleep 30"].map(str::to_owned);
    project(&folder, &[waiting.to_vec()]);
    let args = Map::from_iter([(
        "folder".to_owned(),
        Value::from(folder.to_string_lossy().into_owned()),
    )]);

    let refused = kinegraph_cli_graphs::locked(&args, &|| None, Duration::from_secs(1));

    assert_eq!(
        refused,
        Err(ProgramRefusal::LeafTimedOut(LeafTimedOut {
            timeout_seconds: 1
        }))
    );
    assert!(!folder.join("kinds.lock.json").exists());
}

/// `lock_stale` holds each kind whole with its version, however long, since a kind is no text that the caller gave.
///
/// Scenario: a project's one program gives a kind whose name after its namespace is 128 characters, so that with its version it is 135; the folder holds no lock file; `kinds lock --check` runs.
///
/// Expected behavior:
/// - it is `lock_stale`, with that kind whole in `added`, and `added_count` 1.
#[test]
fn a_long_kind_stands_whole_in_lock_stale() {
    let folder = folder("longkind");
    let name = format!("shop.{}", "r".repeat(128));
    project(
        &folder,
        &[printing(
            &folder,
            "long.json",
            &lock(&[effect(&name, "1", "Long.")]),
            None,
        )],
    );

    let stale = locked(&folder, Checking::Check);

    let Err(ProgramRefusal::LockStale(stale)) = stale else {
        panic!("not lock_stale: {stale:?}");
    };
    assert_eq!(
        (&stale.added, stale.added_count),
        (&vec![format!("{name}@1")], 1)
    );
}
