// SPDX-License-Identifier: Apache-2.0
//! What the tests of `init` share: the leaf run with its words' arguments in a start folder, and what stands in a folder after it.

use std::fs;
use std::path::{Path, PathBuf};

use kinegraph_cli_init::{Written, ran};
use output::ProgramRefusal;
use serde_json::{Map, Value};

/// Returns what `init` gives when it runs with `args`, a JSON object, started in `started`.
pub(crate) fn initialized(args: &Value, started: &Path) -> Result<Written, ProgramRefusal> {
    let args: Map<String, Value> = args.as_object().cloned().unwrap();
    let started = started.to_path_buf();
    ran(&args, &move || Some(started.clone()))
}

/// Returns the paths of every file and folder under `folder`, each from it, in the order of their texts.
pub(crate) fn standing(folder: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut left: Vec<PathBuf> = vec![folder.to_path_buf()];
    while let Some(next) = left.pop() {
        for entry in fs::read_dir(&next).unwrap() {
            let path = entry.unwrap().path();
            let from = path
                .strip_prefix(folder)
                .unwrap()
                .to_string_lossy()
                .into_owned();
            if fs::symlink_metadata(&path).unwrap().is_dir() {
                found.push(format!("{from}/"));
                left.push(path);
            } else {
                found.push(from);
            }
        }
    }
    found.sort();
    found
}
