// SPDX-License-Identifier: Apache-2.0
//! The refusal of each way in which Postgres fails, by the rows of command line §5 that name a `postgres` store. No database is reached.

use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::time::Duration;

use kinegraph_store::{StoreRefusal, database_refusal};
use output::{MoveNotMade, StoreRefused};
use postgres::{Fault, Unverified};
use settings::{Encryption, Postgres};

use crate::database::unreachable;

/// Returns a `postgres` store on `host`, in the schema `schema`.
fn store(host: &str, schema: &str) -> Postgres {
    Postgres {
        user: "kinegraph".to_owned(),
        host: host.to_owned(),
        port: 5432,
        database: "flows".to_owned(),
        encryption: Encryption::Verified { ca: None },
        password_file: None,
        schema: schema.to_owned(),
        pool: NonZeroUsize::MIN,
        timeout: Duration::from_secs(10),
    }
}

/// Holds each fault of `cases`, of a store on `db.example` in the schema `flows` and a build at 2, to the refusal beside it.
fn held(cases: impl IntoIterator<Item = (Fault, StoreRefusal)>) {
    for (fault, expected) in cases {
        let named = format!("{fault:?}");
        assert_eq!(
            database_refusal(fault, &store("db.example", "flows"), 2),
            expected,
            "{named}"
        );
    }
}

/// A database that does not answer, or not for now, and what fails for a cause that no other row names, is `store_unreachable`, with the database's code where it gave one, and what was said; or, where the database does not answer in time or cannot serve for now, one sentence of the program's.
///
/// Scenario: a store is refused for a connection that is lost, a session that the database ended with a code, a file of the password and one of certificates that cannot be read, a limit that passed, a database that has as many connections as it takes, and a statement that failed with a code, and with none.
///
/// Expected behavior:
/// - each is `store_unreachable`: the first with what was said and no code, the second with what was said and its code, and the two files with what was said and no code;
/// - the limit with the sentence that names `store.timeout`, and no code; the full database with the sentence that the database cannot serve for now, and its code;
/// - the last two with what was said, and the code where there is one.
#[test]
fn what_postgres_does_not_answer_is_a_store_that_is_unreachable() {
    let said = || "said".to_owned();
    held([
        (
            Fault::Unreachable {
                sqlstate: None,
                said: said(),
            },
            unreachable("said", None),
        ),
        (
            Fault::Unreachable {
                sqlstate: Some("57P01".to_owned()),
                said: said(),
            },
            unreachable("said", Some("57P01")),
        ),
        (
            Fault::PasswordUnread { said: said() },
            unreachable("said", None),
        ),
        (
            Fault::RootsUnread { said: said() },
            unreachable("said", None),
        ),
        (
            Fault::Waited,
            unreachable(
                "The database did not answer within the time that `store.timeout` gives.",
                None,
            ),
        ),
        (
            Fault::CannotServe {
                sqlstate: "53300".to_owned(),
            },
            unreachable(
                "The database answers that it cannot serve for now.",
                Some("53300"),
            ),
        ),
        (
            Fault::Failed {
                sqlstate: Some("53100".to_owned()),
                said: said(),
            },
            unreachable("said", Some("53100")),
        ),
        (
            Fault::Failed {
                sqlstate: None,
                said: said(),
            },
            unreachable("said", None),
        ),
    ]);
}

/// Each way in which a database that answers refuses a store is the `why` of the row of command line §5 that names it, with the keys that the row gives a `postgres` store, and with nothing that the database said where the row has no key for it.
///
/// Scenario: a store is refused for a database that offers no encryption, a certificate that is not verified, one of another name, and TLS that is refused for another cause; for a refused connection, a lock, a schema that is not made, one that is no store, a version past the moves, and a move that is not made.
///
/// Expected behavior:
/// - the first four are `not_verified` with the host;
/// - the others are `not_admitted` and `in_use` with the code, `not_made` and `not_a_store` with the schema, `version` with both versions, and `not_moved` with both versions and what the database said.
#[test]
fn what_postgres_refuses_is_the_command_line_s_refusal_of_it() {
    let said = || "said".to_owned();
    let schema = || "flows".to_owned();
    let not_verified = |why| {
        let host = "db.example".to_owned();
        (Fault::Unverified(why), StoreRefused::NotVerified { host })
    };
    let sqlstate = |code: &str| code.to_owned();
    let cases = [
        not_verified(Unverified::NoEncryption),
        not_verified(Unverified::Certificate { said: said() }),
        not_verified(Unverified::Name),
        not_verified(Unverified::Handshake { said: said() }),
        (
            Fault::Refused {
                sqlstate: sqlstate("28P01"),
                said: said(),
            },
            StoreRefused::DatabaseNotAdmitted {
                sqlstate: sqlstate("28P01"),
            },
        ),
        (
            Fault::Locked {
                sqlstate: sqlstate("55P03"),
            },
            StoreRefused::DatabaseInUse {
                sqlstate: sqlstate("55P03"),
            },
        ),
        (
            Fault::Unmade {
                sqlstate: sqlstate("42501"),
                said: said(),
            },
            StoreRefused::SchemaNotMade { schema: schema() },
        ),
        (
            Fault::NotAStore,
            StoreRefused::SchemaNotAStore { schema: schema() },
        ),
        (
            Fault::Newer { found: 3, moves: 2 },
            StoreRefused::Version {
                server_version: 2,
                store_version: Some(3),
            },
        ),
        (
            Fault::Unmoved {
                at: 1,
                sqlstate: sqlstate("42P07"),
                said: said(),
            },
            StoreRefused::NotMoved {
                server_version: 2,
                store_version: 1,
                cause: MoveNotMade::Refused { said: said() },
            },
        ),
    ];
    held(cases.map(|(fault, refused)| (fault, StoreRefusal::Refused(refused))));
}

/// The host and the schema of a store are cut where its refusal holds them, as texts that the caller gave (command line §10).
///
/// Scenario: a store on a host whose name is 200 characters long, in a schema whose name is, is refused as not verified, as not made and as no store.
///
/// Expected behavior:
/// - each refusal holds the first 128 characters of the name, followed by `…`.
#[test]
fn a_long_host_and_a_long_schema_are_cut_where_the_refusal_holds_them() {
    let store = store(&"h".repeat(200), &"s".repeat(200));
    let cut = |letter: &str| format!("{}…", letter.repeat(128));

    let refusals = [
        Fault::Unverified(Unverified::Name),
        Fault::Unmade {
            sqlstate: "42501".to_owned(),
            said: "said".to_owned(),
        },
        Fault::NotAStore,
    ]
    .map(|fault| database_refusal(fault, &store, 2));

    assert_eq!(
        refusals,
        [
            StoreRefused::NotVerified { host: cut("h") },
            StoreRefused::SchemaNotMade { schema: cut("s") },
            StoreRefused::SchemaNotAStore { schema: cut("s") },
        ]
        .map(StoreRefusal::Refused)
    );
}

/// The path of a store's file of certificates is cut within what was met at that file, as a text that the caller gave (command line §10), and the rest of what was met is whole.
///
/// Scenario: a store that is to be verified by a file whose path is 200 characters long is refused for three texts of what was met there: that it holds no certificate and that it is not in PEM, which open with the path, and that it is not there, which ends with the path in quotes.
///
/// Expected behavior:
/// - each refusal is `store_unreachable` with that text, in which the first 128 characters of the path, followed by `…`, stand in the path's place.
#[test]
fn a_long_path_of_certificates_is_cut_within_what_was_met_there() {
    let path = format!("/{}", "c".repeat(199));
    let cut = format!("/{}…", "c".repeat(127));
    let store = Postgres {
        encryption: Encryption::Verified {
            ca: Some(PathBuf::from(&path)),
        },
        ..store("db.example", "flows")
    };

    let refusals = [
        format!("{path} holds no certificate"),
        format!("{path} is not a file of certificates in PEM"),
        format!("it is not there at '{path}'"),
    ]
    .map(|said| database_refusal(Fault::RootsUnread { said }, &store, 2));

    assert_eq!(
        refusals,
        [
            unreachable(&format!("{cut} holds no certificate"), None),
            unreachable(&format!("{cut} is not a file of certificates in PEM"), None),
            unreachable(&format!("it is not there at '{cut}'"), None),
        ]
    );
}
