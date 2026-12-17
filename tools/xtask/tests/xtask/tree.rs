// SPDX-License-Identifier: Apache-2.0
//! A small repository of a test's own, in which the built tool runs. Its checks run `says.sh`, which prints a file and ends as it is told, so that no test needs the tools themselves.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

/// Prints the file `$1` on the stream `$3`, and exits with `$2`.
const SAYS: &str = "cat \"$1\" >&\"$3\"\nexit \"$2\"\n";

/// A repository, by its root.
pub(crate) struct Tree(PathBuf);

/// What the tool said, and how it ended.
pub(crate) struct Said {
    /// Its exit, or none where a signal ended it.
    pub(crate) exit: Option<i32>,
    /// Its standard output.
    pub(crate) out: String,
    /// Its standard error.
    pub(crate) err: String,
}

impl Tree {
    /// Returns a new repository for the test `name`, with `members` in its `members.toml`.
    pub(crate) fn new(name: &str, members: &str) -> Self {
        let tree = Self(PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name));
        if tree.0.exists() {
            fs::remove_dir_all(&tree.0).unwrap();
        }
        fs::create_dir_all(&tree.0).unwrap();
        tree.write("members.toml", members);
        tree.write("says.sh", SAYS);
        tree
    }

    /// Writes a file. In its text, `{root}` stands for the repository's root.
    pub(crate) fn write(&self, name: &str, text: &str) {
        let text = text.replace("{root}", self.0.to_str().unwrap());
        fs::write(self.0.join(name), text).unwrap();
    }

    /// Returns what a file holds.
    pub(crate) fn read(&self, name: &str) -> String {
        fs::read_to_string(self.0.join(name)).unwrap()
    }

    /// Runs the tool here with the words of `line`.
    pub(crate) fn xtask(&self, line: &str) -> Said {
        let mut tool = Command::new(env!("CARGO_BIN_EXE_xtask"));
        let tool = tool.args(line.split_whitespace()).current_dir(&self.0);
        let ended = tool.output().unwrap();
        let [out, err] = [ended.stdout, ended.stderr].map(|text| String::from_utf8(text).unwrap());
        Said {
            exit: ended.status.code(),
            out,
            err,
        }
    }
}
