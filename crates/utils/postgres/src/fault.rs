// SPDX-License-Identifier: Apache-2.0
//! What fails as a pool takes a connection, a transaction is sent, or a store's version is read or moved: a closed set of cases in Postgres's terms, so that a caller tells each apart by its case and its `sqlstate`.

use std::error::Error as _;
use std::io;

use tokio_postgres::Error;
use tokio_postgres::error::{DbError, Severity};

/// The words with which the driver refuses a database that answers that it offers no encryption, where encryption is required: the driver gives no other sign of it.
const NO_TLS: &str = "server does not support TLS";

/// The words with which the driver fails a message that it cannot encode, such as a text that holds a NUL, before it sends anything. It tells that failure from one of the connection by its kind, which it keeps to itself and gives only in these words; both carry the system's error.
const UNENCODED: &str = "error encoding message to server";

/// The classes of the database's codes that say a move was refused for what a statement of it says, its text, its types and its values, or for what the store holds, its objects, its rows and its constraints: each two characters, and the codes taken out of a class that it names.
///
/// Every other class of the codes that Postgres gives is another cause's, and is left off: the connection's (`08`), who may connect (`28`), a database that is not there (`3D`), another's work at the same time (`40`), room and memory (`53`), an operator or the server's own state (`57`), the system (`58`, `F0`, `XX`), a snapshot that is too old (`72`) and a foreign server (`HV`); classes `00`, `01` and `02` say no error.
const REFUSED_MOVE: [&str; 29] = [
    "03", // a statement that is not whole
    "09", // an action of a trigger of the store that fails
    "0A", // a feature that the statement asks for and the server does not have
    "0B", // a transaction's start that the statement asks for where none may start
    "0F", // a locator that the statement names
    "0L", // a grantor, or a grant, that the statement names
    "0P", // a role that the statement names
    "0Z", // diagnostics that the statement asks for where there are none
    "20", // a case that the statement's code does not have
    "21", // more rows or columns than the statement takes
    "22", // a value that the statement gives or reads, of the wrong form or range
    "23", // a constraint of the store that a row breaks
    "24", // a cursor of the statement's, in the wrong state
    "25", // a transaction's state that the statement asks for, but `25006` and `25P03`
    "26", // a prepared statement that the statement names and that is not there
    "27", // a change of the store's data that a trigger of the store forbids
    "2B", // objects of the store that depend on one that the statement drops
    "2D", // a transaction's end that the statement asks for where none may end
    "2F", // a routine of the store that fails for what its code says
    "34", // a cursor that the statement names and that is not there
    "38", // a routine of the store that does what it may not
    "39", // a routine of the store that breaks its call's protocol
    "3B", // a savepoint that the statement names and that is not there
    "3F", // a schema that the statement names and that is not there
    "42", // the statement's text, names and types, but `42501`
    "44", // a view's check that a row breaks
    "54", // a statement past the server's limits: too complex, too many columns
    "55", // an object of the store, or of the statement's own session, not in the state that the statement needs: a sequence's value not yet taken, a new enumeration value used before its commit, a parameter that cannot be changed now; `55P03`, a lock, is `Locked` before this list is read
    "P0", // an error that the statement's own code raises
];

/// The codes taken out of the classes of [`REFUSED_MOVE`]: a server that serves no write (`25006`), a session that the database ended (`25P03`), and a privilege (`42501`), which is [`Fault::Refused`].
const NOT_A_REFUSED_MOVE: [&str; 3] = ["25006", "25P03", "42501"];

/// What failed, in Postgres's terms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    /// The database cannot be reached, or the connection to it was lost: no answer, a refused or broken connection, or a session that the database ended. What the database answers as a connection is made is so by its code alone, one of class `08` but `08004`, `57P01` or `57P02`.
    Unreachable {
        /// The database's code, where it gave one, as it ended the session in answer to a call, or as the connection was made. None where the system or the driver said what failed, and none of a session whose end the driver read between two calls: what the database said then goes to the connection's task, which this crate does not read, and a call finds the connection closed. An end that the driver had not read as a call went out is that call's answer, with its code, but where the driver met the closed connection as it sent the call: then there is none.
        sqlstate: Option<String>,
        /// What was said: where the driver met the system's failure, the system's words, such as that a connection was refused; where the database ended the session, the database's; otherwise the driver's own.
        said: String,
    },
    /// The database answers that it cannot serve for now: it is starting or stopping (`57P03`), or has as many connections as it takes (`53300`).
    CannotServe {
        /// The database's code.
        sqlstate: String,
    },
    /// The database is reached, and the connection is not verified, so nothing was sent to it in plain.
    Unverified(Unverified),
    /// The database refuses the connection, or the use of the schema and its tables: a password or a user that it refuses (class `28`), a database that it does not have (`3D000`), a privilege that the user lacks (`42501`), or a connection that it declines (`08004`); and as a connection is made, any other code too, such as that of a database that takes no connections (`55000`), but one that says that the database cannot serve for now, that a lock is not to be had, or that the connection or its session is lost.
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
    /// The file of certificates against which a database is verified cannot be read, is not in PEM or holds no certificate, so no pool was made.
    RootsUnread {
        /// What was met: of a file that cannot be read, the system's words, with the file's path, as the package that reads it says them; of one that is not in PEM, or that holds no certificate, a sentence of this crate's own, which names the file and says nothing of what it holds.
        said: String,
    },
    /// The pool's limit passed: a take had no connection by then, or a call no answer, and it was given up.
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
    /// A move was begun at version `at`, and the database refused it for what a statement of it says or for what the store holds, so the move was not made and the store stays at `at`; where the move's transaction made the schema or the table of the version, at 0, they are rolled back with it, and what stood before stands.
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
        /// What the database said, in its words, where it gave a code; with no code, what was said: the system's words where the driver met the system's failure, and otherwise the driver's own, which say what kind of failure it met and never a value.
        said: String,
    },
}

/// Why a commit is not answered as made, so that a caller tells what is never kept from what may be: one of two cases, matched whole, each with what failed. A commit that is answered as made is made, and is neither.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotCommitted {
    /// Nothing of the transaction is committed, and nothing of it ever will be: the database refused a statement or the commit itself, and rolled the transaction back; or the driver failed a statement on this side, before it was sent, and nothing after it was sent, `COMMIT` among them. It is said of calls whose statements are as [`Statement`](crate::Statement) asks.
    Never(Fault),
    /// `COMMIT` was sent, and no answer says what became of it: the limit passed, the connection was lost, the database ended the session, or its answer is not one that the driver reads. The transaction is committed, or may be committed after this answer, or never will be. So is a `COMMIT` that is a call's only statement answered where the connection was lost before it went out, since the driver does not tell the two apart.
    Unsettled(Fault),
}

impl NotCommitted {
    /// Returns what failed, for a caller to which the two cases are one, as they are to a read, which has nothing to commit.
    #[must_use]
    pub fn into_fault(self) -> Fault {
        match self {
            Self::Never(fault) | Self::Unsettled(fault) => fault,
        }
    }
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
    /// TLS refused the connection for another cause as it was made, in the handshake or after it.
    Tls {
        /// What rustls said.
        said: String,
    },
}

/// Returns the fault that `error` is, where the driver failed outside a move and on a connection that serves: as a statement of a transaction is sent, or a value is read from a row. What fails as a connection is made, [`Pool::take`](crate::Pool::take) answers as its doc says.
///
/// [`Fault::Unverified`] where TLS refused the connection or the database offers none; [`Fault::CannotServe`], [`Fault::Locked`] and [`Fault::Refused`] by the database's code, as their cases say, whatever its severity; [`Fault::Unreachable`] where the connection is closed or the system failed it, with no code, or the database ended the session (`FATAL` or `PANIC`, class `08`, `57P01`, `57P02`), with its code; and [`Fault::Failed`] for any other, among them what the driver meets on this side, with no code: a message that it cannot encode, a parameter that its type does not take, a value read from a row as another type.
#[must_use]
pub fn fault(error: &Error) -> Fault {
    if let Some(why) = unverified(error) {
        return Fault::Unverified(why);
    }
    let Some(database) = error.as_db_error() else {
        return if error.is_closed() || (io_error(error).is_some() && error.to_string() != UNENCODED)
        {
            Fault::Unreachable {
                sqlstate: None,
                said: words(error),
            }
        } else {
            Fault::Failed {
                sqlstate: None,
                said: words(error),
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
    } else if ended(database) {
        Fault::Unreachable {
            sqlstate: Some(sqlstate),
            said,
        }
    } else {
        Fault::Failed {
            sqlstate: Some(sqlstate),
            said,
        }
    }
}

/// Returns the fault that `error` is, where it was met as a connection is made, before its session serves: [`Fault::Refused`] where the database answered with a code, whatever its severity, since nothing but the connection is asked of it there; but what [`fault`] answers where the code says that the database cannot serve for now, that a lock is not to be had, or that the connection or its session is lost ([`says_lost`]), and where there is no code.
pub(crate) fn unconnected(error: &Error) -> Fault {
    let sorted = fault(error);
    if let Fault::Unreachable {
        sqlstate: Some(sqlstate),
        said,
    }
    | Fault::Failed {
        sqlstate: Some(sqlstate),
        said,
    } = &sorted
        && !says_lost(sqlstate)
    {
        return Fault::Refused {
            sqlstate: sqlstate.clone(),
            said: said.clone(),
        };
    }
    sorted
}

/// Returns the fault that `error` is, where it failed a move begun at version `at`: [`Fault::Unmoved`] where the database refused a statement of it for what it says or for what the store holds, by a code of the classes of [`REFUSED_MOVE`], and what [`fault`] answers for any other cause, among them a statement that was cancelled (`57014`), a transaction that could not be serialized (`40001`), a lack of room, memory or a file of the system's (classes `53`, `58`) and the database's own failure (class `XX`).
pub(crate) fn unmoved(error: &Error, at: u32) -> Fault {
    let sorted = fault(error);
    if let Fault::Failed {
        sqlstate: Some(sqlstate),
        said,
    } = &sorted
        && REFUSED_MOVE.iter().any(|class| sqlstate.starts_with(class))
        && !NOT_A_REFUSED_MOVE.contains(&sqlstate.as_str())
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
    error.is_closed() || error.as_db_error().is_none_or(ended)
}

/// Returns whether `database`, an answer of the database's, says that it ended the session: its severity, `FATAL` or `PANIC`, or its code ([`says_lost`]).
fn ended(database: &DbError) -> bool {
    matches!(
        database.parsed_severity(),
        Some(Severity::Fatal | Severity::Panic)
    ) || says_lost(database.code().code())
}

/// Returns whether `code`, the database's, says by itself that the connection or its session is lost: one of class `08`, `57P01` or `57P02`.
fn says_lost(code: &str) -> bool {
    code.starts_with("08") || matches!(code, "57P01" | "57P02")
}

/// Returns why a connection is not verified, where `error` says so: the database offers no encryption, or rustls refused the connection, in the handshake or after it.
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
            Unverified::Tls {
                said: refused.to_string(),
            }
        },
    )
}

/// Returns what a driver's error that carries no database's code said, in the words of the one who said it: wherever its cause is the system's error, that error's words, which is how the driver carries the system's failures, rustls's refusals, a message that it could not encode and an answer that it could not read, and how a conversion of a value to or from a column's type carries a failure that it gives as the system's error; otherwise the driver's own, which name the kind of failure alone, so a cause of another type is not said. The conversions of the driver's own types write no value in their words, so no value is said where the values bound and read are of the driver's own types; a caller's own type whose conversion fails with the system's error has that error's words said, and with them whatever value it wrote there.
pub(crate) fn words(error: &Error) -> String {
    io_error(error).map_or_else(|| error.to_string(), ToString::to_string)
}

/// Returns the system's error that `error` carries, where it carries one.
fn io_error(error: &Error) -> Option<&io::Error> {
    error.source()?.downcast_ref::<io::Error>()
}
