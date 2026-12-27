// SPDX-License-Identifier: Apache-2.0
//! The leaves of graphs, which ask no server and work on files where they are, in the order of command line §8: `check [<path>...]`, which checks each document that it is given (document §7).
//!
//! A path names a file or a folder: a file is a document whatever its name, and of a folder the leaf takes the files in it whose names end in `.workflow.json`, none of a folder beneath it, in the order of their names, byte by byte; given no path, the folder in which the program was started (command line §8). `args` holds the paths as `path`, a list of texts, and an empty path is refused as `invalid_argument` as its word is read. Every path is read before anything is judged, in the order given: of each, its documents, each followed, where it is the first of its folder, by that folder's lock file; the first that is refused, in that order, refuses the invocation (command line §5, §8). Then each document is checked beside the lock file of its own folder, `kinds.lock.json`, or beside none where that folder holds none (manifest §5), and the result is how many documents it checked; any finding, of a document or of a lock file, makes the invocation `document_refused`, with every finding in the check's order (types §3).
//!
//! [`checked_folder`] does what `check` of one folder does, and gives a leaf that deploys the folder each document as the check read it and the manifests of the kinds that the documents name, each once, as the folder's lock file holds it (command line §8).
//!
//! A leaf gives its result or its refusal, and the program makes the line of it: it builds no line and prints nothing.

mod check;

pub use check::{CheckedFolder, checked_folder};

use std::path::PathBuf;

use output::{Checked, LeafDescription, NotALeaf, ProgramRefusal};
use serde_json::{Map, Value};

/// A leaf of graphs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaf {
    /// `check [<path>...]`, which checks each document that it is given.
    Check,
}

impl Leaf {
    /// Every leaf of graphs, in the order of the tree.
    pub const ALL: [Self; 1] = [Self::Check];

    /// Returns the leaf's path.
    #[must_use]
    pub const fn path(self) -> &'static str {
        match self {
            Self::Check => check::PATH,
        }
    }

    /// Returns the leaf whose path is `path`, where there is one.
    #[must_use]
    pub fn of(path: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|leaf| leaf.path() == path)
    }

    /// Returns the leaf's description.
    ///
    /// # Errors
    ///
    /// [`NotALeaf`] where the description is not what command line §7 asks of it, which is a fault of the program's.
    pub fn description(self) -> Result<LeafDescription, NotALeaf> {
        LeafDescription::new(match self {
            Self::Check => check::described(),
        })
    }

    /// Returns the value of the leaf's argument of `member` that `value`, as its word is written, gives, as the reader judges it.
    ///
    /// # Errors
    ///
    /// What the value is to be, where it is not of its form: of `check`, a path that is empty.
    pub fn judged(self, member: &str, value: &str) -> Result<Value, cli_runtime::Expected> {
        match self {
            Self::Check => check::form(member, value),
        }
    }

    /// Returns what the leaf gives when it runs with `args`, with a relative path read from the folder that `folder` gives, the one in which the program was started, which is asked for only then.
    ///
    /// # Errors
    ///
    /// The leaf's refusal, of its own: what it met as it read its files, or `document_refused`.
    pub fn ran(
        self,
        args: &Map<String, Value>,
        folder: &dyn Fn() -> Option<PathBuf>,
    ) -> Result<Checked, ProgramRefusal> {
        match self {
            Self::Check => check::ran(args, folder),
        }
    }
}
