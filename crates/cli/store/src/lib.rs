// SPDX-License-Identifier: Apache-2.0
//! A server's store, as its settings name it (settings §2): reached, its version read, and moved forward by the moves that a host hands it (versions §3), or refused with the reason that the command line gives (command line §5).
//!
//! [`migrate`] is what `kinegraph migrate` does of a store. A `memory` store is refused, since no other invocation reaches it. A `sqlite` store newer than the moves as its version is first read is refused through a connection that is given no setting, so that it stays in the journal that it was in; one that becomes newer after that reading is refused as its moves find it, after its settings are given. Any other is opened where its file is there, and made where it is missing, with the folders above it; then each move past its version is made, as [`sqlite::forward`] makes them, and the opened connection is given back, with the version that was found, where there was a store, and the version that was left.
//!
//! [`served`] is what `kinegraph serve` does of its store as it starts, before it listens: the store that a server serves, by the table of versions §3. A store at the build's version, or at the next, is served as it stands, and nothing is moved, in either mode. One that is older, or not there, is made and moved as `migrate` makes and moves it, by a server in development, and refused as `version` by one in production, which makes and moves nothing. One newer than the next is refused as `version` in either mode. A store that a server refuses as its version is first read is refused through a connection that is given no setting, so that it stays in the journal that it was in; one that it serves or moves is then opened with its settings, and its version read again, and one that changed between the two readings is judged by the second, after its settings are given. A store that another build moves past the moves as it is moved is judged again by the table, by the version that the moves meet, as a start a moment later would judge it. A `memory` store, which a server in development alone may have (settings §4), is made anew at each start and moved by every move, and has no version to read.
//!
//! The moves are the host's: one list, in their one order, each the text of its statements, and a store's version is how many of them it holds. So the version of the store that the build is at is the count of the moves.
//!
//! What fails is one of the command line's two reasons of a store, `store_refused` with its `why`, or `store_unreachable`, a [`StoreRefusal`], which a host makes the program's refusal of that reason; [`refusal`] says which, for each way in which SQLite fails.

use std::path::Path;
use std::time::Duration;

use output::{MoveNotMade, ProgramRefusal, StoreRefused, StoreUnreachable};
use settings::{Mode, Store};
use sqlite::{
    Connection, Fault, Moved, forward, make, memory, open, version, version_in, version_of,
};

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
}

/// Reaches the store that `store` names, makes it where it is missing, moves it forward by `moves` to the count of them, and returns it opened, with the version found and the version left (versions §3).
///
/// A store newer than the count of `moves` as its version is first read is refused through a connection that is given no setting, so that it stays in the journal that it was in; one that becomes newer after that reading is refused as its moves find it, after its settings are given. A connection to its file waits `busy` for a lock that another holds. Each move past the store's version is made whole or not at all, and two that move one store at once make each move once, as [`sqlite::forward`] says; a store at the count of `moves` is left as it is.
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
    moved(connection, &reached, moves).map_err(refused)
}

/// Reaches the store that `store` names, as a server in `mode` serves it as it starts, and returns it opened, with the version found and the version left (versions §3, its table).
///
/// - A store at the version of the build of `moves`, their count, or at the next, is served as it stands, in either mode, and nothing is moved.
/// - A store that is older, or not there, is made and moved by a server in development as [`migrate`] makes and moves it, and refused by one in production, which makes and moves nothing.
/// - A store newer than the next is refused, in either mode.
/// - A `memory` store is made anew, and moved by every move: it has no version to read, and no version is found.
///
/// The version of a `sqlite` store is read first, through a connection that is given no setting, so that a store refused at that reading stays in the journal that it was in. A store that is served or moved is then opened with its settings, as [`migrate`] opens it, and its version is read again, which is judged by the same table: one that changed between the two readings is judged by the second, after its settings are given. Where another build moves the store past `moves` as it is moved, the version that the moves meet is judged again by the table, so that a store at the next version is served as it stands, found and left at it, as a start a moment later would serve it. A connection to its file waits `busy` for a lock that another holds.
///
/// # Errors
///
/// `version` where the store is at a version that the server does not serve, or where a server in production finds none, with the store's version where there is a store; and otherwise the refusal that [`refusal`] gives of what SQLite met, as [`migrate`] answers it.
pub fn served(
    store: &Store,
    moves: &[&str],
    mode: Mode,
    busy: Duration,
) -> Result<Opened, StoreRefusal> {
    let server_version = version_of(moves);
    let path = match store {
        Store::Memory => {
            let refused = |fault| refusal(fault, Path::new(IN_MEMORY), server_version);
            let connection = memory().map_err(refused)?;
            return moved(connection, &Reached::Missing, moves).map_err(refused);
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
    let read = match version_in(path, busy) {
        Ok(at) => Some(at),
        Err(Fault::Missing) => None,
        Err(fault) => return Err(refused(fault)),
    };
    match judged(mode, read, server_version) {
        Judged::Served | Judged::Moved => {}
        Judged::Unserved => return Err(unserved(read)),
    }
    let (mut connection, reached) = match mode {
        Mode::Development => made(path, busy),
        Mode::Production => open(path, busy).map(|connection| (connection, Reached::There)),
    }
    .map_err(refused)?;
    let at = version(&connection).map_err(refused)?;
    match judged(mode, Some(at), server_version) {
        Judged::Served => Ok(served_at(connection, &reached, at)),
        Judged::Unserved => Err(unserved(Some(at))),
        Judged::Moved => match settled(mode, forward(&mut connection, moves), server_version) {
            Settled::Moved(versions) => Ok(opened(connection, &reached, versions)),
            Settled::Served(at) => Ok(served_at(connection, &reached, at)),
            Settled::Refused(fault) => Err(refused(fault)),
        },
    }
}

/// Returns the store that `connection` reaches, reached as `reached`, served as it stands at `at`: found at `at`, or at none where it was made here, and left at `at`.
fn served_at(connection: Connection, reached: &Reached, at: u32) -> Opened {
    Opened {
        connection,
        found: found(reached, at),
        left: at,
    }
}

/// What a server does of a store that it moves as it starts, by what the moves met.
#[derive(Debug, PartialEq, Eq)]
enum Settled {
    /// The moves were made, from the version found to the version left.
    Moved(Moved),
    /// The moves met the store at this version, past them, where another build moved it meanwhile, and the table serves it there as it stands.
    Served(u32),
    /// The moves met the fault, which refuses the store.
    Refused(Fault),
}

/// Returns what a server in `mode`, of a build at `server_version`, does of a store whose moves answered `moved` (versions §3, its table): a store that the moves met past them, which another build moved meanwhile, is judged again by the table, as a start a moment later would judge it, and served as it stands where the table serves it; every other fault refuses it.
fn settled(mode: Mode, moved: Result<Moved, Fault>, server_version: u32) -> Settled {
    match moved {
        Ok(versions) => Settled::Moved(versions),
        Err(newer @ Fault::Newer { found, moves: _ }) => {
            match judged(mode, Some(found), server_version) {
                Judged::Served => Settled::Served(found),
                Judged::Moved | Judged::Unserved => Settled::Refused(newer),
            }
        }
        Err(fault) => Settled::Refused(fault),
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

/// Makes each of `moves` past the version of the store that `connection` reaches, reached as `reached`, and returns it opened, with the version found and the version left: the count of `moves`.
fn moved(mut connection: Connection, reached: &Reached, moves: &[&str]) -> Result<Opened, Fault> {
    let versions = forward(&mut connection, moves)?;
    Ok(opened(connection, reached, versions))
}

/// Returns the store that `connection` reaches, reached as `reached`, opened with the versions that its moves found and left.
fn opened(connection: Connection, reached: &Reached, versions: Moved) -> Opened {
    Opened {
        connection,
        found: found(reached, versions.found),
        left: versions.left,
    }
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

/// Returns the refusal of the `sqlite` store in the file at `path`, of a build at `server_version`, for what SQLite met there (command line §5).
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
    let path = || path.display().to_string();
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
            cause: MoveNotMade::Failed { said },
        },
        Fault::Dangling { at, table } => StoreRefused::NotMoved {
            server_version,
            store_version: at,
            cause: MoveNotMade::Dangling { table },
        },
        Fault::Failed { said } => return StoreRefusal::Unreachable(StoreUnreachable { why: said }),
    };
    StoreRefusal::Refused(refused)
}

#[cfg(test)]
mod tests {
    use settings::Mode;
    use sqlite::{Fault, Moved};

    use super::{Reached, Settled, found, settled};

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

    /// What a server's moves meet is judged again by versions §3's table where another build moved the store past them meanwhile, and refuses the store otherwise, as it is.
    ///
    /// Scenario: for a build at 2, the answers of its moves are settled by a server in development and by one in production: the moves made from 0 to 2; the store met at 3, and at 4, where another build moved it; and a lock held past the busy time, and a row that references no row, met at 0.
    ///
    /// Expected behavior:
    /// - in either mode, the moves made are moved, from 0 to 2;
    /// - in either mode, a store met at 3, the next version, is served as it stands at 3;
    /// - in either mode, a store met at 4 is refused as newer, with 4 found;
    /// - each other fault refuses the store as itself.
    #[test]
    fn what_the_moves_meet_is_judged_again_by_the_table_where_another_build_moved_the_store() {
        let newer = |found| Fault::Newer { found, moves: 2 };
        let dangling = Fault::Dangling {
            at: 0,
            table: "child".to_owned(),
        };
        for mode in [Mode::Development, Mode::Production] {
            assert_eq!(
                [
                    settled(mode, Ok(Moved { found: 0, left: 2 }), 2),
                    settled(mode, Err(newer(3)), 2),
                    settled(mode, Err(newer(4)), 2),
                    settled(mode, Err(Fault::Busy), 2),
                    settled(mode, Err(dangling.clone()), 2),
                ],
                [
                    Settled::Moved(Moved { found: 0, left: 2 }),
                    Settled::Served(3),
                    Settled::Refused(newer(4)),
                    Settled::Refused(Fault::Busy),
                    Settled::Refused(dangling.clone()),
                ],
                "{mode:?}"
            );
        }
    }
}
