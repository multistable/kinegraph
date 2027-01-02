// SPDX-License-Identifier: Apache-2.0
//! The new project on the disk (project §3): its folder, made under the folder in which the program was started, as the system resolves that folder, and its files, written in their order. Nothing that stands at the new folder's path is written into or replaced: a file, a folder or a link there, one that leads nowhere too, refuses the leaf as `path_taken`. A write that the system refuses refuses it as `write_refused`, with the path and the system's words, and so does a start folder that cannot be read, with what to do; once the folder is made, the leaf removes it, where the system lets it, so that the same invocation may be given again.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use cli_runtime::{NO_START_FOLDER, cut_path};
use output::{FileRefused, PathTaken, ProgramRefusal};

/// What writes a file's bytes at a path: the system's own write, or one that a test gives to refuse a write.
pub(crate) type Write<'w> = dyn FnMut(&Path, &[u8]) -> io::Result<()> + 'w;

/// Makes the folder `name` under `started`, the folder in which the program was started, and writes `files` in it, in their order, each by `write` at its path from the folder; and returns the folder, as the system resolves it.
///
/// # Errors
///
/// `path_taken` where anything stands at the folder's path, a link that leads nowhere too, since the system makes no folder there; and `write_refused` where the system refuses to resolve `started`, to make the folder, or to write a file, the first of them; after a file's write is refused, the folder is removed where the system lets it.
pub(crate) fn written(
    started: Option<PathBuf>,
    name: &str,
    files: &[(String, String)],
    write: &mut Write<'_>,
) -> Result<PathBuf, ProgramRefusal> {
    let said = |path: &Path, why: String| {
        let path = cut_path(path);
        ProgramRefusal::WriteRefused(FileRefused { path, why })
    };
    let refused = |path: &Path, error: &io::Error| said(path, error.to_string());
    let started = started.ok_or_else(|| said(Path::new(name), NO_START_FOLDER.to_owned()))?;
    let started =
        fs::canonicalize(&started).map_err(|error| refused(&started.join(name), &error))?;
    let folder = started.join(name);
    let taken = || {
        ProgramRefusal::PathTaken(PathTaken {
            path: cut_path(&folder),
        })
    };
    match fs::create_dir(&folder) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::AlreadyExists => return Err(taken()),
        Err(error) => return Err(refused(&folder, &error)),
    }
    for (path, text) in files {
        let path = folder.join(path);
        let made = match path.parent() {
            Some(parent) if parent != folder => fs::create_dir_all(parent),
            Some(_) | None => Ok(()),
        };
        if let Err(error) = made.and_then(|()| write(&path, text.as_bytes())) {
            let _ = fs::remove_dir_all(&folder);
            return Err(refused(&path, &error));
        }
    }
    Ok(folder)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io;
    use std::path::{Path, PathBuf};

    use cli_runtime::{NO_START_FOLDER, cut_path};
    use output::{FileRefused, ProgramRefusal};

    use super::written;
    use crate::files::{Language, files};
    use crate::name::Named;

    /// A folder of a test's own, under the system's folder for temporary files, since cargo names its folder for tests to the integration tree alone; it is removed with the test.
    struct Folder(PathBuf);

    impl Folder {
        /// Makes an empty folder named after the test, `name`, and this run.
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir()
                .join(format!("kinegraph-cli-init-{name}-{}", std::process::id()));
            let _removed = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(fs::canonicalize(path).unwrap())
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _removed = fs::remove_dir_all(&self.0);
        }
    }

    /// Returns the files of a project of `refunds` in `language`.
    fn of(language: Language) -> Vec<(String, String)> {
        files(&Named::written("refunds").unwrap(), language)
    }

    /// Returns a write that refuses the file whose path ends with `refused`, saying that the disk is full, and writes every other.
    fn refusing(refused: &'static str) -> impl FnMut(&Path, &[u8]) -> io::Result<()> {
        move |path, bytes| {
            if path.ends_with(refused) {
                return Err(io::Error::other("the disk is full"));
            }
            fs::write(path, bytes)
        }
    }

    /// A write that the system refuses once the folder is made refuses the leaf as `write_refused` of that write, with its path and the system's words, and the folder that the leaf made is removed, so that the same invocation may be given again.
    ///
    /// Scenario: the files of a project in Rust are written with a write that refuses `src/main.rs`, the third file; then those of a project in Python with one that refuses the first; then those in Python with the system's own write.
    ///
    /// Expected behavior:
    /// - the first is `write_refused` of `refunds/src/main.rs`, and the second of `refunds/kinegraph.toml`, each with what the write said;
    /// - after each, the start folder holds nothing;
    /// - the third makes the folder, which holds the project's files.
    #[test]
    fn a_write_refused_after_the_folder_is_made_leaves_no_folder() {
        let started = Folder::new("awrattfimlnf");
        let made = started.0.join("refunds");
        let left = || fs::read_dir(&started.0).unwrap().count();

        let rust = written(
            Some(started.0.clone()),
            "refunds",
            &of(Language::Rust),
            &mut refusing("src/main.rs"),
        );
        let rust_left = left();
        let python = written(
            Some(started.0.clone()),
            "refunds",
            &of(Language::Python),
            &mut refusing("kinegraph.toml"),
        );
        let python_left = left();
        let again = written(
            Some(started.0.clone()),
            "refunds",
            &of(Language::Python),
            &mut |path, bytes| fs::write(path, bytes),
        );

        let refused = |file: &str| {
            Err(ProgramRefusal::WriteRefused(FileRefused {
                path: cut_path(&made.join(file)),
                why: "the disk is full".to_owned(),
            }))
        };
        assert_eq!(rust, refused("src/main.rs"));
        assert_eq!(python, refused("kinegraph.toml"));
        assert_eq!((rust_left, python_left), (0, 0));
        assert_eq!(again, Ok(made.clone()));
        assert_eq!(fs::read_dir(&made).unwrap().count(), 8);
    }

    /// A start folder that cannot be read refuses the leaf as `write_refused` of the name, with that and what to do, and nothing is written.
    ///
    /// Scenario: the files of a project in Python are written where the folder in which the program was started is not given.
    ///
    /// Expected behavior:
    /// - it is `write_refused` of `refunds`, with the sentence that says so.
    #[test]
    fn a_start_folder_that_cannot_be_read_is_write_refused() {
        let refusal = written(None, "refunds", &of(Language::Python), &mut |_, _| {
            panic!("nothing is written")
        });

        assert_eq!(
            refusal,
            Err(ProgramRefusal::WriteRefused(FileRefused {
                path: "refunds".to_owned(),
                why: NO_START_FOLDER.to_owned(),
            }))
        );
    }
}
