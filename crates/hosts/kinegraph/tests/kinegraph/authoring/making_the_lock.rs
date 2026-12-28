// SPDX-License-Identifier: Apache-2.0
//! `kinegraph dev` where its making of the lock file ends it: a worker's program that gives no manifests before `dev` begins, and a folder that is removed while a making runs, before `ready` and after it.
//!
//! A project here is [`project`]'s, with a worker's program of the test's own after `refunds_worker`. Each case reads the whole of `dev`'s standard error as its log, so that a line of anything else fails the case.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::developing::{Developing, Workers, placed, project};
use crate::running::{DEVELOPMENT, PATIENCE, within};

/// Returns the project `refunds` of the test `name`, whose second worker's program is `command`.
fn with_second(name: &str, command: &Value) -> PathBuf {
    let refunds = project(name, Workers::Refunds);
    let file = refunds.join("kinegraph.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, format!("{text}\n[[workers]]\ncommand = {command}\n")).unwrap();
    refunds
}

/// Returns the project `refunds` of the test `name`, whose second worker's program, asked for its manifests while the folder holds `hold.flag`, makes the mark `first.mark` beside the folder and waits for the word `go` there before it gives them; asked for them otherwise, it gives them at once; and run as a worker, it waits as long as a test.
fn holding(name: &str) -> (PathBuf, PathBuf, PathBuf) {
    let session = crate::shared::folder(name);
    let (mark, word) = (session.join("first.mark"), session.join("go"));
    let script = format!(
        "for word in \"$@\"; do last=$word; done\nif [ \"$last\" != --manifests ]; then exec /bin/sleep 600; fi\nif [ -e hold.flag ]; then\n  /usr/bin/touch {mark}\n  while [ ! -e {word} ]; do /bin/sleep 0.05; done\nfi\nprintf '{{\"lock\":1,\"kinds\":[]}}\\n'\n",
        mark = mark.display(),
        word = word.display()
    );
    let held = session.join("holding.sh");
    std::fs::write(&held, script).unwrap();
    let refunds = with_second(&format!("{name}-project"), &json!(["/bin/sh", held]));
    (refunds, mark, word)
}

/// Returns the one line that `dev`, run over `refunds` from the folder above it, writes before it ends, with what it wrote on standard error, read as its log, and its exit.
fn refused(refunds: &Path) -> (Value, Vec<(String, String)>, Option<i32>) {
    let words = [&["refunds"][..], &DEVELOPMENT].concat();
    let mut developing = Developing::start(refunds.parent().unwrap(), &words);
    let (lines, logged, exit) = developing.ended();
    assert_eq!(lines.len(), 1, "{lines:?}");
    (serde_json::from_str(&lines[0]).unwrap(), logged, exit)
}

/// A worker's program that gives no manifests in `dev`'s first making refuses `dev` as `kinds lock` would be refused: one line, `manifests_not_given`, and no event (project §5, §7).
///
/// Scenario: `dev` is run over a project whose second worker's program is not there; then over one whose second worker's program writes `giving up` on standard error and ends with status 3.
///
/// Expected behavior:
/// - the first writes one line, `manifests_not_given`, with the program's words, `--manifests` last, `not_started`, and neither `said` nor `said_count`;
/// - the second writes one line, `manifests_not_given`, with `ended`, status 3, `said` of `giving up` and `said_count` 1;
/// - each exits 6, and its standard error is its log alone.
#[test]
fn a_program_that_gives_no_manifests_before_dev_begins_refuses_it() {
    let missing = with_second("making-not-started", &json!(["/nowhere/no-such-program"]));
    let ending = ["/bin/sh", "-c", "echo giving up >&2; exit 3"];
    let ended = with_second("making-ended", &json!(ending));

    let (not_started, _, not_started_exit) = refused(&missing);
    let (gave_up, _, gave_up_exit) = refused(&ended);

    for line in [&not_started, &gave_up] {
        assert_eq!(
            (&line["ok"], &line["command"], &line["error"]["reason"]),
            (
                &json!(false),
                &json!("kinegraph dev"),
                &json!("manifests_not_given")
            ),
            "{line}"
        );
    }
    let details = &not_started["error"]["details"];
    assert_eq!(
        (
            &details["command"],
            &details["why"],
            details.get("said"),
            details.get("said_count")
        ),
        (
            &json!(["/nowhere/no-such-program", "--manifests"]),
            &json!("not_started"),
            None,
            None
        ),
        "{not_started}"
    );
    let details = &gave_up["error"]["details"];
    assert_eq!(
        (
            &details["command"],
            &details["why"],
            &details["status"],
            &details["said"],
            &details["said_count"]
        ),
        (
            &json!([ending[0], ending[1], ending[2], "--manifests"]),
            &json!("ended"),
            &json!(3),
            &json!(["giving up"]),
            &json!(1)
        ),
        "{gave_up}"
    );
    assert_eq!((not_started_exit, gave_up_exit), (Some(6), Some(6)));
}

/// A folder that is removed while `dev` makes its first lock file refuses `dev` as `no_file`, once the making has ended.
///
/// Scenario: a project's folder holds `hold.flag`, so that its second worker's program holds `dev`'s first making; once it has made its mark, the folder is removed, and then the program is given its word.
///
/// Expected behavior:
/// - `dev` writes one line, the refusal `no_file` of the folder as the system resolves it, and no event;
/// - it exits 3, and its standard error is its log alone.
#[test]
fn a_folder_removed_while_the_first_making_runs_refuses_dev_as_no_file() {
    let (refunds, mark, word) = holding("making-gone-first");
    std::fs::write(refunds.join("hold.flag"), "").unwrap();
    let words = [&["refunds"][..], &DEVELOPMENT].concat();
    let mut developing = Developing::start(refunds.parent().unwrap(), &words);

    assert!(within(PATIENCE, || mark.exists()));
    std::fs::remove_dir_all(&refunds).unwrap();
    std::fs::write(&word, "").unwrap();
    let (lines, _logged, exit) = developing.ended();

    assert_eq!(lines.len(), 1, "{lines:?}");
    let line: Value = serde_json::from_str(&lines[0]).unwrap();
    assert_eq!(
        (
            &line["ok"],
            &line["error"]["reason"],
            &line["error"]["details"]["path"]
        ),
        (
            &json!(false),
            &json!("no_file"),
            &json!(refunds.to_string_lossy())
        ),
        "{line}"
    );
    assert_eq!(exit, Some(3));
}

/// A folder that is removed while `dev` makes the lock file after a change ends `dev` as it ends when it is told to, once the making has ended, and its `end` holds `no_file` with the folder's path.
///
/// Scenario: once `dev` is ready over a project, `hold.flag` is added, so that its second worker's program holds the making of the pass; once it has made its mark, the folder is removed, and then the program is given its word.
///
/// Expected behavior:
/// - `dev`'s last event is `end`, which ended badly with `no_file` of the folder as the system resolves it;
/// - it exits 3, and its standard error is its log alone.
#[test]
fn a_folder_removed_while_a_making_runs_ends_dev_with_no_file() {
    let (refunds, mark, word) = holding("making-gone-after");

    let (mut developing, _ready) = Developing::ready(&refunds);
    placed(&refunds.join("hold.flag"), "");
    assert!(within(PATIENCE, || mark.exists()));
    std::fs::remove_dir_all(&refunds).unwrap();
    std::fs::write(&word, "").unwrap();
    let (rest, _logged, exit) = developing.ended();

    let end: Value = serde_json::from_str(rest.last().unwrap()).unwrap();
    assert_eq!(
        (&end["event"], &end["ok"], &end["error"]["reason"]),
        (&json!("end"), &json!(false), &json!("no_file")),
        "{end}"
    );
    assert_eq!(
        end["error"]["details"]["path"],
        json!(refunds.to_string_lossy())
    );
    assert_eq!(exit, Some(3));
}
