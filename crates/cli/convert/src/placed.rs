// SPDX-License-Identifier: Apache-2.0
//! The new file on the disk (converting §2): its name, its folder, which the leaf makes where it is missing, and its text, written where nothing stands.
//!
//! The system makes the file and refuses to where anything stands at its path, a link that leads nowhere too, so nothing is written over, whatever comes to stand there meanwhile. A write that the system refuses once the file is made leaves none of it, where the system lets it be removed; a folder that the leaf made stays.

use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::path::{Component, Path, PathBuf};

use cli_project::{DOCUMENT_ENDING, SCENARIO_ENDING};
use cli_runtime::cut_path;
use output::{FileRefused, PathTaken, ProgramRefusal};

/// How many links that lead nowhere [`standing`] follows from one to the next, so that links in a ring end.
const LINKS: u8 = 32;

/// What writes a new file's bytes: the system's own write, or one that a test gives to refuse it.
pub(crate) type Write<'w> = dyn FnMut(&mut File, &[u8]) -> io::Result<()> + 'w;

/// Returns the name of the file of a new document whose old file is at `old`: `name`, the document's, where it has one, and otherwise the old file's own, its last `.json` made [`DOCUMENT_ENDING`], which is added where it holds none.
pub(crate) fn document_name(name: Option<&str>, old: &Path) -> OsString {
    if let Some(name) = name {
        return format!("{name}{DOCUMENT_ENDING}").into();
    }
    let old = old.file_name().unwrap_or_default();
    match old.to_str().and_then(|old| old.rsplit_once(".json")) {
        Some((before, after)) => format!("{before}{DOCUMENT_ENDING}{after}").into(),
        None => ended(old, DOCUMENT_ENDING),
    }
}

/// Returns the name of the file of a new scenario whose old file is at `old`: the old file's own, its ending made [`SCENARIO_ENDING`] where it is another.
pub(crate) fn scenario_name(old: &Path) -> OsString {
    let name = old.file_name().unwrap_or_default();
    if name
        .as_encoded_bytes()
        .ends_with(SCENARIO_ENDING.as_bytes())
    {
        return name.to_owned();
    }
    ended(old.file_stem().unwrap_or_default(), SCENARIO_ENDING)
}

/// Returns `name` with `ending` after it.
fn ended(name: &OsStr, ending: &str) -> OsString {
    let mut name = name.to_owned();
    name.push(ending);
    name
}

/// Returns the path at which a file written at `path`, an absolute path, comes to stand once the folders of it that are missing are made, as the system then resolves it: each link in it is followed, one that leads to where nothing stands too.
pub(crate) fn standing(path: &Path) -> PathBuf {
    followed(path, LINKS)
}

/// Returns `path` as [`standing`] does, with no more than `links` links that lead nowhere followed from one to the next.
fn followed(path: &Path, links: u8) -> PathBuf {
    path.components().fold(PathBuf::new(), |above, part| {
        if part == Component::ParentDir {
            return above.parent().map_or(above.clone(), Path::to_owned);
        }
        let named = above.join(part);
        match (fs::canonicalize(&named), fs::read_link(&named)) {
            (Ok(real), _) => real,
            (Err(_), Ok(leads)) if links > 0 => followed(&above.join(leads), links - 1),
            (Err(_), _) => named,
        }
    })
}

/// Returns the folder at `folder`, made where it is missing with those above it, as the system resolves it.
///
/// # Errors
///
/// `write_refused` where the system refuses to make it or to resolve it.
pub(crate) fn made(folder: &Path) -> Result<PathBuf, ProgramRefusal> {
    (fs::create_dir_all(folder))
        .and_then(|()| fs::canonicalize(folder))
        .map_err(|error| refused(folder, &error))
}

/// Writes `text` by `write` in a new file at `path`.
///
/// # Errors
///
/// `path_taken` where anything stands at `path`; and `write_refused` where the system refuses to make the file or to write it, after which the file is removed where the system lets it.
pub(crate) fn written(
    path: &Path,
    text: &str,
    write: &mut Write<'_>,
) -> Result<(), ProgramRefusal> {
    let mut file = File::create_new(path).map_err(|error| {
        if error.kind() == ErrorKind::AlreadyExists {
            ProgramRefusal::PathTaken(PathTaken {
                path: cut_path(path),
            })
        } else {
            refused(path, &error)
        }
    })?;
    write(&mut file, text.as_bytes()).map_err(|error| {
        drop(file);
        let _ = fs::remove_file(path);
        refused(path, &error)
    })
}

/// Returns the refusal of a write at `path`, for which the system said `error`.
pub(crate) fn refused(path: &Path, error: &io::Error) -> ProgramRefusal {
    ProgramRefusal::WriteRefused(FileRefused {
        path: cut_path(path),
        why: error.to_string(),
    })
}

/// Returns the path of `file` from `folder`, each as the system resolves it, its parts joined by `/`, as a scenario writes the path of its document (scenario §1).
pub(crate) fn from_folder(file: &Path, folder: &Path) -> String {
    let (file, folder): (Vec<_>, Vec<_>) =
        (file.components().collect(), folder.components().collect());
    let shared = (file.iter().zip(&folder))
        .take_while(|(one, other)| one == other)
        .count();
    let up = folder.iter().skip(shared).map(|_| "..".into());
    let down = file.iter().skip(shared);
    let down = down.map(|part| part.as_os_str().to_string_lossy());
    let parts = up.chain(down);
    parts.collect::<Vec<_>>().join("/")
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io;
    use std::path::Path;

    use output::ProgramRefusal;

    use super::{document_name, from_folder, scenario_name, written};

    /// A new file is named by the document, or by the old file where the document has no name, and a scenario's by the old file.
    ///
    /// Scenario: a document named `refunds`; one with no name in `old.json`, in `old.json.txt` and in `old`; and scenarios in `late.json`, `late.scenario.json` and `late`.
    ///
    /// Expected behavior:
    /// - they are named `refunds.workflow.json`, `old.workflow.json`, `old.workflow.json.txt` and `old.workflow.json`;
    /// - each scenario is named `late.scenario.json`.
    #[test]
    fn a_new_file_is_named_after_its_document_or_the_old_file() {
        let named = document_name(Some("refunds"), Path::new("/work/old.json"));
        assert_eq!(named, "refunds.workflow.json");
        for (old, new) in [
            ("/work/old.json", "old.workflow.json"),
            ("/work/old.json.txt", "old.workflow.json.txt"),
            ("/work/old", "old.workflow.json"),
        ] {
            assert_eq!(document_name(None, Path::new(old)), new);
        }
        for old in ["/work/late.json", "/work/late.scenario.json", "/work/late"] {
            assert_eq!(scenario_name(Path::new(old)), "late.scenario.json");
        }
    }

    /// The path of a document from a scenario's folder is written with `/`, up to what the two share and down again.
    ///
    /// Scenario: a document beside the scenario, one in a folder beneath its folder, one above it and one beside its folder.
    ///
    /// Expected behavior:
    /// - each path leads from the folder to the document.
    #[test]
    fn a_document_is_named_from_the_scenarios_folder() {
        for (file, path) in [
            ("/work/refunds/a.json", "a.json"),
            ("/work/refunds/old/a.json", "old/a.json"),
            ("/work/a.json", "../a.json"),
            ("/work/orders/a.json", "../orders/a.json"),
        ] {
            assert_eq!(
                from_folder(Path::new(file), Path::new("/work/refunds")),
                path
            );
        }
    }

    /// A write that the system refuses once the file is made is `write_refused`, and leaves nothing at the path.
    ///
    /// Scenario: a new file is written with a write that says that the disk is full, and then with the system's own.
    ///
    /// Expected behavior:
    /// - the first is `write_refused` with what the write said, and no file stands;
    /// - the second writes the file.
    #[test]
    fn a_write_refused_after_the_file_is_made_leaves_no_file() {
        let name = format!("kinegraph-cli-convert-awrattfimlnf-{}", std::process::id());
        let path = std::env::temp_dir().join(name);
        let _removed = fs::remove_file(&path);

        let refused = written(&path, "{}\n", &mut |_, _| {
            Err(io::Error::other("the disk is full"))
        });
        let left = path.exists();
        let again = written(&path, "{}\n", &mut |file, bytes| {
            io::Write::write_all(file, bytes)
        });

        let Err(ProgramRefusal::WriteRefused(refused)) = refused else {
            panic!("not write_refused: {refused:?}");
        };
        assert_eq!(refused.why, "the disk is full");
        assert!(!left);
        assert_eq!(again, Ok(()));
        assert_eq!(fs::read_to_string(&path).unwrap(), "{}\n");
        fs::remove_file(&path).unwrap();
    }
}
