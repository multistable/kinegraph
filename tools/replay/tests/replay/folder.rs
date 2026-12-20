// SPDX-License-Identifier: Apache-2.0
//! A folder of a test's own, laid out as `conformance/` is and held in a git repository of its own, over which the referee runs: the built program with this engine's slots, or the library with slots that stand in for an engine.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use replay::Slots;

/// A folder, by its path.
pub(crate) struct Folder(PathBuf);

/// What the referee said, and how it ended.
pub(crate) struct Said {
    /// Its exit, or none where a signal ended it.
    pub(crate) exit: Option<i32>,
    /// Its standard output: the findings.
    pub(crate) out: String,
    /// Its standard error.
    pub(crate) err: String,
}

impl Folder {
    /// Returns a new folder for the test `name`, which holds the three lists, empty, and no vector file; that is its base, `origin/main`.
    pub(crate) fn new(name: &str) -> Self {
        let folder = Self(PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name));
        if folder.0.exists() {
            fs::remove_dir_all(&folder.0).unwrap();
        }
        fs::create_dir_all(&folder.0).unwrap();
        for list in ["passed.txt", "differences.toml", "closed.toml"] {
            folder.write(list, "");
        }
        folder.git(&["init", "--quiet"]);
        folder.based();
        folder
    }

    /// Commits all that the folder holds, and makes that commit its base, `origin/main`.
    pub(crate) fn based(&self) {
        self.commit("base");
        self.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    }

    /// Commits all that the folder holds, with the message `message`.
    pub(crate) fn commit(&self, message: &str) {
        self.git(&["add", "--all"]);
        self.git(&["commit", "--quiet", "--allow-empty", "--message", message]);
    }

    /// Runs git with `words` in the folder, reading no settings and no repository but its own, and returns what it printed.
    pub(crate) fn git(&self, words: &[&str]) -> String {
        let ended = Command::new("git")
            .args(words)
            .current_dir(&self.0)
            .env_remove("GIT_DIR")
            .env_remove("GIT_INDEX_FILE")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_PREFIX")
            .env_remove("GIT_COMMON_DIR")
            .env("GIT_CEILING_DIRECTORIES", env!("CARGO_TARGET_TMPDIR"))
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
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
        assert!(
            ended.status.success(),
            "git {words:?}: {}",
            String::from_utf8_lossy(&ended.stderr)
        );
        String::from_utf8(ended.stdout).unwrap()
    }

    /// Writes a file, with the folders that it needs.
    pub(crate) fn write(&self, name: &str, text: impl AsRef<[u8]>) {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// Writes a vector file of the cases `lines`, a line each.
    pub(crate) fn vectors(&self, name: &str, lines: &[&str]) {
        self.lines(&format!("vectors/{name}"), lines);
    }

    /// Writes the file `name` of `lines`, each with its end.
    pub(crate) fn lines(&self, name: &str, lines: &[&str]) {
        let text = lines.iter().fold(String::new(), |mut text, line| {
            text.push_str(line);
            text.push('\n');
            text
        });
        self.write(name, text);
    }

    /// Returns what a file of the folder holds.
    pub(crate) fn read(&self, name: &str) -> String {
        fs::read_to_string(self.0.join(name)).unwrap()
    }

    /// Returns whether the folder holds the file `name`.
    pub(crate) fn has(&self, name: &str) -> bool {
        self.0.join(name).exists()
    }

    /// Takes a file away.
    pub(crate) fn remove(&self, name: &str) {
        fs::remove_file(self.0.join(name)).unwrap();
    }

    /// Returns the path of a file of the folder, as the referee names it.
    pub(crate) fn path(&self, name: &str) -> String {
        self.0.join(name).to_string_lossy().into_owned()
    }

    /// Returns the folder's own path.
    pub(crate) fn root(&self) -> String {
        self.0.to_string_lossy().into_owned()
    }

    /// Runs the built program's `check` over the folder.
    pub(crate) fn check(&self) -> Said {
        run(&["check", &self.root()])
    }

    /// Runs the referee's `verb` over the folder, asking each case through `slots`.
    pub(crate) fn judge(&self, verb: &str, slots: Slots<'_>) -> Said {
        let words = [verb.to_owned(), self.root()];
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let exit = replay::run(&words, slots, &mut out, &mut err).unwrap();
        Said {
            exit: Some(i32::from(exit)),
            out: String::from_utf8(out).unwrap(),
            err: String::from_utf8(err).unwrap(),
        }
    }
}

/// Runs the built program with `words`.
pub(crate) fn run(words: &[&str]) -> Said {
    run_with(words, &[])
}

/// Runs the built program with `words`, and with each of `variables` set as whoever runs it might set it.
pub(crate) fn run_with(words: &[&str], variables: &[(&str, &str)]) -> Said {
    let output = Command::new(env!("CARGO_BIN_EXE_replay"))
        .args(words)
        .envs(variables.iter().copied())
        .output()
        .unwrap();
    Said {
        exit: output.status.code(),
        out: String::from_utf8(output.stdout).unwrap(),
        err: String::from_utf8(output.stderr).unwrap(),
    }
}

impl Said {
    /// Returns each finding that the referee printed, as its rule, its file and line, and its message, its escapes read.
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

    /// Returns the rule and the place of each finding, in order.
    pub(crate) fn places(&self) -> Vec<(String, String)> {
        self.findings()
            .into_iter()
            .map(|(rule, place, _)| (rule, place))
            .collect()
    }
}
