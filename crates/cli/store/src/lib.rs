// SPDX-License-Identifier: Apache-2.0
//! A server's store, as its settings name it (settings §2): reached, its version read, and moved forward by the moves that a host hands it (versions §3), or refused with the reason that the command line gives (command line §5).
//!
//! [`migrate`] is what `kinegraph migrate` does of a store that SQLite keeps. A `memory` store is refused, since no other invocation reaches it. A `sqlite` store newer than the moves as its version is first read is refused through a connection that is given its busy time alone, so that it stays in the journal that it was in; one that becomes newer after that reading is refused as its moves find it, after its settings are given. Any other is opened where its file is there, and made where it is missing, with the folders above it; then each move past its version is made, as [`sqlite::forward`] makes them, and the opened connection is given back, with the version that was found, where there was a store, and the version that was left.
//!
//! [`served`] is what `kinegraph serve` does of such a store as it starts, before it listens: the store that a server serves, by the table of versions §3. A store at the build's version, or at the next, is served as it stands, and nothing is moved, in either mode. One that is older, or not there, is made and moved as `migrate` makes and moves it, by a server in development, and refused as `version` by one in production, which makes and moves nothing. One newer than the next is refused as `version` in either mode. Before that, a `sqlite` store that is there is held and its version first read through a connection that is given its busy time alone, so that a store that a server refuses as it holds it, as the other runner's (which the host judges, since the store's runner is runs' word), or as its version is first read stays in the journal that it was in, and is neither opened with its settings nor moved; one that it serves or moves is then opened with its settings, and its version read again, and one that changed between the two readings is judged by the second, after its settings are given. A `memory` store, which a server in development alone may have (settings §4), is made anew at each start and moved by every move, and has no version to read.
//!
//! [`Opened::further`] gives a further connection to the store that either opened, for another context's adapter, since a store is one database and each adapter keeps its own connection to it: a `sqlite` store's file is opened again, and a `memory` store is a database in memory that the connections of the process share by its name ([`SharedMemory`]), made anew at each start.
//!
//! The moves are the host's: one list, in their one order, each the text of its statements, and a store's version is how many of them it holds. So the version of the store that the build is at is the count of the moves.
//!
//! [`migrate_database`] is what `kinegraph migrate` does of a `postgres` store, and [`served_database`] what a server does of one as it starts: the same two, over the tables of one schema of a database, with that kind's own moves, as the head of the module `database` says. Every context's adapter shares the one pool of the connections to it, so nothing is opened again.
//!
//! What fails is one of the command line's two reasons of a store, `store_refused` with its `why`, or `store_unreachable`, a [`StoreRefusal`], which a host makes the program's refusal of that reason; [`refusal`] says which, for each way in which SQLite fails, and [`database_refusal`] for each in which Postgres does.

mod database;

use std::path::{Path, PathBuf};
use std::time::Duration;

use output::{MoveNotMade, ProgramRefusal, StoreRefused, StoreUnreachable};
use settings::{Mode, Store};
use sqlite::{
    Connection, Fault, SharedMemory, forward, make, open, open_unsettled, version, version_in,
    version_of,
};

pub use database::{TakenDatabase, database_refusal, migrate_database, served_database};

/// How long a connection to a `sqlite` store waits for a lock that another holds, such as that of another `migrate` that moves the same store, before the store is `in_use`.
pub const BUSY: Duration = Duration::from_secs(10);

/// Why a store is not reached or not moved: one of the command line's two reasons of a store, with its details (command line §5), and no other reason of the program's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoreRefusal {
    /// `store_refused`: the store is refused for the reason that `why` names.
    Refused(StoreRefused),
    /// `store_unreachable`: the store that the settings name does not answer.
    Unreachable(StoreUnreachable),
}

impl From<StoreRefusal> for ProgramRefusal {
    /// Returns the program's refusal of the store's reason, with the same details.
    fn from(refusal: StoreRefusal) -> Self {
        match refusal {
            StoreRefusal::Refused(refused) => Self::StoreRefused(refused),
            StoreRefusal::Unreachable(unreachable) => Self::StoreUnreachable(unreachable),
        }
    }
}

/// A store reached, and moved where it was to be: the connection opened on it, and the versions that were found and left.
#[derive(Debug)]
pub struct Opened {
    /// The connection to the store, still open.
    pub connection: Connection,
    /// The version that the store was found at, or none where no file was there as it was reached and no move had been made of it: the store was made here, as a store in memory always is. Where another made and moved it meanwhile, the version that the other left.
    pub found: Option<u32>,
    /// The version that the store was left at: the count of the moves where it was moved, or made; the version found where it is served as it stands, at the build's version or at the next.
    pub left: u32,
    /// What reaches the store again, for [`Opened::further`].
    reach: Reach,
}

impl Opened {
    /// Returns a further connection to the store that was opened, of either kind, for another context's adapter: a store is one database, and each context's adapter keeps its own connection to it. A `sqlite` store's file is opened again, with the same settings and busy time; a `memory` store is one database in memory that the connections of this process share, which lives while one of its connections is open, so the further connection reaches what this one reaches. A server's connections never wait on each other, for the reason that the doc of the server's runtime gives (`Listening` in `crates/hosts/kinegraph/src/serve.rs`).
    ///
    /// # Errors
    ///
    /// The refusal that [`refusal`] gives of what SQLite met as it opened the connection: among them `in_use` where another holds a `sqlite` store's file past the busy time, and `version` with no store's version where the file is no longer there.
    pub fn further(&self) -> Result<Connection, StoreRefusal> {
        let Reach {
            kept,
            busy,
            server_version: _,
        } = &self.reach;
        match kept {
            Kept::File(path) => open(path, *busy),
            Kept::Memory(shared) => shared.open(*busy),
        }
        .map_err(|fault| self.refusal(fault))
    }

    /// Returns the refusal of the store that was opened, of the build whose moves opened it, for `fault`, which a host met on it through a connection that it opened, as in a transaction of its own: the refusal that [`refusal`] gives with the store's own path, the file of a `sqlite` store, or, for a `memory` store, the name that SQLite gives a database in memory.
    #[must_use]
    pub fn refusal(&self, fault: Fault) -> StoreRefusal {
        let Reach {
            kept,
            busy: _,
            server_version,
        } = &self.reach;
        let path = match kept {
            Kept::File(path) => path.as_path(),
            Kept::Memory(_) => Path::new(IN_MEMORY),
        };
        refusal(fault, path, *server_version)
    }
}

/// What reaches a store that was opened again: where it is kept, how long a connection to it waits for a lock that another holds, and the version of the build, which a refusal names.
#[derive(Debug)]
struct Reach {
    /// Where the store is kept.
    kept: Kept,
    /// How long a connection waits for a lock that another holds.
    busy: Duration,
    /// The version of the build: the count of its moves.
    server_version: u32,
}

/// Where a store that was opened is kept.
#[derive(Debug)]
enum Kept {
    /// In the `sqlite` file at the path.
    File(PathBuf),
    /// In memory, in the one database that the connections of this process that open it share.
    Memory(SharedMemory),
}

/// Reaches the store that `store` names, makes it where it is missing, moves it forward by `moves` to the count of them, and returns it opened, with the version found and the version left (versions §3).
///
/// A store newer than the count of `moves` as its version is first read is refused through a connection that is given its busy time alone, so that it stays in the journal that it was in; one that becomes newer after that reading is refused as its moves find it, after its settings are given. A connection to its file waits `busy` for a lock that another holds. Each move past the store's version is made whole or not at all, and two that move one store at once make each move once, as [`sqlite::forward`] says; a store at the count of `moves` is left as it is.
///
/// # Errors
///
/// `store_refused` with `memory` where `store` is in memory, and otherwise the refusal that [`refusal`] gives of what SQLite met, among them `version` where the store is newer than the count of `moves`, and `not_moved` where a move was not made.
pub fn migrate(store: &Store, moves: &[&str], busy: Duration) -> Result<Opened, StoreRefusal> {
    let server_version = version_of(moves);
    let path = match store {
        Store::Memory => return Err(StoreRefusal::Refused(StoreRefused::Memory)),
        Store::Sqlite { data } => data,
    };
    let refused = |fault| refusal(fault, path, server_version);
    match version_in(path, busy) {
        Ok(found) if found > server_version => {
            return Err(refused(Fault::Newer {
                found,
                moves: server_version,
            }));
        }
        Ok(_) | Err(Fault::Missing) => {}
        Err(fault) => return Err(refused(fault)),
    }
    let (connection, reached) = made(path, busy).map_err(refused)?;
    let reach = Reach {
        kept: Kept::File(path.clone()),
        busy,
        server_version,
    };
    moved(connection, &reached, moves, reach).map_err(refused)
}

/// Reaches the store that `store` names, as a server in `mode` serves it as it starts, and returns it opened, with the version found and the version left (versions §3, its table).
///
/// - A store at the version of the build of `moves`, their count, or at the next, is served as it stands, in either mode, and nothing is moved.
/// - A store that is older, or not there, is made and moved by a server in development as [`migrate`] makes and moves it, and refused by one in production, which makes and moves nothing.
/// - A store newer than the next is refused, in either mode.
/// - A `memory` store is made anew, and moved by every move: it has no version to read, and no version is found.
///
/// A `sqlite` store that is there is first held, then read (command line §5, "Why a store is refused"), both through a connection that is given its busy time alone, so that a store refused at either stays in the journal that it was in, and is neither opened with its settings nor moved. *Holding* it, `holding` is handed that connection and says whether the store is refused there, as `other_runner` where the other runner has served it, or a fault of what SQLite met; it is handed none of a store newer than the next, since this build cannot read whether the other runner served such a store, so it finds nothing at holding, and reading refuses it as `version`; and none of a store that is not there, or in memory, which no runner has served. *Reading* it, its version is judged by the table above. A store that is served or moved is then opened with its settings, as [`migrate`] opens it, and its version is read again, which is judged by the same table: one that changed between the two readings is judged by the second, after its settings are given, and is held no more. A connection to its file waits `busy` for a lock that another holds.
///
/// # Errors
///
/// The refusal that `holding` gives; `version` where the store is at a version that the server does not serve, or where a server in production finds none, with the store's version where there is a store; and otherwise the refusal that [`refusal`] gives of what SQLite met, as holding it or as [`migrate`] answers it.
pub fn served(
    store: &Store,
    moves: &[&str],
    mode: Mode,
    busy: Duration,
    holding: impl FnOnce(&mut Connection) -> Result<Option<StoreRefused>, Fault>,
) -> Result<Opened, StoreRefusal> {
    let server_version = version_of(moves);
    let path = match store {
        Store::Memory => {
            let refused = |fault| refusal(fault, Path::new(IN_MEMORY), server_version);
            let (shared, connection) = SharedMemory::made(busy).map_err(refused)?;
            let reach = Reach {
                kept: Kept::Memory(shared),
                busy,
                server_version,
            };
            return moved(connection, &Reached::Missing, moves, reach).map_err(refused);
        }
        Store::Sqlite { data } => data,
    };
    let refused = |fault| refusal(fault, path, server_version);
    let unserved = |store_version| {
        StoreRefusal::Refused(StoreRefused::Version {
            server_version,
            store_version,
        })
    };
    let read = match open_unsettled(path, busy) {
        Ok(mut unsettled) => {
            let at = version(&unsettled).map_err(refused)?;
            if at <= server_version.saturating_add(1)
                && let Some(why) = holding(&mut unsettled).map_err(refused)?
            {
                return Err(StoreRefusal::Refused(why));
            }
            Some(at)
        }
        Err(Fault::Missing) => None,
        Err(fault) => return Err(refused(fault)),
    };
    match judged(mode, read, server_version) {
        Judged::Served | Judged::Moved => {}
        Judged::Unserved => return Err(unserved(read)),
    }
    let (connection, reached) = match mode {
        Mode::Development => made(path, busy),
        Mode::Production => open(path, busy).map(|connection| (connection, Reached::There)),
    }
    .map_err(refused)?;
    let at = version(&connection).map_err(refused)?;
    let reach = Reach {
        kept: Kept::File(path.clone()),
        busy,
        server_version,
    };
    match judged(mode, Some(at), server_version) {
        Judged::Served => Ok(Opened {
            connection,
            found: found(&reached, at),
            left: at,
            reach,
        }),
        Judged::Unserved => Err(unserved(Some(at))),
        Judged::Moved => moved(connection, &reached, moves, reach).map_err(refused),
    }
}

/// What a server does as it starts of a store, by versions §3's table.
enum Judged {
    /// The store is served as it stands.
    Served,
    /// The store is made where it is not there, and moved, then served.
    Moved,
    /// The store is refused as `version`.
    Unserved,
}

/// Returns what a server in `mode`, of a build at `server_version`, does as it starts of a store at `at`, or of one not there where `at` is none (versions §3, its table).
fn judged(mode: Mode, at: Option<u32>, server_version: u32) -> Judged {
    match (mode, at.map(|at| at.checked_sub(server_version))) {
        (Mode::Development | Mode::Production, Some(Some(0 | 1))) => Judged::Served,
        (Mode::Development | Mode::Production, Some(Some(_)))
        | (Mode::Production, Some(None) | None) => Judged::Unserved,
        (Mode::Development, Some(None) | None) => Judged::Moved,
    }
}

/// The name that SQLite gives a database in memory, which stands for a path in a refusal of one.
const IN_MEMORY: &str = ":memory:";

/// Opens the `sqlite` store in the file at `path`, and makes it where it is missing, with the folders above it; a connection waits `busy` for a lock that another holds. Returns the connection, and whether a file was there.
fn made(path: &Path, busy: Duration) -> Result<(Connection, Reached), Fault> {
    match open(path, busy) {
        Ok(connection) => Ok((connection, Reached::There)),
        Err(Fault::Missing) => make(path, busy).map(|connection| (connection, Reached::Missing)),
        Err(fault) => Err(fault),
    }
}

/// Makes each of `moves` past the version of the store that `connection` reaches, reached as `reached`, and returns it opened, with the version found and the version left, the count of `moves`, and `reach`, which reaches it again.
fn moved(
    mut connection: Connection,
    reached: &Reached,
    moves: &[&str],
    reach: Reach,
) -> Result<Opened, Fault> {
    let versions = forward(&mut connection, moves)?;
    Ok(Opened {
        connection,
        found: found(reached, versions.found),
        left: versions.left,
        reach,
    })
}

/// Whether a file was there as a store was reached.
enum Reached {
    /// A file was there, and was opened.
    There,
    /// No file was there, and one was made, or opened where another made it meanwhile; or the store is in memory, and was made anew.
    Missing,
}

/// Returns the version that a store reached as `reached` was found at, where the moves found it at `at`: none where no file was there and no move had been made of it, since the store was made here; otherwise `at`, which is the version that another left where it made and moved the store meanwhile.
const fn found(reached: &Reached, at: u32) -> Option<u32> {
    match (reached, at) {
        (Reached::Missing, 0) => None,
        (Reached::There | Reached::Missing, _) => Some(at),
    }
}

/// Returns the refusal of the `sqlite` store in the file at `path`, of a build at `server_version`, for what SQLite met there (command line §5). The path is cut as a text that the caller gave (command line §10).
///
/// - A file that is missing, which only a reading that makes none meets, is `version` with no store's version, as a server in production that finds none is refused.
/// - A file that the system refuses to make, or a folder above it, is `not_made`.
/// - A file that is not a SQLite database, or that SQLite finds damaged, is `not_a_store`; so is one whose version is below 0, which no move writes, so that no build of these moves wrote the file.
/// - A file whose reading or writing the system refuses is `not_admitted`, and so is one that does not keep a setting that its connection is given, with that setting.
/// - A lock that another holds past the busy time is `in_use`.
/// - A version past the count of the moves is `version`, with the version found.
/// - A move that SQLite refused for what a statement of it says or for what the store holds, and one after which a row references no row, is `not_moved`, with the version at which it was begun, and what SQLite said or the table of that row.
/// - Any other failure of SQLite, in a move or outside one, is `store_unreachable`, with what SQLite said.
#[must_use]
pub fn refusal(fault: Fault, path: &Path, server_version: u32) -> StoreRefusal {
    let path = || cli_runtime::cut_path(path);
    let refused = match fault {
        Fault::Missing => StoreRefused::Version {
            server_version,
            store_version: None,
        },
        Fault::Unmade => StoreRefused::NotMade { path: path() },
        Fault::NotADatabase | Fault::BelowZero { found: _ } => {
            StoreRefused::NotAStore { path: path() }
        }
        Fault::Refused => StoreRefused::NotAdmitted {
            path: path(),
            setting: None,
        },
        Fault::Unsettled { setting, found: _ } => StoreRefused::NotAdmitted {
            path: path(),
            setting: Some(setting),
        },
        Fault::Busy => StoreRefused::InUse,
        Fault::Newer { found, moves: _ } => StoreRefused::Version {
            server_version,
            store_version: Some(found),
        },
        Fault::Unmoved { at, said } => StoreRefused::NotMoved {
            server_version,
            store_version: at,
            cause: MoveNotMade::Refused { said },
        },
        Fault::Dangling { at, table } => StoreRefused::NotMoved {
            server_version,
            store_version: at,
            cause: MoveNotMade::Dangling { table },
        },
        Fault::Failed { said } => {
            return StoreRefusal::Unreachable(StoreUnreachable {
                why: said,
                sqlstate: None,
            });
        }
    };
    StoreRefusal::Refused(refused)
}

#[cfg(test)]
mod tests {
    use super::{Reached, found};

    /// A store is said to have been found at no version only where no file was there and no move had been made of it; otherwise at the version that the moves found.
    ///
    /// Scenario: the version found is asked for a file that was there and one that was missing, each where the moves found version 0 and version 1.
    ///
    /// Expected behavior:
    /// - a file that was there was found at 0, and at 1;
    /// - a file that was missing and at 0 was made here, and was found at no version;
    /// - a file that was missing and at 1 was made and moved by another meanwhile, and was found at 1.
    #[test]
    fn a_store_is_found_at_no_version_only_where_it_was_made_here() {
        assert_eq!(
            [
                found(&Reached::There, 0),
                found(&Reached::There, 1),
                found(&Reached::Missing, 0),
                found(&Reached::Missing, 1),
            ],
            [Some(0), Some(1), None, Some(1)]
        );
    }
}
