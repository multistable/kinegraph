// SPDX-License-Identifier: Apache-2.0
//! A folder of a test's own, laid out as `conformance/` is, over which the built program runs.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

/// A case of an invented question, in the recorded form: its id is the one that its question gives.
pub(crate) const ADDS: &str = r#"{"id":"3/add/1519e2f276","call":"add","in":{"left":1,"right":2.5},"out":{"returned":3.5},"types":{},"moves":{},"test":{"name":"test_adds_two_numbers","summary":"Two numbers add up.","scenario":"One and two and a half are added.","expected":"Three and a half."}}"#;

/// A case whose engine refused, with the refusal's wording beside it.
pub(crate) const REFUSES: &str = r#"{"id":"3/add/0d6f0be849","call":"add","in":{"left":1,"right":"two"},"out":{"refused":{"error":"NoSum"},"note":"no sum of a number and a text"},"types":{},"moves":{},"test":{"name":"test_adds_two_numbers","summary":"Two numbers add up.","scenario":"One and two and a half are added.","expected":"Three and a half."}}"#;

/// A folder, by its path.
pub(crate) struct Folder(PathBuf);

/// What the program said, and how it ended.
pub(crate) struct Said {
    /// Its exit, or none where a signal ended it.
    pub(crate) exit: Option<i32>,
    /// Its standard output: the findings.
    pub(crate) out: String,
    /// Its standard error.
    pub(crate) err: String,
}

impl Folder {
    /// Returns a new folder for the test `name`, which holds the three lists, empty, and no vector file.
    pub(crate) fn new(name: &str) -> Self {
        let folder = Self(PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name));
        if folder.0.exists() {
            fs::remove_dir_all(&folder.0).unwrap();
        }
        fs::create_dir_all(&folder.0).unwrap();
        for list in ["passed.txt", "differences.toml", "closed.toml"] {
            folder.write(list, "");
        }
        folder
    }

    /// Writes a file, with the folders that it needs.
    pub(crate) fn write(&self, name: &str, text: &str) {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// Takes a file away.
    pub(crate) fn remove(&self, name: &str) {
        fs::remove_file(self.0.join(name)).unwrap();
    }

    /// Returns the path of a file of the folder, as the program names it.
    pub(crate) fn path(&self, name: &str) -> String {
        self.0.join(name).to_string_lossy().into_owned()
    }

    /// Runs `replay check` over the folder.
    pub(crate) fn check(&self) -> Said {
        run(&["check", &self.0.to_string_lossy()])
    }
}

/// Runs the built program with `words`.
pub(crate) fn run(words: &[&str]) -> Said {
    let output = Command::new(env!("CARGO_BIN_EXE_replay"))
        .args(words)
        .output()
        .unwrap();
    Said {
        exit: output.status.code(),
        out: String::from_utf8(output.stdout).unwrap(),
        err: String::from_utf8(output.stderr).unwrap(),
    }
}

impl Said {
    /// Returns each finding that the program printed, as its rule, its file and line, and its message, its escapes read.
    pub(crate) fn findings(&self) -> Vec<(String, String, String)> {
        self.out
            .lines()
            .map(|line| {
                let (properties, message) = line
                    .strip_prefix("::error ")
                    .unwrap()
                    .split_once("::")
                    .unwrap();
                let property = |name: &str| {
                    let value = properties
                        .split(',')
                        .find_map(|each| each.strip_prefix(name))
                        .unwrap();
                    value
                        .replace("%3A", ":")
                        .replace("%2C", ",")
                        .replace("%25", "%")
                };
                let place = format!("{}:{}", property("file="), property("line="));
                (
                    property("title="),
                    place,
                    message.replace("%0A", "\n").replace("%25", "%"),
                )
            })
            .collect()
    }
}
