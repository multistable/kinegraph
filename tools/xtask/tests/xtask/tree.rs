// SPDX-License-Identifier: Apache-2.0
//! A small repository of a test's own, in which the built tool runs. Its checks run `says.sh`, which prints a file and ends as it is told, so that no test needs the tools themselves.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Prints the file `$1` on the stream `$3`, and exits with `$2`.
const SAYS: &str = "cat \"$1\" >&\"$3\"\nexit \"$2\"\n";

/// Returns the root of this checkout, the repository whose tool the tests build.
pub(crate) fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Returns what the file at `path`, from the root of this checkout, holds.
pub(crate) fn read(path: &str) -> String {
    fs::read_to_string(repository().join(path)).unwrap()
}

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
        fs::create_dir_all(tree.0.join("tools/xtask")).unwrap();
        tree.write("members.toml", members);
        tree.write("tools/xtask/tools.toml", "");
        tree.write("says.sh", SAYS);
        tree
    }

    /// Returns a repository that holds each file of this one, as it stands, and a link to this one's pinned tools. What git ignores stays there from an earlier run, such as the packages, whose programs a Mac reads whole before it first runs them.
    pub(crate) fn copy(name: &str) -> Self {
        let tree = Self(PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name));
        fs::create_dir_all(&tree.0).unwrap();
        tree.run("git init --quiet");
        // What a test staged would be kept, though this repository holds it no more.
        tree.run("git read-tree --empty");
        tree.run("git clean --quiet --force -d");
        let here = repository();
        let listed = Command::new("git")
            .args(["ls-files", "--cached", "--others", "--exclude-standard"])
            .current_dir(&here)
            .output()
            .unwrap();
        let listed = String::from_utf8(listed.stdout).unwrap();
        // Git still lists a file that is deleted and not committed.
        for file in listed.lines().filter(|file| here.join(file).is_file()) {
            let to = tree.0.join(file);
            fs::create_dir_all(to.parent().unwrap()).unwrap();
            fs::copy(here.join(file), to).unwrap();
        }
        let tools = tree.0.join("target/tools");
        // A link that an earlier copy made may lead into a checkout that is gone.
        if !tools.exists() {
            if tools.is_symlink() {
                fs::remove_file(&tools).unwrap();
            }
            fs::create_dir_all(tree.0.join("target")).unwrap();
            std::os::unix::fs::symlink(here.join("target/tools"), tools).unwrap();
        }
        tree
    }

    /// Writes a file, with the folders that it needs. In its text, `{root}` stands for the repository's root.
    pub(crate) fn write(&self, name: &str, text: &str) {
        let text = text.replace("{root}", self.0.to_str().unwrap());
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// Returns what a file holds.
    pub(crate) fn read(&self, name: &str) -> String {
        fs::read_to_string(self.0.join(name)).unwrap()
    }

    /// Puts this checkout's pinned `tool` in the root, where `run` finds it before any other.
    pub(crate) fn pinned(&self, tool: &str) {
        let tools = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/tools/bin");
        self.run(&format!("ln -s {tools}/{tool} {tool}"));
    }

    /// Runs the tool here with the words of `line`.
    pub(crate) fn xtask(&self, line: &str) -> Said {
        self.run(&format!("{} {line}", env!("CARGO_BIN_EXE_xtask")))
    }

    /// Runs the words of `line` here. Programs that stand in the repository's root are found before any other, and git reads no settings but the repository's and those of the file `global`.
    pub(crate) fn run(&self, line: &str) -> Said {
        let mut words = line.split_whitespace();
        let path = format!("{}:{}", self.0.display(), std::env::var("PATH").unwrap());
        let ended = Command::new(words.next().unwrap())
            .args(words)
            .current_dir(&self.0)
            .env("PATH", path)
            .env("GIT_CEILING_DIRECTORIES", env!("CARGO_TARGET_TMPDIR"))
            .env("GIT_CONFIG_GLOBAL", self.0.join("global"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .envs([
                ("GIT_AUTHOR_NAME", "a"),
                ("GIT_AUTHOR_EMAIL", "a@example.com"),
            ])
            .envs([
                ("GIT_COMMITTER_NAME", "a"),
                ("GIT_COMMITTER_EMAIL", "a@example.com"),
            ])
            .output()
            .unwrap();
        let [out, err] = [ended.stdout, ended.stderr].map(|text| String::from_utf8(text).unwrap());
        Said {
            exit: ended.status.code(),
            out,
            err,
        }
    }
}

/// A copy whose link to the pinned tools leads nowhere is linked to them again.
///
/// Scenario: a copy is made; its link is pointed at a folder that does not exist, as a checkout that is removed leaves it; then the copy is made again.
///
/// Expected behavior:
/// - the copy's link leads to this repository's pinned tools.
#[test]
fn a_link_to_the_tools_that_leads_nowhere_is_made_again() {
    let tools = Tree::copy("relinked").0.join("target/tools");
    fs::remove_file(&tools).unwrap();
    std::os::unix::fs::symlink(tools.with_file_name("gone"), &tools).unwrap();

    let tree = Tree::copy("relinked");

    let pinned = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tools");
    assert_eq!(
        fs::canonicalize(tree.0.join("target/tools")).unwrap(),
        fs::canonicalize(pinned).unwrap()
    );
}
