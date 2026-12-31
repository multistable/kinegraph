// SPDX-License-Identifier: Apache-2.0
//! The leaves of graphs, which ask no server and work on files where they are, in the order of the tree: `check [<path>...]`, which checks each document that it is given (command line §8, document §7); and the leaves of the first word `kinds` (project §4): `kinds lock [<folder>] [--check]`, which writes a project's lock file from what its workers' programs give, `kinds list [<folder>]`, which lists the manifests that the check holds a document of the folder to, and `kinds show <kind> [<folder>]`, which shows one of them whole.
//!
//! Of `check`, a path names a file or a folder: a file is a document whatever its name, and of a folder the leaf takes the files in it whose names end in `.workflow.json`, none of a folder beneath it, in the order of their names, byte by byte; given no path, the folder in which the program was started (command line §8). `args` holds the paths as `path`, a list of texts, and an empty path is refused as `invalid_argument` as its word is read. Every path is read before anything is judged, in the order given: of each, its documents, each followed, where it is the first of its folder, by that folder's lock file; the first that is refused, in that order, refuses the invocation (command line §5, §8). Then each document is checked beside the lock file of its own folder, `kinds.lock.json`, or beside none where that folder holds none (manifest §5), and the result is how many documents it checked; any finding, of a document or of a lock file, makes the invocation `document_refused`, with every finding in the check's order (types §3).
//!
//! [`checked_folder`] does what `check` of one folder does, and gives a leaf that deploys the folder each document as the check read it and the manifests of the kinds that the documents name, each once, as the folder's lock file holds it (command line §8), and the workflow of the first document that a run is started of by name alone, which `dev`'s `ready` names (project §5). [`checked_nodes`] does what `check` of one file does, and gives `convert`, which writes a scenario of the document, each node's id with what a scenario says of the node (converting §6).
//!
//! A folder's lock file is read as text in one place, `cli_project::lock_text`, which `check` and the leaves of `kinds` share, and `check` reads that of a document's own folder once for each folder, through `cli_project::lock_beside`, as `test` does; [`locked`] is `kinds lock` run within the time that it is given, as the leaf runs it with its own, 600 seconds; and [`made`] is `dev`'s making of the lock file, within a [`patience`] of that time that `dev` may give up (project §5).
//!
//! A leaf gives its result or its refusal, and the program makes the line of it: it builds no line and prints nothing. Of `kinds list` it gives the items that a page may hold, [`Listed`], from which the program takes as many as fit the line; and of `kinds show` the manifest whole, which the program cuts where it does not fit, or writes to the file of `--out`.

mod check;
mod kinds;

pub use check::{CheckedFolder, NodeWork, checked_folder, checked_nodes};

use std::path::PathBuf;

use output::{Checked, LeafDescription, LockedKinds, NotALeaf, ProgramRefusal, ShownKind};
use serde_json::{Map, Value};

pub use kinds::FIRST_WORD;
pub use kinds::list::Listed;
pub use kinds::lock::{Locked, Made, locked, made, patience};

/// A leaf of graphs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaf {
    /// `check [<path>...]`, which checks each document that it is given.
    Check,
    /// `kinds lock [<folder>] [--check]`, which writes a project's lock file.
    KindsLock,
    /// `kinds list [<folder>]`, which lists the manifests that the check holds a document of the folder to.
    KindsList,
    /// `kinds show <kind> [<folder>]`, which shows one of them whole.
    KindsShow,
}

/// What a leaf of graphs gave.
#[derive(Clone, Debug, PartialEq)]
pub enum Gave {
    /// What `check` gives.
    Checked(Checked),
    /// What `kinds lock` gives.
    Locked(LockedKinds),
    /// The items that a page of `kinds list` may hold.
    Listed(Listed),
    /// What `kinds show` gives, the manifest whole.
    Shown(ShownKind),
}

impl Leaf {
    /// Every leaf of graphs, in the order of the tree.
    pub const ALL: [Self; 4] = [
        Self::Check,
        Self::KindsLock,
        Self::KindsList,
        Self::KindsShow,
    ];

    /// Returns the leaf's path.
    #[must_use]
    pub const fn path(self) -> &'static str {
        match self {
            Self::Check => check::PATH,
            Self::KindsLock => kinds::lock::PATH,
            Self::KindsList => kinds::list::PATH,
            Self::KindsShow => kinds::show::PATH,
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
            Self::KindsLock => kinds::lock::described(),
            Self::KindsList => kinds::list::described(),
            Self::KindsShow => kinds::show::described(),
        })
    }

    /// Returns the value of the leaf's argument of `member` that `value`, as its word is written, gives, as the reader judges it.
    ///
    /// # Errors
    ///
    /// What the value is to be, where it is not of its form: a path or a folder that is empty, a kind not written with its version, or a `--limit` that is no whole number from 1 to 100.
    pub fn judged(self, member: &str, value: &str) -> Result<Value, cli_runtime::Expected> {
        match self {
            Self::Check => check::form(member, value),
            Self::KindsLock => kinds::lock::form(member, value),
            Self::KindsList => kinds::list::form(member, value),
            Self::KindsShow => kinds::show::form(member, value),
        }
    }

    /// Returns what the leaf gives when it runs with `args`, with a relative path read from the folder that `folder` gives, the one in which the program was started, which is asked for only then.
    ///
    /// # Errors
    ///
    /// The leaf's refusal, of its own, in its order.
    pub fn ran(
        self,
        args: &Map<String, Value>,
        folder: &dyn Fn() -> Option<PathBuf>,
    ) -> Result<Gave, ProgramRefusal> {
        match self {
            Self::Check => check::ran(args, folder).map(Gave::Checked),
            Self::KindsLock => kinds::lock::ran(args, folder).map(Gave::Locked),
            Self::KindsList => kinds::list::ran(args, folder).map(Gave::Listed),
            Self::KindsShow => kinds::show::ran(args, folder).map(Gave::Shown),
        }
    }
}
