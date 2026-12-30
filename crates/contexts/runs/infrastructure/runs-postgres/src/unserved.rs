// SPDX-License-Identifier: Apache-2.0
//! What the adapter answers where the database does not serve a call: each fault of the wrapper as one of the ports' two words, by the table of the crate's head; and what it reads of a value that a row holds, or answers of one that the row does not hold as it was kept.

use kept_runs::NotRead;
use postgres::{Error, Fault};
use runs::Instant;

/// The class of the database's codes that refuse a statement for the names and the types that it states. The adapter's statements are fixed and are answered over the tables that its moves make, so a refusal of this class says that a table, a column or a key is not there as they made it, or that the view or the function that the gate names is not there. `42501`, a privilege, is of the class and is [`Fault::Refused`].
const NOT_AS_MADE: &str = "42";

/// The codes that say that the store's schema is gone (`3F000`), or that a page of a table (`XX001`) or of an index (`XX002`) is damaged.
const GONE_OR_DAMAGED: [&str; 3] = ["3F000", "XX001", "XX002"];

/// Returns how a call that `fault` ended was not read, case by case: [`NotRead::Unreadable`] where the database answered that what the store holds is not as runs' moves made it or is damaged, or that what a statement names is not there, and [`NotRead::Unavailable`] for every other cause.
pub(crate) fn unserved(fault: &Fault) -> NotRead {
    match fault {
        Fault::Failed {
            sqlstate: Some(sqlstate),
            said: _,
        } => {
            if sqlstate.starts_with(NOT_AS_MADE) || GONE_OR_DAMAGED.contains(&sqlstate.as_str()) {
                NotRead::Unreadable
            } else {
                NotRead::Unavailable
            }
        }
        Fault::Failed {
            sqlstate: None,
            said: _,
        }
        | Fault::Unreachable { said: _ }
        | Fault::CannotServe { sqlstate: _ }
        | Fault::Unverified(_)
        | Fault::Refused {
            sqlstate: _,
            said: _,
        }
        | Fault::Locked { sqlstate: _ }
        | Fault::PasswordUnread { said: _ }
        | Fault::RootsUnread { said: _ }
        | Fault::Waited
        | Fault::Unmade {
            sqlstate: _,
            said: _,
        }
        | Fault::NotAStore
        | Fault::Newer { found: _, moves: _ }
        | Fault::Unmoved {
            at: _,
            sqlstate: _,
            said: _,
        } => NotRead::Unavailable,
    }
}

/// Returns the value that a row holds, as the driver read it, or [`NotRead::Unreadable`] where the row holds none, or one of another type than its column's: the row came, so the fault is in what is kept.
pub(crate) fn held<T>(value: Result<T, Error>) -> Result<T, NotRead> {
    value.map_err(|_| NotRead::Unreadable)
}

/// Returns the instant that `text` writes as the format writes one, or [`NotRead::Unreadable`] where it writes none.
pub(crate) fn instant_of(text: &str) -> Result<Instant, NotRead> {
    text.parse().map_err(|_| NotRead::Unreadable)
}
