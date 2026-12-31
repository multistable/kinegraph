// SPDX-License-Identifier: Apache-2.0
//! The details of the reasons of the leaves that work on a project, each under the keys that its row of project §7 gives: `path_taken`, `project_refused`, `manifests_not_given`, `lock_stale` and `no_kind`.
//!
//! As of the command line's reasons (`details.rs`), a details type writes the keys of its reason alone, a key that the page gives "where" something holds is left out where it does not, and a text that the caller gave is cut by the program that makes the details, not here. The `why` of `manifests_not_given` is the tag of its cases, which [`NotGivenWhy::WHYS`] lists in the order of the page's cell, each with the key that its case writes beside it.

use graphs::KindAndVersion;
use runs::Violation;
use schemars::JsonSchema;
use serde::Serialize;

/// The details of `path_taken`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct PathTaken {
    /// What stands where the new folder would be made or the new file written, as the system resolves it.
    pub path: String,
}

/// The details of `project_refused`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ProjectRefused {
    /// The project file, as the system resolves it.
    pub path: String,
    /// The one violation that describes the file as a value (types §2.5): where it is, what was expected there, and the kind of value that was found.
    pub violation: Violation,
}

/// The details of `manifests_not_given`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ManifestsNotGiven {
    /// The words that the program was started with, `--manifests` last among them, carried as a list among an invocation's arguments is (command line §10 item 3).
    pub command: Vec<String>,
    /// Why the program did not give its manifests, with the key that its case writes beside it.
    #[serde(flatten)]
    pub why: NotGivenWhy,
    /// The last lines that the program wrote on standard error, as many as fit the line, each read as UTF-8 with U+FFFD for what is not and carried as a text that the caller gave; left out where it wrote none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub said: Option<Vec<String>>,
    /// How many lines the program wrote on standard error, beside `said`; left out where it wrote none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub said_count: Option<u32>,
}

/// Why a worker's program did not give its manifests: the first of the page's causes that holds (project §7).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "why", rename_all = "snake_case")]
pub enum NotGivenWhy {
    /// The system could not start it.
    NotStarted,
    /// It had not ended in its time, which `dev` alone gives (project §5).
    TimedOut,
    /// It ended with a status that is not 0, or a signal ended it.
    Ended {
        /// The status that it ended with, where it has one, as the system gives it, its 32 bits read as a whole number from 0.
        #[serde(skip_serializing_if = "Option::is_none")]
        status: Option<u32>,
    },
    /// What it wrote is no lock file, or is one that the check refuses.
    NotALock,
    /// It gives a kind and version that an earlier program of the list gave with another digest.
    Differs {
        /// That kind, with its version.
        kind: KindAndVersion,
    },
}

impl NotGivenWhy {
    /// The name of each case, in the order of the page's cell.
    pub const WHYS: [&'static str; 5] =
        ["not_started", "timed_out", "ended", "not_a_lock", "differs"];
}

/// The details of `lock_stale`: the kinds, each with its version, by which the lock file is not what the workers' programs give, three lists that share the line's room in this order, each beside how many it has in all.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct LockStale {
    /// The lock file, as the system resolves it.
    pub path: String,
    /// The first of those that a program gives and the file lacks, as many as fit.
    pub added: Vec<String>,
    /// The first of those that both hold with different digests, as many as fit.
    pub changed: Vec<String>,
    /// The first of those that the file holds and no program gives, as many as fit.
    pub removed: Vec<String>,
    /// How many a program gives that the file lacks, in all.
    pub added_count: u32,
    /// How many both hold with different digests, in all.
    pub changed_count: u32,
    /// How many the file holds that no program gives, in all.
    pub removed_count: u32,
}

/// The details of `no_kind`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct NoKind {
    /// The kind, as it was asked for.
    pub kind: String,
}
