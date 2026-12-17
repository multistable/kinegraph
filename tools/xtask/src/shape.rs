// SPDX-License-Identifier: Apache-2.0
//! The two things of the tree's shape that no other tool holds: how many files of code a folder holds, and that each crate takes the workspace's lints. A fault is a line `[ERROR] <path>: <what>`, the form that `members.toml` calls `cases`.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::io::{self, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use crate::UNJUDGED;

/// What the name of a file of code ends with.
const CODE: [&str; 4] = ["py", "rs", "ts", "tsx"];

/// Prints each fault among the files of `folders`, which are read from the folder that this runs in, and returns the exit: 1 for any, and 2 where git cannot list the files. With `most`, a fault is a folder that holds more files of code. With none, it is a crate whose manifest does not take the workspace's lints.
pub(crate) fn run(most: Option<usize>, folders: &[String], out: &mut impl Write) -> io::Result<u8> {
    // The words are git's, so `:!<folder>` leaves a folder out. What git ignores is no file of the repository's.
    let list = "ls-files -z --cached --others --exclude-standard --".split(' ');
    let mut git = Command::new("git");
    let git = git.args(list).args(folders).stderr(Stdio::inherit());
    let git = git.output()?;
    if !git.status.success() {
        return Ok(UNJUDGED);
    }
    let listed = String::from_utf8_lossy(&git.stdout);
    let files = listed.split('\0').map(Path::new);
    let faults = match most {
        Some(most) => crowded(files, most),
        None => files.filter_map(loose).collect(),
    };
    for fault in &faults {
        writeln!(out, "[ERROR] {fault}")?;
    }
    Ok(u8::from(!faults.is_empty()))
}

/// Returns each folder that holds more than `most` of `files` that are code.
fn crowded<'a>(files: impl Iterator<Item = &'a Path>, most: usize) -> Vec<String> {
    let mut held: BTreeMap<&Path, usize> = BTreeMap::new();
    for file in files {
        let ends = file.extension().and_then(OsStr::to_str);
        if let (Some(ends), Some(folder)) = (ends, file.parent())
            && CODE.contains(&ends)
        {
            *held.entry(folder).or_default() += 1;
        }
    }
    let over = held.iter().filter(|(_, files)| **files > most);
    let fault = |(folder, files): (&&Path, &usize)| {
        let folder = folder.display();
        format!("{folder}: the folder holds {files} files of code, and may hold {most}")
    };
    over.map(fault).collect()
}

/// Returns the fault of `file` where it is the manifest of a crate that does not take the workspace's lints.
fn loose(file: &Path) -> Option<String> {
    let manifest = file.ends_with("Cargo.toml").then_some(file)?;
    let manifest = std::fs::read_to_string(manifest).ok()?;
    let manifest: toml::Table = manifest.parse().ok()?;
    let taken = manifest.get("lints").and_then(|all| all.get("workspace"));
    let loose = manifest.contains_key("package") && taken != Some(&toml::Value::Boolean(true));
    let fault = format!("{}: the crate takes no lints", file.display());
    loose.then_some(fault)
}
