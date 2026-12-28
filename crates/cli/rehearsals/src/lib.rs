// SPDX-License-Identifier: Apache-2.0
//! The leaves of rehearsals, which ask no server and work on files where they are, in the order of command line §8: `test [<path>...]`, which rehearses each scenario that it is given, against the document that it names (scenario §1, §6).
//!
//! A path names a file or a folder, by the rule that `check` shares, in the runtime: a file is a scenario whatever its name, and of a folder the leaf takes the files in it whose names end in `.scenario.json`, in the order of their names; given no path, the folder in which the program was started. `args` holds the paths as `path`, and an empty path is refused as `invalid_argument` as its word is read. Every path is read before anything is judged; the first that is refused refuses the invocation (command line §5, §8). Then each scenario is read and held to its document, checked beside the lock file of the document's own folder, and where one does not fit, none is rehearsed: the invocation is `scenario_refused`, with every scenario that does not fit. A lock file beside a scenario's document that cannot be read refuses the invocation before any scenario is said not to fit. Then each is rehearsed, against its own document, and where one does not pass, the invocation is `not_passed`; otherwise the result is how many passed, and where the leaf worked on one folder, the one path that it was given where that path names a folder or, given no path, the folder in which the program was started, and that folder is a project (project §1), its next action is `kinegraph dev` of that folder, as the system resolves it ([`Passed`]).
//!
//! What this build does not carry out, and a fault of the program's own, have no reason: each is said by [`NotTested`], whose words name the scenario's file, for the program to write on standard error.
//!
//! [`folder_tested`] does what `test` of one folder does, for a leaf that deploys the folder, but that a folder that holds no scenario is not refused (command line §8).
//!
//! A leaf gives its result or its refusal, and the program makes the line of it: it builds no line and prints nothing.

mod test;

use std::path::PathBuf;

use output::{LeafDescription, NotALeaf};
use serde_json::{Map, Value};

pub use test::{NotTested, Passed, folder_tested};

/// A leaf of rehearsals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaf {
    /// `test [<path>...]`, which rehearses each scenario that it is given.
    Test,
}

impl Leaf {
    /// Every leaf of rehearsals, in the order of the tree.
    pub const ALL: [Self; 1] = [Self::Test];

    /// Returns the leaf's path.
    #[must_use]
    pub const fn path(self) -> &'static str {
        match self {
            Self::Test => test::PATH,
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
            Self::Test => test::described(),
        })
    }

    /// Returns the value of the leaf's argument of `member` that `value`, as its word is written, gives, as the reader judges it.
    ///
    /// # Errors
    ///
    /// What the value is to be, where it is not of its form: of `test`, a path that is empty.
    pub fn judged(self, member: &str, value: &str) -> Result<Value, cli_runtime::Expected> {
        match self {
            Self::Test => test::form(member, value),
        }
    }

    /// Returns what the leaf gives when it runs with `args`, with a relative path read from the folder that `folder` gives, the one in which the program was started: its result, with its next actions.
    ///
    /// # Errors
    ///
    /// [`NotTested`]: the leaf's refusal, of its own, or what no reason names.
    pub fn ran(
        self,
        args: &Map<String, Value>,
        folder: &dyn Fn() -> Option<PathBuf>,
    ) -> Result<Passed, NotTested> {
        match self {
            Self::Test => test::ran(args, folder),
        }
    }
}
