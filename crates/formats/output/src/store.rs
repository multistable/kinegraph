// SPDX-License-Identifier: Apache-2.0
//! A store that a server does not start on, or that `migrate` does not move: the program's own reasons `store_refused` and `store_unreachable` (command line §5), each with its details.
//!
//! A [`StoreRefusal`] gives what the line's `error` and `fix` say of it: its reason, its code, its message and its fix, the same each time for a reason, and its details under the keys that the page's tables give. `store_refused`'s `why` holds the cases that this build writes. `not_verified`, which only a `postgres` store gives, and `other_runner`, which only the holding of a store gives, are added by what first writes them; so is `sqlstate`, which only a `postgres` database gives, among the details of `in_use`, `not_admitted` and `store_unreachable`, and `schema`, among those of `not_made`.

use serde::{Serialize, Serializer};

use crate::Class;

/// Why a server does not start on its store, or `migrate` does not move it: one of the program's own two reasons of a store, with its details (command line §5).
///
/// # Examples
///
/// ```
/// use kinegraph_output::{Class, StoreRefusal, StoreRefused};
///
/// let refusal = StoreRefusal::Refused(StoreRefused::Version {
///     server_version: 3,
///     store_version: Some(1),
/// });
/// assert_eq!((refusal.reason(), refusal.class()), ("store_refused", Class::Refused));
/// assert_eq!(
///     serde_json::to_value(&refusal).unwrap(),
///     serde_json::json!({"why": "version", "server_version": 3, "store_version": 1})
/// );
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoreRefusal {
    /// `store_refused`: the store is reached, and refused for the reason that `why` names.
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

    /// Returns the reason's class, which the line's `error` writes as `code`, and which sets the exit class (command line §4).
    #[must_use]
    pub const fn class(&self) -> Class {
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
                "Mend what `why` names: for `version`, run `kinegraph migrate` on a store that is older or missing, or start a build that serves the store's version; for `memory`, run no `migrate`, since a store in memory is made anew at each start; for `in_use`, stop what holds the store; for `not_a_store`, `not_admitted` and `not_made`, give `store.data` a file that the server may make and write."
            }
            Self::Unreachable(_) => {
                "Give the same invocation again once the store answers, and see that what `why` names can be reached."
            }
        }
    }
}

impl Serialize for StoreRefusal {
    /// Writes the refusal's details: what the line's `error` holds as `details`.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Refused(refused) => refused.serialize(serializer),
            Self::Unreachable(unreachable) => unreachable.serialize(serializer),
        }
    }
}

/// The details of `store_refused`: why the store is refused, by the first of its three stages that does not pass, reaching, holding and reading it, with the keys beside it (command line §5).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "why", rename_all = "snake_case")]
pub enum StoreRefused {
    /// Reaching it: `migrate` is asked to move a `memory` store, which it refuses (versions §3).
    Memory,
    /// At any stage: the file that `store.data` names is there, and is not a SQLite database or is found damaged.
    NotAStore {
        /// The file, as the system resolves it.
        path: String,
    },
    /// At any stage: the store answers and refuses the server for a cause that no other case and no reason for now names: the system refuses it the writing of a `sqlite` store's file that is there.
    NotAdmitted {
        /// The file, as the system resolves it.
        path: String,
    },
    /// At any stage: another server, or another program, holds the store locked against whoever meets it: a `sqlite` store's file.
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
}

impl StoreRefused {
    /// Returns the case's name, as `why` writes it.
    #[must_use]
    pub const fn why(&self) -> &'static str {
        match self {
            Self::Memory => "memory",
            Self::NotAStore { path: _ } => "not_a_store",
            Self::NotAdmitted { path: _ } => "not_admitted",
            Self::InUse => "in_use",
            Self::NotMade { path: _ } => "not_made",
            Self::Version {
                server_version: _,
                store_version: _,
            } => "version",
        }
    }
}

/// The details of `store_unreachable`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StoreUnreachable {
    /// What did not answer, in the words of the system that said so.
    pub why: String,
}
