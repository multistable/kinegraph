// SPDX-License-Identifier: Apache-2.0
//! What fails as a pool takes a connection, a transaction is sent, or a store's version is read or moved: a closed set of cases in Postgres's terms, so that a caller tells each apart by its case and its `sqlstate`.

use std::error::Error as _;
use std::io;

use tokio_postgres::Error;
use tokio_postgres::error::Severity;

/// The words with which the driver refuses a database that answers that it offers no encryption, where encryption is required: the driver gives no other sign of it.
const NO_TLS: &str = "server does not support TLS";

/// What failed, in Postgres's terms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    /// The database cannot be reached, or the connection to it was lost: no answer, a refused or broken connection, or a session that the database ended.
    Unreachable {
        /// What the driver or the system said.
        said: String,
    },
    /// The database answers that it cannot serve for now: it is starting or stopping (`57P03`), or has as many connections as it takes (`53300`).
    CannotServe {
        /// The database's code.
        sqlstate: String,
    },
    /// The database is reached, and the connection is not verified, so nothing was sent to it in plain.
    Unverified(Unverified),
    /// The database refuses the connection, or the use of the schema and its tables: a password or a user that it refuses (class `28`), a database that it does not have (`3D000`), a privilege that the user lacks (`42501`), or a connection that it declines (`08004`).
    Refused {
        /// The database's code.
        sqlstate: String,
        /// What the database said, in its words.
        said: String,
    },
    /// A lock is not to be had (`55P03`), or the database ended a deadlock (`40P01`).
    Locked {
        /// The database's code.
        sqlstate: String,
    },
    /// The file of the password cannot be read, so no connection was made.
    PasswordUnread {
        /// What the system said.
        said: String,
    },
    /// The file of certificates against which a database is verified cannot be read, or holds none, so no pool was made.
    RootsUnread {
        /// What was met.
        said: String,
    },
    /// A take waited the pool's time for a connection, making it among the rest, and was refused.
    Waited,
    /// The schema, or the table of the store's version in it, could not be made.
    Unmade {
        /// The database's code.
        sqlstate: String,
        /// What the database said, in its words.
        said: String,
    },
    /// The schema holds tables and no version: it is no store, and it is left as it is.
    NotAStore,
    /// The store's version is past the moves given: a later list of moves wrote it.
    Newer {
        /// The version found.
        found: u32,
        /// How many moves were given.
        moves: u32,
    },
    /// A move was begun at version `at`, and the database refused it for what a statement of it says or for what the store holds, so the move was not made and the store stays at `at`.
    Unmoved {
        /// The version at which the move was begun, which the store keeps.
        at: u32,
        /// The database's code.
        sqlstate: String,
        /// What the database said, in its words.
        said: String,
    },
    /// Anything else: a statement that the database refused for another cause, or what the driver met on this side.
    Failed {
        /// The database's code, where it gave one.
        sqlstate: Option<String>,
        /// What the database or the driver said.
        said: String,
    },
}

/// Why a connection to a database that was reached is not verified.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unverified {
    /// The database offers no encryption.
    NoEncryption,
    /// The database's certificate is not one that the roots vouch for, or is not valid now.
    Certificate {
        /// What rustls said.
        said: String,
    },
    /// The database's certificate does not carry the host's name.
    Name,
    /// The handshake failed for another cause.
    Handshake {
        /// What rustls said.
        said: String,
    },
}

/// Returns the fault that `error` is, where the driver failed outside a move: as a connection is made, or a statement of a transaction is sent, or a value is read from a row.
///
/// [`Fault::Unverified`] where the handshake was refused; [`Fault::Unreachable`] where the connection is closed, the system failed it, or the database ended the session (class `08` but `08004`, `57P01`, `57P02`); [`Fault::CannotServe`], [`Fault::Locked`] and [`Fault::Refused`] by the database's code, as their cases say; and [`Fault::Failed`] for any other.
#[must_use]
pub fn fault(error: &Error) -> Fault {
    if let Some(why) = unverified(error) {
        return Fault::Unverified(why);
    }
    let Some(database) = error.as_db_error() else {
        return if error.is_closed() || io_error(error).is_some() {
            Fault::Unreachable {
                said: error.to_string(),
            }
        } else {
            Fault::Failed {
                sqlstate: None,
                said: error.to_string(),
            }
        };
    };
    let sqlstate = database.code().code().to_owned();
    let said = database.message().to_owned();
    if matches!(sqlstate.as_str(), "57P03" | "53300") {
        Fault::CannotServe { sqlstate }
    } else if matches!(sqlstate.as_str(), "55P03" | "40P01") {
        Fault::Locked { sqlstate }
    } else if sqlstate.starts_with("28") || matches!(sqlstate.as_str(), "3D000" | "42501" | "08004")
    {
        Fault::Refused { sqlstate, said }
    } else if sqlstate.starts_with("08") || matches!(sqlstate.as_str(), "57P01" | "57P02") {
        Fault::Unreachable { said }
    } else {
        Fault::Failed {
            sqlstate: Some(sqlstate),
            said,
        }
    }
}

/// Returns the fault that `error` is, where it failed a move begun at version `at`: [`Fault::Unmoved`] where the database refused a statement of it for what it says or for what the store holds, and what [`fault`] answers otherwise, among them a lack of room, memory or a file of the system's (classes `53`, `58`) and the database's own failure (class `XX`).
pub(crate) fn unmoved(error: &Error, at: u32) -> Fault {
    let sorted = fault(error);
    if let Fault::Failed {
        sqlstate: Some(sqlstate),
        said,
    } = &sorted
        && !["53", "58", "XX"]
            .iter()
            .any(|class| sqlstate.starts_with(class))
    {
        return Fault::Unmoved {
            at,
            sqlstate: sqlstate.clone(),
            said: said.clone(),
        };
    }
    sorted
}

/// Returns the fault that `error` is, where it failed the making of the schema or of the table of the version: [`Fault::Unmade`] where the database refused it, and what [`fault`] answers where it could not serve, a lock was not to be had, or the connection was lost.
pub(crate) fn unmade(error: &Error) -> Fault {
    let sorted = fault(error);
    if let Fault::Refused { sqlstate, said }
    | Fault::Failed {
        sqlstate: Some(sqlstate),
        said,
    } = &sorted
    {
        return Fault::Unmade {
            sqlstate: sqlstate.clone(),
            said: said.clone(),
        };
    }
    sorted
}

/// Returns whether `error` says that the connection on which it was met is lost, or in a state that this crate cannot know: closed, failed by the system, a session that the database ended or answered as `FATAL` or `PANIC`, or any failure that is not the database's refusal of a statement. A connection so failed is never handed out again.
pub(crate) fn lost(error: &Error) -> bool {
    error.is_closed()
        || error.as_db_error().is_none_or(|database| {
            let code = database.code().code();
            matches!(
                database.parsed_severity(),
                Some(Severity::Fatal | Severity::Panic)
            ) || code.starts_with("08")
                || matches!(code, "57P01" | "57P02")
        })
}

/// Returns why a handshake was not verified, where `error` says that one was refused: the database offers no encryption, or rustls refused it.
fn unverified(error: &Error) -> Option<Unverified> {
    let cause = error.source()?;
    if cause.to_string() == NO_TLS {
        return Some(Unverified::NoEncryption);
    }
    let refused = cause
        .downcast_ref::<io::Error>()?
        .get_ref()?
        .downcast_ref::<rustls::Error>()?;
    Some(
        if let rustls::Error::InvalidCertificate(certificate) = refused {
            if matches!(
                certificate,
                rustls::CertificateError::NotValidForName
                    | rustls::CertificateError::NotValidForNameContext {
                        expected: _,
                        presented: _
                    }
            ) {
                Unverified::Name
            } else {
                Unverified::Certificate {
                    said: refused.to_string(),
                }
            }
        } else {
            Unverified::Handshake {
                said: refused.to_string(),
            }
        },
    )
}

/// Returns the system's error that `error` carries, where it carries one.
fn io_error(error: &Error) -> Option<&io::Error> {
    error.source()?.downcast_ref::<io::Error>()
}
