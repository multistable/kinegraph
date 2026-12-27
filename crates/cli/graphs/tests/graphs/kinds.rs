// SPDX-License-Identifier: Apache-2.0
//! What the tests of the leaves of `kinds` share: manifests and lock files written as texts, a project file whose workers' programs are the stand-in example, and each leaf run as the program runs it.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use kinegraph_cli_graphs::{Gave, Leaf, Listed};
use output::{LockedKinds, ProgramRefusal, ShownKind};
use serde_json::{Map, Value, json};

/// Returns the manifest of the effect `kind` at `version`, which says `description`, as a lock file lists it.
pub(crate) fn effect(kind: &str, version: &str, description: &str) -> String {
    format!(
        r#"{{"manifest":1,"kind":"{kind}","version":"{version}","shape":"effect","description":"{description}","config":{{"type":"object","properties":{{"order_id":{{"type":"string"}}}},"required":["order_id"],"additionalProperties":false}},"ports":{{"main":{{"schema":{{"type":"object"}}}}}}}}"#
    )
}

/// Returns the manifest of the process `kind` at `version`, which states no description that the check reads.
pub(crate) fn process(kind: &str, version: &str) -> String {
    format!(r#"{{"manifest":1,"kind":"{kind}","version":"{version}","shape":"process"}}"#)
}

/// Returns the lock file of `manifests`, in their order, as one line ended by a line feed, as a worker's program writes it.
pub(crate) fn lock(manifests: &[String]) -> String {
    format!("{{\"lock\":1,\"kinds\":[{}]}}\n", manifests.join(","))
}

/// Returns the lock file that `kinds lock` writes of `manifests`, which are in the order of kind and then of version: two spaces of indentation, and a line feed at its end.
pub(crate) fn written_lock(manifests: &[String]) -> String {
    let kinds: Vec<Value> = (manifests.iter())
        .map(|manifest| serde_json::from_str(manifest).unwrap())
        .collect();
    let mut text = serde_json::to_string_pretty(&json!({"lock": 1, "kinds": kinds})).unwrap();
    text.push('\n');
    text
}

/// Returns the path of the stand-in example, which `cargo test` builds in the folder of the build's profile, among the folders that hold this test's binary.
fn stand_in() -> PathBuf {
    let binary = std::env::current_exe().unwrap();
    let name = format!("stand_in{}", std::env::consts::EXE_SUFFIX);
    let built = (binary.ancestors().skip(1))
        .map(|folder| folder.join("examples").join(&name))
        .find(|built| built.is_file());
    built.unwrap_or_else(|| {
        panic!(
            "the stand-in is in no folder above {}: `cargo test -p kinegraph-cli-graphs` builds it, and a run narrowed to `--test graphs` does not",
            binary.display()
        )
    })
}

/// Returns the words of a worker's program that writes `text` on standard output and ends with status 0, the text kept in the file `name` of `folder`, and that makes the file `mark` where one is given.
pub(crate) fn printing(folder: &Path, name: &str, text: &str, mark: Option<&Path>) -> Vec<String> {
    let file = folder.join(name);
    fs::write(&file, text).unwrap();
    let mut words = vec![
        stand_in().to_string_lossy().into_owned(),
        "print".to_owned(),
        file.to_string_lossy().into_owned(),
    ];
    words.extend(mark.map(|mark| mark.to_string_lossy().into_owned()));
    words
}

/// Returns the words of a worker's program that writes `lines` on standard error and ends with `status`.
pub(crate) fn saying(status: u8, lines: &[&str]) -> Vec<String> {
    let mut words = vec![
        stand_in().to_string_lossy().into_owned(),
        "say".to_owned(),
        status.to_string(),
    ];
    words.extend(lines.iter().map(|line| (*line).to_owned()));
    words
}

/// Writes the project file of `folder`, whose workers' programs are started by `commands`, in their order.
pub(crate) fn project(folder: &Path, commands: &[Vec<String>]) {
    let mut text = "project = 1\n".to_owned();
    for command in commands {
        let words: Vec<String> = (command.iter())
            .map(|word| serde_json::to_string(word).unwrap())
            .collect();
        writeln!(text, "\n[[workers]]\ncommand = [{}]", words.join(", ")).unwrap();
    }
    fs::write(folder.join("kinegraph.toml"), text).unwrap();
}

/// Returns `args`, with `folder` as the folder where it is given.
fn with_folder(folder: Option<&Path>, mut args: Map<String, Value>) -> Map<String, Value> {
    if let Some(folder) = folder {
        args.insert(
            "folder".to_owned(),
            Value::from(folder.to_string_lossy().into_owned()),
        );
    }
    args
}

/// Returns what `kinds lock` gives of `folder`, with `--check` where `checking` holds it, started in `folder`.
pub(crate) fn locked(folder: &Path, checking: Checking) -> Result<LockedKinds, ProgramRefusal> {
    let mut args = Map::new();
    if matches!(checking, Checking::Check) {
        args.insert("check".to_owned(), Value::Bool(true));
    }
    let args = with_folder(Some(folder), args);
    match Leaf::KindsLock.ran(&args, &|| Some(folder.to_owned()))? {
        Gave::Locked(locked) => Ok(locked),
        other @ (Gave::Checked(_) | Gave::Listed(_) | Gave::Shown(_)) => {
            panic!("not what `kinds lock` gives: {other:?}")
        }
    }
}

/// Whether `kinds lock` is given `--check`.
#[derive(Clone, Copy)]
pub(crate) enum Checking {
    /// It is not: it writes the lock file where it is stale.
    Write,
    /// It is: it writes nothing.
    Check,
}

/// Returns what `kinds list` gives of `folder` with the options `args`, started in `started`.
pub(crate) fn listed(
    folder: Option<&Path>,
    args: &Value,
    started: &Path,
) -> Result<Listed, ProgramRefusal> {
    let args = with_folder(folder, args.as_object().cloned().unwrap());
    match Leaf::KindsList.ran(&args, &|| Some(started.to_owned()))? {
        Gave::Listed(listed) => Ok(listed),
        other @ (Gave::Checked(_) | Gave::Locked(_) | Gave::Shown(_)) => {
            panic!("not what `kinds list` gives: {other:?}")
        }
    }
}

/// Returns what `kinds show` gives of `kind` in `folder`.
pub(crate) fn shown(kind: &str, folder: &Path) -> Result<ShownKind, ProgramRefusal> {
    let args = with_folder(
        Some(folder),
        Map::from_iter([("kind".to_owned(), Value::from(kind))]),
    );
    match Leaf::KindsShow.ran(&args, &|| Some(folder.to_owned()))? {
        Gave::Shown(shown) => Ok(shown),
        other @ (Gave::Checked(_) | Gave::Locked(_) | Gave::Listed(_)) => {
            panic!("not what `kinds show` gives: {other:?}")
        }
    }
}

/// Returns `path` as the system resolves it, as a refusal or a result holds it.
pub(crate) fn resolved(path: &Path) -> String {
    cli_runtime::cut_path(&fs::canonicalize(path).unwrap())
}
