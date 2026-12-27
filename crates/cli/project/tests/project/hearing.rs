// SPDX-License-Identifier: Apache-2.0
//! A worker's program, started with no shell in the project's folder, and heard: what it wrote on standard output whole, the last lines that it wrote on standard error, and how it ended.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Duration;

use kinegraph_cli_project::{Ended, Heard, Patience, Said, heard};

use crate::shared::folder;

/// The time that a test's programs share: a program that is right ends at once, so it bounds a hang and never a speed.
const PATIENT: Duration = Duration::from_secs(60);

/// Returns what `/bin/sh` gives, started in `folder` to run `script`, with `--manifests` after its words, which the script reads as `$1`.
fn shell(folder: &Path, script: &str) -> Heard {
    let command = ["/bin/sh", "-c", script, "sh"].map(str::to_owned);
    heard(folder, &command, &["--manifests"], &Patience::new(PATIENT))
}

/// Returns `words` as owned texts.
fn texts(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| (*word).to_owned()).collect()
}

/// A program that ends with the status 0 is heard whole: what it wrote on standard output, every byte, and on standard error its lines, beside how many; it runs in the project's folder, and the words that the leaf adds come after its own.
///
/// Scenario: `/bin/sh` runs a script that writes the folder in which it runs, a line feed, and the word after its own, `--manifests`, on standard output, then two lines on standard error, and ends.
///
/// Expected behavior:
/// - it ended with the status 0;
/// - its standard output is the project's folder as the system resolves it, a line feed and `--manifests`;
/// - it said its two lines, and 2.
#[test]
fn a_program_that_ends_is_heard_whole_from_the_project_s_folder() {
    let folder = folder("whole");

    let given = shell(
        &folder,
        "pwd -P; printf %s \"$1\"; echo one >&2; echo two >&2",
    );

    let expected = format!(
        "{}\n--manifests",
        fs::canonicalize(&folder).unwrap().display()
    );
    assert_eq!(
        given,
        Heard::Ended(Ended {
            succeeded: true,
            status: Some(0),
            out: expected.into_bytes(),
            said: Said {
                lines: texts(&["one", "two"]),
                count: 2,
            },
        })
    );
}

/// A program that ends with another status, or that a signal ends, has not succeeded, and says which.
///
/// Scenario: `/bin/sh` runs a script that ends with the status 3; then one that ends itself with `SIGKILL`.
///
/// Expected behavior:
/// - the first ended with the status 3, and not succeeded;
/// - the second ended with no status, and not succeeded.
#[test]
fn a_program_that_fails_says_its_status_or_none() {
    let folder = folder("fails");

    let failed = shell(&folder, "exit 3");
    let killed = shell(&folder, "kill -9 $$");

    let ended = |heard: Heard| match heard {
        Heard::Ended(ended) => (ended.succeeded, ended.status),
        Heard::NotStarted | Heard::TimeUp { said: _ } => panic!("{heard:?}"),
    };
    assert_eq!(ended(failed), (false, Some(3)));
    assert_eq!(ended(killed), (false, None));
}

/// A program that the system does not start is `NotStarted`; a first word that holds a separator and is not absolute is read from the project's folder.
///
/// Scenario: a program named `no-such-program-of-kinegraph` is started; then `./worker`, a script in the project's folder that the test starts from another folder, which writes `here`.
///
/// Expected behavior:
/// - the first is `NotStarted`;
/// - the second ended, having written `here`.
#[test]
fn a_program_is_found_as_the_system_finds_one_and_a_relative_path_from_the_folder() {
    let folder = folder("found");
    let worker = folder.join("worker");
    fs::write(&worker, "#!/bin/sh\nprintf here\n").unwrap();
    fs::set_permissions(&worker, fs::Permissions::from_mode(0o755)).unwrap();
    let patience = Patience::new(PATIENT);

    let missing = heard(
        &folder,
        &texts(&["no-such-program-of-kinegraph"]),
        &[],
        &patience,
    );
    let relative = heard(&folder, &texts(&["./worker"]), &[], &patience);

    assert_eq!(missing, Heard::NotStarted);
    let Heard::Ended(ended) = relative else {
        panic!("{relative:?}");
    };
    assert_eq!(ended.out, b"here");
}

/// A program's lines are each read as UTF-8 with U+FFFD for what is not, carried cut at 128 characters, the last written with no line feed among them, and the last of many kept within a refusal's bound beside the count of them all.
///
/// Scenario: `/bin/sh` writes on standard error a line of 300 characters, a line holding the byte 0xFF, an empty line and `last` with no line feed; then another writes 1,000 numbered lines of 100 characters.
///
/// Expected behavior:
/// - the first said four lines: the first 128 characters and `…`, `a�b`, the empty line and `last`;
/// - the second said 1,000, and keeps the last lines, in order, of which the last is the 1,000th, whose texts take no more than 4,096 bytes together, and the line before them would take more.
#[test]
fn a_program_s_lines_are_read_cut_and_the_last_kept() {
    let folder = folder("said");

    let few = shell(
        &folder,
        &format!("printf '%s\\na\\377b\\n\\nlast' {} >&2", "x".repeat(300)),
    );
    let many = shell(
        &folder,
        "i=1; while [ $i -le 1000 ]; do printf '%04d%096d\\n' $i 0 >&2; i=$((i+1)); done",
    );

    let said = |heard: Heard| match heard {
        Heard::Ended(ended) => ended.said,
        Heard::NotStarted | Heard::TimeUp { said: _ } => panic!("{heard:?}"),
    };
    let first = format!("{}…", "x".repeat(128));
    assert_eq!(
        said(few),
        Said {
            lines: vec![
                first,
                "a\u{fffd}b".to_owned(),
                String::new(),
                "last".to_owned()
            ],
            count: 4,
        }
    );
    let many = said(many);
    let bytes: usize = many.lines.iter().map(String::len).sum();
    assert_eq!(many.count, 1000);
    assert_eq!(
        many.lines.last().unwrap(),
        &format!("1000{}", "0".repeat(96))
    );
    assert!(bytes <= 4096 && bytes + 100 > 4096, "{bytes}");
}
