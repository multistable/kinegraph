// SPDX-License-Identifier: Apache-2.0
//! A store that a server does not start on, or that `migrate` does not move: the program's own reasons `store_refused` and `store_unreachable` (command line §5), each with its details.
//!
//! A [`StoreRefusal`] gives what the line's `error` and `fix` say of it: its reason, its code, its message and its fix, the same each time for a reason, and its details under the keys that the page's tables give. `store_refused`'s `why` holds the cases that this build writes. `not_verified`, which only a `postgres` store gives, and `other_runner`, which only the holding of a store gives, are added by what first writes them; so is `sqlstate`, which only a `postgres` database gives, among the details of `in_use`, `not_admitted` and `store_unreachable`, and `schema`, among those of `not_made`.

use serde::Serialize;

use crate::Class;

/// Why a server does not start on its store, or `migrate` does not move it: one of the program's own two reasons of a store, with its details (command line §5).
///
/// # Examples
///
/// ```
/// use kinegraph_output::{Class, StoreRefusal, StoreRefused};
///
/// let details = StoreRefused::Version {
///     server_version: 3,
///     store_version: Some(1),
/// };
/// assert_eq!(
///     serde_json::to_value(&details).unwrap(),
///     serde_json::json!({"why": "version", "server_version": 3, "store_version": 1})
/// );
/// let refusal = StoreRefusal::Refused(details);
/// assert_eq!((refusal.reason(), refusal.code()), ("store_refused", Class::Refused));
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoreRefusal {
    /// `store_refused`: the store is refused for the reason that `why` names.
    Refused(StoreRefused),
    /// `store_unreachable`: the store that the settings name does not answer.
    Unreachable(StoreUnreachable),
}

impl StoreRefusal {
    /// Returns the reason's name, as the line's `error` writes it as `reason`.
    #[must_use]
    pub const fn reason(&self) -> &'static str {
        match self {
            Self::Refused(_) => "store_refused",
            Self::Unreachable(_) => "store_unreachable",
        }
    }

    /// Returns the reason's code, which the line's `error` writes as `code`, and which sets the exit class (command line §4).
    #[must_use]
    pub const fn code(&self) -> Class {
        match self {
            Self::Refused(_) => Class::Refused,
            Self::Unreachable(_) => Class::Transient,
        }
    }

    /// Returns the reason's message: one sentence that says what happened, the same each time.
    #[must_use]
    pub const fn message(&self) -> &'static str {
        match self {
            Self::Refused(_) => {
                "The store that the settings name is refused, for the reason that `why` names."
            }
            Self::Unreachable(_) => "The store that the settings name does not answer.",
        }
    }

    /// Returns the reason's fix: what to do next, as an instruction, the same each time.
    #[must_use]
    pub const fn fix(&self) -> &'static str {
        match self {
            Self::Refused(_) => {
                "Mend what `why` names: for `version`, run `kinegraph migrate` on a store that is older or missing, or start a build that serves the store's version; for `not_moved`, mend in the store what `said` or `table` names, then run `kinegraph migrate` again; for `memory`, run no `migrate`, since a store in memory is made anew at each start; for `in_use`, stop what holds the store; for `not_a_store`, restore the file from a copy, or give `store.data` another file, knowing that a development server, or `migrate`, makes a new and empty store there; for `not_admitted` and `not_made`, let the server make and write the file that `store.data` names, and where `setting` is given, keep that file where the system keeps that setting, as a disk of the machine's own does."
            }
            Self::Unreachable(_) => {
                "Give the same invocation again once the store that the settings name answers."
            }
        }
    }
}

/// The details of `store_refused`: why the store is refused, by the first of its three stages that does not pass, reaching, holding and reading it, with the keys beside it (command line §5).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "why", rename_all = "snake_case")]
pub enum StoreRefused {
    /// Reaching it: `migrate` is asked to move a `memory` store, which it refuses (versions §3).
    Memory,
    /// At any stage: the file that `store.data` names is there, and is not a SQLite database, or is found damaged, or holds for the store's version a number below 0, which no move writes (versions §3).
    NotAStore {
        /// The file, as the system resolves it.
        path: String,
    },
    /// At any stage: the store answers and refuses the server for a cause that no other case and no reason for now names: the system refuses it the writing of a `sqlite` store's file that is there, or that file does not keep a setting that the server gives its connection.
    NotAdmitted {
        /// The file, as the system resolves it.
        path: String,
        /// The setting that the file does not keep, as SQLite names it, where that is why.
        #[serde(skip_serializing_if = "Option::is_none")]
        setting: Option<&'static str>,
    },
    /// Holding it, or at any stage: another server, or another program, holds the store: it does not give a server whose runner is local sole use (local runner §1), or, at any stage, it holds the store locked against whoever meets it: a `sqlite` store's file.
    InUse,
    /// Reading it: the store is missing, and the system refuses to make it: the file of a `sqlite` store.
    NotMade {
        /// The file, as the system resolves it.
        path: String,
    },
    /// Reading it: the store is at a version that the build does not serve, or a server in production finds none (versions §3).
    Version {
        /// The version of the store that the build is at.
        server_version: u32,
        /// The store's version, where there is a store.
        #[serde(skip_serializing_if = "Option::is_none")]
        store_version: Option<u32>,
    },
    /// Reading it: a move of the store to the next version was begun and was not made, so the store stays at the version before it (versions §3).
    NotMoved {
        /// The version of the store that the build is at.
        server_version: u32,
        /// The store's version: the one before the move that was not made.
        store_version: u32,
        /// Why the move was not made, under the key that says it.
        #[serde(flatten)]
        cause: MoveNotMade,
    },
}

/// Why a move of a store was not made: one of the two keys beside `not_moved`'s versions (command line §5).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum MoveNotMade {
    /// The database refused the move, from its first statement to its commit, for what a statement says or for what the store holds.
    Failed {
        /// What the database said as it refused, in its words.
        said: String,
    },
    /// Once the move's statements had run, a row of `table` references no row.
    Dangling {
        /// The table of that row, as the database names it.
        table: String,
    },
}

/// The details of `store_unreachable`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StoreUnreachable {
    /// What the system says, in its words.
    pub why: String,
}
