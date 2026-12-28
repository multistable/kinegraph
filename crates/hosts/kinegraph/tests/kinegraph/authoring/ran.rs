// SPDX-License-Identifier: Apache-2.0
//! What the authoring tests share of running the built program: one invocation from a folder, with the variables that it is given alone, read as its one line, given as its words or as a line that the program gave, run as it is written; the wait, within a time, for a program that a test started; and a worker's program added to a project's file.

use std::ffi::OsString;
use std::path::Path;
use std::process::{Child, Command, Output};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use serde_json::Value;

/// Adds a worker whose program is `command` to the project file of the folder `refunds`, after its others.
pub(crate) fn add_worker(refunds: &Path, command: &Value) {
    let file = refunds.join("kinegraph.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, format!("{text}\n[[workers]]\ncommand = {command}\n")).unwrap();
}

/// Returns the line that the program prints for `words`, run from `at` with `variables` alone, and its exit, where it wrote one line and nothing on standard error.
pub(crate) fn ran(
    words: &[&str],
    at: &Path,
    variables: &[(OsString, OsString)],
) -> (Value, Option<i32>) {
    let ran = Command::new(env!("CARGO_BIN_EXE_kinegraph"))
        .args(words)
        .current_dir(at)
        .env_clear()
        .envs(variables.iter().cloned())
        .output()
        .unwrap();
    let (out, err) = (
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr),
    );
    assert_eq!(
        (out.lines().count(), err.as_ref()),
        (1, ""),
        "{words:?}: {out}"
    );
    (serde_json::from_str(&out).unwrap(), ran.status.code())
}

/// Returns the line that the program prints for `written`, a line that it gave, such as a next action, run as it is written by `/bin/sh` from `at`, with `variables` alone but `PATH`, which holds the program's own folder first, then `variables`' own; and its exit, where it wrote one line and nothing on standard error.
pub(crate) fn ran_as_written(
    written: &str,
    at: &Path,
    variables: &[(OsString, OsString)],
) -> (Value, Option<i32>) {
    let mut path = Path::new(env!("CARGO_BIN_EXE_kinegraph"))
        .parent()
        .unwrap()
        .as_os_str()
        .to_owned();
    for (_, value) in variables.iter().filter(|(name, _)| name == "PATH") {
        path.push(":");
        path.push(value);
    }
    let ran = Command::new("/bin/sh")
        .args(["-c", written])
        .current_dir(at)
        .env_clear()
        .envs(variables.iter().filter(|(name, _)| name != "PATH").cloned())
        .env("PATH", path)
        .output()
        .unwrap();
    let (out, err) = (
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr),
    );
    assert_eq!(
        (out.lines().count(), err.as_ref()),
        (1, ""),
        "{written}: {out}"
    );
    (serde_json::from_str(&out).unwrap(), ran.status.code())
}

/// Returns what `child`, which `what` names, wrote and how it ended, once it has ended within `limit`.
///
/// # Panics
///
/// Where it has not ended within `limit`: it is then killed, by its process id.
pub(crate) fn ended_within(child: Child, limit: Duration, what: &str) -> Output {
    let id = child.id().to_string();
    let (sent, received) = mpsc::channel();
    thread::spawn(move || {
        let _sent = sent.send(child.wait_with_output());
    });
    let Ok(ended) = received.recv_timeout(limit) else {
        let _killed = Command::new("/bin/kill").args(["-s", "KILL", &id]).status();
        panic!("{what} did not end within {limit:?}, and was killed");
    };
    ended.unwrap()
}
