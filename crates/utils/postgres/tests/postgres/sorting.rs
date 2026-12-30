// SPDX-License-Identifier: Apache-2.0
//! What fails is sorted into its case: by the database's real answer where a test can make one, and by the code alone, raised by a statement, for the rest; in a move and outside one.

use std::net::TcpListener;
use std::num::NonZeroUsize;

use kinegraph_postgres::{Database, Fault, NotCommitted, Pool, fault};

use crate::place::{database, moving, plain, run, said_to};
use crate::relay::{Way, relayed};

/// Returns a statement that raises an error with the code `sqlstate` and the words `raised`.
fn raising(sqlstate: &str) -> String {
    format!("DO $$ BEGIN RAISE EXCEPTION 'raised' USING ERRCODE = '{sqlstate}'; END $$")
}

/// A lock that is not to be had is `Locked`, with the database's code.
///
/// Scenario: a connection of a pool of its own locks a table and holds it; another connection, in a write that waits for a lock no more than 50 milliseconds, locks the same table.
///
/// Expected behavior:
/// - the second is `Locked`, with `55P03`.
#[test]
fn a_lock_that_is_not_to_be_had_is_locked() {
    let Some(tests) = database("locked") else {
        return;
    };
    let table = tests.schema.table("kept");

    let refused = run(async {
        let pool = Pool::new(&tests).unwrap();
        let holder = Pool::new(&tests).unwrap();
        said_to(&pool, &[&format!("CREATE TABLE {table} (k integer)")]).await;
        let (lock, _) = holder
            .take()
            .await
            .unwrap()
            .write()
            .send(&[plain(&format!("LOCK TABLE {table}"))])
            .await
            .unwrap();
        let refused = pool
            .take()
            .await
            .unwrap()
            .write()
            .commit(&[
                plain("SET LOCAL lock_timeout = '50ms'"),
                plain(&format!("LOCK TABLE {table}")),
            ])
            .await
            .map(drop);
        lock.rollback().await.unwrap();
        refused.map_err(NotCommitted::into_fault)
    });

    assert_eq!(
        refused,
        Err(Fault::Locked {
            sqlstate: "55P03".to_owned()
        })
    );
}

/// Each code that a case names is sorted into that case, and any other code is `Failed` with it.
///
/// Scenario: for each code, a statement that raises an error with it is committed on a connection of its own.
///
/// Expected behavior:
/// - `57P03` and `53300` are `CannotServe`;
/// - `55P03` and `40P01` are `Locked`;
/// - `28P01`, `28000`, `3D000`, `42501` and `08004` are `Refused`, with the words raised;
/// - `08006`, `57P01` and `57P02` are `Unreachable`, with the code and the words raised;
/// - `22012`, `23505` and `53100` are `Failed`, with the code.
#[test]
fn each_code_is_sorted_into_its_case() {
    let Some(tests) = database("codes") else {
        return;
    };
    let said = || "raised".to_owned();
    let failed = |sqlstate: &str| Fault::Failed {
        sqlstate: Some(sqlstate.to_owned()),
        said: said(),
    };
    let refused = |sqlstate: &str| Fault::Refused {
        sqlstate: sqlstate.to_owned(),
        said: said(),
    };
    let unreachable = |sqlstate: &str| Fault::Unreachable {
        sqlstate: Some(sqlstate.to_owned()),
        said: said(),
    };
    let cases = [
        (
            "57P03",
            Fault::CannotServe {
                sqlstate: "57P03".to_owned(),
            },
        ),
        (
            "53300",
            Fault::CannotServe {
                sqlstate: "53300".to_owned(),
            },
        ),
        (
            "55P03",
            Fault::Locked {
                sqlstate: "55P03".to_owned(),
            },
        ),
        (
            "40P01",
            Fault::Locked {
                sqlstate: "40P01".to_owned(),
            },
        ),
        ("28P01", refused("28P01")),
        ("28000", refused("28000")),
        ("3D000", refused("3D000")),
        ("42501", refused("42501")),
        ("08004", refused("08004")),
        ("08006", unreachable("08006")),
        ("57P01", unreachable("57P01")),
        ("57P02", unreachable("57P02")),
        ("22012", failed("22012")),
        ("23505", failed("23505")),
        ("53100", failed("53100")),
    ];

    let sorted = run(async {
        let pool = Pool::new(&tests).unwrap();
        let mut sorted = Vec::new();
        for (sqlstate, _) in &cases {
            let raised = pool
                .take()
                .await
                .unwrap()
                .write()
                .commit(&[plain(&raising(sqlstate))])
                .await
                .map(drop);
            sorted.push(raised.map_err(NotCommitted::into_fault));
        }
        sorted
    });

    for ((sqlstate, expected), sorted) in cases.into_iter().zip(sorted) {
        assert_eq!(sorted, Err(expected), "{sqlstate}");
    }
}

/// In a move, a statement that the database refuses for what it says or for what the store holds is `Unmoved`, and one that fails for another cause is that cause's case, as outside a move.
///
/// Scenario: for each code, a store in an empty schema is moved by one move that raises an error with it.
///
/// Expected behavior:
/// - one code of each class that says what a statement says or what the store holds, `03000`, `09000`, `0A000`, `0B000`, `0F001`, `0LP01`, `0P000`, `0Z000`, `20000`, `21000`, `22012`, `23505`, `24000`, `25001`, `26000`, `27000`, `2BP01`, `2D000`, `2F005`, `34000`, `38001`, `39P01`, `3B001`, `3F000`, `42P07`, `44000`, `54001`, `P0001`, and both a new enumeration value used before its commit (`55P04`) and a sequence's value not yet taken (`55000`), is `Unmoved` at 0, with the code;
/// - a cancelled statement (`57014`), a transaction that could not be serialized (`40001`), an operator's intervention (`57000`), a dropped database (`57P04`), a session's time out (`25P03`), a server that serves no write (`25006`), a lack of room, of memory or the database's own failure (`53100`, `58030`, `XX000`), a file of the server's settings (`F0000`), a snapshot that is too old (`72000`) and a foreign server's failure (`HV000`) are `Failed`, with the code, raised as errors and not as the end of a session;
/// - `55P03` is `Locked`, `42501` `Refused` and `57P03` `CannotServe`.
#[test]
fn in_a_move_a_refused_statement_is_unmoved_and_other_causes_are_their_own() {
    let Some(mut tests) = database("movecodes") else {
        return;
    };
    tests.connections = NonZeroUsize::MIN;
    let unmoved = |sqlstate: &str| Fault::Unmoved {
        at: 0,
        sqlstate: sqlstate.to_owned(),
        said: "raised".to_owned(),
    };
    let failed = |sqlstate: &str| Fault::Failed {
        sqlstate: Some(sqlstate.to_owned()),
        said: "raised".to_owned(),
    };
    let refusals = [
        "03000", "09000", "0A000", "0B000", "0F001", "0LP01", "0P000", "0Z000", "20000", "21000",
        "22012", "23505", "24000", "25001", "26000", "27000", "2BP01", "2D000", "2F005", "34000",
        "38001", "39P01", "3B001", "3F000", "42P07", "44000", "54001", "P0001", "55P04", "55000",
    ];
    let others = [
        "57014", "40001", "57000", "57P04", "25P03", "25006", "53100", "58030", "XX000", "F0000",
        "72000", "HV000",
    ];
    let named = [
        (
            "55P03",
            Fault::Locked {
                sqlstate: "55P03".to_owned(),
            },
        ),
        (
            "42501",
            Fault::Refused {
                sqlstate: "42501".to_owned(),
                said: "raised".to_owned(),
            },
        ),
        (
            "57P03",
            Fault::CannotServe {
                sqlstate: "57P03".to_owned(),
            },
        ),
    ];
    let cases: Vec<(&str, Fault)> = refusals
        .into_iter()
        .map(|sqlstate| (sqlstate, unmoved(sqlstate)))
        .chain(
            others
                .into_iter()
                .map(|sqlstate| (sqlstate, failed(sqlstate))),
        )
        .chain(named)
        .collect();

    let sorted = run(async {
        let pool = Pool::new(&tests).unwrap();
        let mut sorted = Vec::new();
        for (sqlstate, _) in &cases {
            sorted.push(moving(&pool, &tests.schema, &[&raising(sqlstate)]).await);
        }
        sorted
    });

    for ((sqlstate, expected), sorted) in cases.into_iter().zip(sorted) {
        assert_eq!(sorted, Err(expected), "{sqlstate}");
    }
}

/// A database that nothing answers for is `Unreachable`, in the system's words, and one that answers that the database is not there is `Refused` with its code, each as the connection is made.
///
/// Scenario: a connection is taken from where nothing listens, a port that the test held and let go; and one to the tests' server, naming a database that is not there.
///
/// Expected behavior:
/// - the first is `Unreachable`, with no code, and says what the system said, that the connection was refused, and not the driver's name for the kind of failure;
/// - the second is `Refused`, with `3D000`.
#[test]
fn a_connection_that_cannot_be_made_is_sorted_by_what_it_met() {
    let Some(tests) = database("connecting") else {
        return;
    };
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let nowhere = Database {
        host: "127.0.0.1".to_owned(),
        port,
        ..tests.clone()
    };
    let missing = Database {
        name: tests.schema.name().to_owned(),
        ..tests.clone()
    };

    let (unreached, refused) = run(async {
        let unreached = Pool::new(&nowhere).unwrap().take().await.map(drop);
        let refused = Pool::new(&missing).unwrap().take().await.map(drop);
        (unreached, refused)
    });

    assert!(
        matches!(&unreached, Err(Fault::Unreachable { sqlstate: None, said }) if said.starts_with("Connection refused (os error ")),
        "{unreached:?}"
    );
    assert!(
        matches!(&refused, Err(Fault::Refused { sqlstate, said: _ }) if sqlstate == "3D000"),
        "{refused:?}"
    );
}

/// A database that takes no connections refuses one as it is made, and the fault is `Refused`, with the database's own code and words.
///
/// Scenario: a connection is taken to the tests' server, naming `template0`, which takes none on any server.
///
/// Expected behavior:
/// - it is `Refused`, with `55000`, and what it says names the database.
#[test]
fn a_database_that_takes_no_connections_is_refused_with_its_code() {
    let Some(tests) = database("notaking") else {
        return;
    };
    let closed = Database {
        name: "template0".to_owned(),
        ..tests.clone()
    };

    let taken = run(async { Pool::new(&closed).unwrap().take().await.map(drop) });

    assert!(
        matches!(&taken, Err(Fault::Refused { sqlstate, said }) if sqlstate == "55000" && said.contains("template0")),
        "{taken:?}"
    );
}

/// An answer with a code to a connection that is made is sorted by its code alone, whatever its severity: it is `Refused`, but where the code says that the database cannot serve for now, that a lock is not to be had, or that the connection or its session is lost.
///
/// Scenario: a connection is taken to the tests' server, naming a database that is not there; then, for each code, and for each of the severities `FATAL` and `ERROR`, one is taken through a relay that puts both in the place of those that the server answered.
///
/// Expected behavior:
/// - `57P03` and `53300` are `CannotServe`, and `55P03` and `40P01` are `Locked`;
/// - `08006`, `08P01`, `57P01` and `57P02` are `Unreachable`, with the code;
/// - `08004`, `28000`, `42501`, `42704`, `3F000`, `53100`, `57P05` and `XX000` are `Refused`, with the code;
/// - each that says words says those of the server, and each code is sorted alike under both severities.
#[test]
fn an_answer_to_a_connection_that_is_made_is_sorted_by_its_code_alone() {
    let Some(tests) = database("answered") else {
        return;
    };
    let missing = Database {
        name: tests.schema.name().to_owned(),
        ..tests.clone()
    };
    let codes = [
        "57P03", "53300", "55P03", "40P01", "08006", "08P01", "57P01", "57P02", "08004", "28000",
        "42501", "42704", "3F000", "53100", "57P05", "XX000",
    ];

    let (plainly, answers) = run(async {
        let plainly = Pool::new(&missing).unwrap().take().await.map(drop);
        let mut answers = Vec::new();
        for code in codes {
            for severity in ["FATAL", "ERROR"] {
                let told = Pool::new(&retold(&missing, severity, code)).unwrap();
                answers.push((code, severity, told.take().await.map(drop)));
            }
        }
        (plainly, answers)
    });

    let Err(Fault::Refused { sqlstate: _, said }) = plainly else {
        panic!("{plainly:?}");
    };
    for (code, severity, answer) in answers {
        let (sqlstate, said) = (code.to_owned(), said.clone());
        let expected = match code {
            "57P03" | "53300" => Fault::CannotServe { sqlstate },
            "55P03" | "40P01" => Fault::Locked { sqlstate },
            "08006" | "08P01" | "57P01" | "57P02" => Fault::Unreachable {
                sqlstate: Some(sqlstate),
                said,
            },
            _ => Fault::Refused { sqlstate, said },
        };
        assert_eq!(answer, Err(expected), "{severity} {code}");
    }
}

/// Returns `missing`, a database that is not there, as it is reached through a relay that puts `severity` and `code`, of five characters each, in the place of those with which the server answers that it is not.
fn retold(missing: &Database, severity: &'static str, code: &'static str) -> Database {
    let answer = b"VFATAL\0C3D000\0";
    relayed(missing, move |way, piece| {
        let at = piece
            .windows(answer.len())
            .position(|bytes| bytes == answer);
        if let (Way::Answered, Some(at)) = (way, at) {
            piece[at + 1..at + 6].copy_from_slice(severity.as_bytes());
            piece[at + 8..at + 13].copy_from_slice(code.as_bytes());
        }
    })
}

/// A statement whose text the driver cannot encode, one that holds a NUL, is `Failed`, with no code: the driver met it on this side, before anything was sent.
///
/// Scenario: a read commits a text that holds a NUL.
///
/// Expected behavior:
/// - it is `Failed`, with no code.
#[test]
fn a_text_that_cannot_be_encoded_is_failed_with_no_code() {
    let Some(tests) = database("encoding") else {
        return;
    };

    let read = run(async {
        let pool = Pool::new(&tests).unwrap();
        pool.take()
            .await
            .unwrap()
            .read()
            .commit(&[plain("SELECT 'a\0b'")])
            .await
            .map(drop)
            .map_err(NotCommitted::into_fault)
    });

    assert!(
        matches!(
            read,
            Err(Fault::Failed {
                sqlstate: None,
                said: _
            })
        ),
        "{read:?}"
    );
}

/// A connection that the driver cannot ask for, since the user's name holds a NUL, is `Failed`, with no code: the driver met it on this side, as it encoded its first message.
///
/// Scenario: a connection is taken for a user whose name holds a NUL.
///
/// Expected behavior:
/// - it is `Failed`, with no code.
#[test]
fn a_connection_that_cannot_be_encoded_is_failed_with_no_code() {
    let Some(tests) = database("unaskable") else {
        return;
    };
    let unaskable = Database {
        user: "a\0b".to_owned(),
        ..tests.clone()
    };

    let taken = run(async { Pool::new(&unaskable).unwrap().take().await.map(drop) });

    assert!(
        matches!(
            taken,
            Err(Fault::Failed {
                sqlstate: None,
                said: _
            })
        ),
        "{taken:?}"
    );
}

/// A value that is read from a row as another type than its column's is `Failed`, with no code: the driver met it on this side.
///
/// Scenario: a text is read, and its first value is read as a whole number.
///
/// Expected behavior:
/// - it is `Failed`, with no code.
#[test]
fn a_value_read_as_another_type_is_failed_with_no_code() {
    let Some(tests) = database("reading") else {
        return;
    };

    let read = run(async {
        let pool = Pool::new(&tests).unwrap();
        let (_, answers) = pool
            .take()
            .await
            .unwrap()
            .read()
            .commit(&[plain("SELECT 'text'::text")])
            .await
            .unwrap();
        answers[0][0]
            .try_get::<_, i64>(0)
            .map_err(|error| fault(&error))
    });

    assert!(
        matches!(
            read,
            Err(Fault::Failed {
                sqlstate: None,
                said: _
            })
        ),
        "{read:?}"
    );
}
