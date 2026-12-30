// SPDX-License-Identifier: Apache-2.0
//! `migrate` over a `postgres` store: it makes and moves the store in the schema that `store.schema` names, by the four moves of that kind, or its line is the store's refusal (versions §3, command line §5); and `serve` and `dev` take no such store.
//!
//! Each case, but that of a file of certificates, which reaches no database, works in a schema of its own in the database that `KINEGRAPH_TEST_POSTGRES_URL` names, and is not run where the variable is not set. That database offers no encryption, so a store is reached there with `sslmode=disable`. `in_use`, which no program can be made to meet there, since a mover waits for another's lock, is held in `kinegraph-store`'s own tests, with every other failure of a database.

use std::fs;
use std::net::TcpListener;
use std::process::{Command, Output};

use output::{MoveNotMade, ProgramRefusal, StoreRefused};
use postgres::{Database, Found, Pool, Schema};
use serde_json::json;
use settings::Store;

use super::{migrated as migrated_file, refused, result, streams};
use crate::lines::parts;
use crate::place::{database, moving, row, run, said_to, stands};
use crate::shared::folder;

/// Returns the address of the database of `place`, as `store.url` takes it, and the name of its schema.
fn named(place: &Database) -> (String, String) {
    let Database {
        user,
        host,
        port,
        name,
        ..
    } = place;
    (
        format!("postgresql://{user}@{host}:{port}/{name}"),
        place.schema.name().to_owned(),
    )
}

/// Returns `kinegraph` with `words` and, alone of variables, those of a `postgres` store at the address `url` in the schema `schema`.
fn program(words: &[&str], url: &str, schema: &str) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_kinegraph"));
    command
        .args(words)
        .env_clear()
        .env("KINEGRAPH_STORE_KIND", "postgres")
        .env("KINEGRAPH_STORE_URL", url)
        .env("KINEGRAPH_STORE_SCHEMA", schema);
    command
}

/// Runs `kinegraph migrate` on the store in the schema of `place`, not encrypted, and returns its two streams and its exit.
fn migrated(place: &Database) -> Output {
    let (url, schema) = named(place);
    let url = format!("{url}?sslmode=disable");
    program(&["migrate"], &url, &schema).output().unwrap()
}

/// The program's four moves of a `postgres` store in `schema`, in their order.
fn moves(schema: &Schema) -> [String; 4] {
    [
        releases_postgres::make_tables(schema),
        runs_postgres::make_tables(schema),
        runs_postgres::make_runner_table(schema),
        releases_postgres::keep_deployments(schema),
    ]
}

/// A store that is missing is made in the schema that `store.schema` names, with the schema, at its build's version and with the tables of a `sqlite` store, and a second `migrate` finds it there and leaves it.
///
/// Scenario: the test's schema is dropped, and `migrate` is run on a `postgres` store there, twice; and on a `sqlite` store in a file that is missing.
///
/// Expected behavior:
/// - the first prints the line whose result is `{"left":4}`, with no `found`, byte for byte, says nothing on standard error, and exits 0; the second prints the line whose result is `{"left":4,"found":4}`, and exits 0;
/// - the schema holds a store at version 4;
/// - beside the table of its version, its tables have the names of the `sqlite` store's.
#[test]
fn a_missing_postgres_store_is_made_with_a_sqlite_store_s_tables() {
    let Some(place) = database("made") else {
        return;
    };
    let schema = place.schema.name();
    run(async {
        let pool = Pool::new(&place).unwrap();
        let quoted = place.schema.quoted();
        said_to(&pool, &[&format!("DROP SCHEMA {quoted}")]).await;
    });
    let data = folder("beside-postgres").join("store.db");

    let first = streams(&migrated(&place));
    let again = streams(&migrated(&place));
    migrated_file(&data);

    assert_eq!(first, (result(r#"{"left":4}"#), String::new(), Some(0)));
    assert_eq!(
        again,
        (result(r#"{"left":4,"found":4}"#), String::new(), Some(0))
    );
    let tables: String = run(async {
        let pool = Pool::new(&place).unwrap();
        assert_eq!(
            stands(&pool, &place.schema).await,
            Ok(Found::Store { version: 4 })
        );
        let listing = format!(
            "SELECT pg_catalog.string_agg(tablename, ' ' ORDER BY tablename COLLATE \"C\") FROM pg_catalog.pg_tables WHERE schemaname = '{schema}' AND tablename <> 'store_version'"
        );
        row(&pool, &listing).await.get(0)
    });
    let file: String = store::migrate(&Store::Sqlite { data }, &[""; 4], store::BUSY)
        .unwrap()
        .connection
        .query_row(
            "SELECT group_concat(name, ' ') FROM (SELECT name FROM sqlite_schema WHERE type = 'table' AND name NOT LIKE 'sqlite%' ORDER BY name)",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(tables, file);
}

/// A store that is older is moved to its build's version, and says the version that it was found at; one whose next move meets what it makes is not moved, and stays at the version before; and one that is newer is refused, and left.
///
/// Scenario: `migrate` is run on a store of the first move alone; on one of the three first moves in whose schema stands the table `releases_made`, which the fourth makes; and on one of the four moves and a fifth.
///
/// Expected behavior:
/// - the first's line has the result `{"left":4,"found":1}`, and it exits 0;
/// - the second is refused as `not_moved`, of a build at 4 and a store at 3, with what the database said, that the table already exists; it exits 4, and the store is at 3;
/// - the third is refused as `version`, of a build at 4 and a store at 5; it exits 4, and the store is at 5.
#[test]
fn a_postgres_store_is_moved_from_its_version_or_refused_and_left() {
    let (Some(older), Some(meets), Some(newer)) =
        (database("older"), database("meets"), database("newer"))
    else {
        return;
    };
    run(async {
        let pool = Pool::new(&older).unwrap();
        for (place, count) in [(&older, 1), (&meets, 3), (&newer, 5)] {
            let moves = moves(&place.schema);
            let texts: Vec<&str> = (moves.iter().map(String::as_str))
                .chain(["SELECT 1"])
                .take(count)
                .collect();
            moving(&pool, &place.schema, &texts).await.unwrap();
        }
        let made = meets.schema.table("releases_made");
        said_to(&pool, &[&format!("CREATE TABLE {made} (id bigint)")]).await;
    });

    let moved = streams(&migrated(&older));
    let not_moved = migrated(&meets);
    let version = migrated(&newer);

    assert_eq!(
        moved,
        (result(r#"{"left":4,"found":1}"#), String::new(), Some(0))
    );
    let [not_moved, expected] = refused(
        &not_moved,
        &ProgramRefusal::StoreRefused(StoreRefused::NotMoved {
            server_version: 4,
            store_version: 3,
            cause: MoveNotMade::Refused {
                said: "relation \"releases_made\" already exists".to_owned(),
            },
        }),
        4,
    );
    assert_eq!(not_moved, expected);
    let [version, expected] = refused(
        &version,
        &ProgramRefusal::StoreRefused(StoreRefused::Version {
            server_version: 4,
            store_version: Some(5),
        }),
        4,
    );
    assert_eq!(version, expected);
    run(async {
        let pool = Pool::new(&older).unwrap();
        for (place, version) in [(&older, 4), (&meets, 3), (&newer, 5)] {
            assert_eq!(
                stands(&pool, &place.schema).await,
                Ok(Found::Store { version })
            );
        }
    });
}

/// A database that is reached and gives no store there is the line of `store_refused`, with the cause that its row names, and exits 4; one that is not reached is the line of `store_unreachable`, and exits 7.
///
/// Scenario: `migrate` is run on a store at the tests' database, which offers no encryption, whose address does not turn the encryption off; in a database `kinegraph_none`, which is not there; in the database `template0`, which takes no connections on any server; in the schema `pg_kinegraph`, of a name that Postgres keeps for its own; in the test's schema, which holds a table of another's; and at a port of this machine at which nothing listens.
///
/// Expected behavior:
/// - nothing on standard error each time, and one line, the refusal, followed by the descriptions of `migrate` and of the program;
/// - all but the last are `not_verified` with the host, `not_admitted` with `3D000`, `not_admitted` with `55000`, `not_made` with the schema and `not_a_store` with the schema, and exit 4;
/// - the last is `store_unreachable` with what the system says and no code, and exits 7.
#[test]
fn a_postgres_store_that_is_not_to_be_had_is_the_line_of_its_cause() {
    let Some(place) = database("refused") else {
        return;
    };
    run(async {
        let pool = Pool::new(&place).unwrap();
        let other = place.schema.table("other");
        said_to(&pool, &[&format!("CREATE TABLE {other} (id bigint)")]).await;
    });
    let (url, schema) = named(&place);
    let plain = format!("{url}?sslmode=disable");
    let [no_database, closed] = ["kinegraph_none", "template0"]
        .map(|name| plain.replace(&format!("/{}?", place.name), &format!("/{name}?")));
    let taken = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = taken.local_addr().unwrap().port();
    drop(taken);
    let nowhere = format!("postgresql://kinegraph@127.0.0.1:{port}/kinegraph");
    let said = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap_err();

    let reserved = "pg_kinegraph".to_owned();
    for (url, asked, cause) in [
        (
            &url,
            &schema,
            StoreRefused::NotVerified {
                host: place.host.clone(),
            },
        ),
        (
            &no_database,
            &schema,
            StoreRefused::DatabaseNotAdmitted {
                sqlstate: "3D000".to_owned(),
            },
        ),
        (
            &closed,
            &schema,
            StoreRefused::DatabaseNotAdmitted {
                sqlstate: "55000".to_owned(),
            },
        ),
        (
            &plain,
            &reserved,
            StoreRefused::SchemaNotMade {
                schema: reserved.clone(),
            },
        ),
        (
            &plain,
            &schema,
            StoreRefused::SchemaNotAStore {
                schema: schema.clone(),
            },
        ),
    ] {
        let ran = program(&["migrate"], url, asked).output().unwrap();
        let [ran, expected] = refused(&ran, &ProgramRefusal::StoreRefused(cause), 4);
        assert_eq!(ran, expected);
    }
    let ran = program(&["migrate"], &nowhere, &schema).output().unwrap();
    let unreachable = output::StoreUnreachable {
        why: said.to_string(),
        sqlstate: None,
    };
    let [ran, expected] = refused(&ran, &ProgramRefusal::StoreUnreachable(unreachable), 7);
    assert_eq!(ran, expected);
}

/// A file of certificates that is not in PEM is the line of `store_unreachable`, which says its path and nothing of what it holds, however much that is (command line §5, §10).
///
/// Scenario: `migrate` is run on a store whose `store.ca` names a file of one line of 2,000 bytes, a certificate whose line ends are written as the two characters `\` and `n`, at a port that is not asked, since the file is read before a database is reached.
///
/// Expected behavior:
/// - nothing on standard error, and one line, the refusal `store_unreachable` with the sentence that the file is not one of certificates in PEM and no code, and exit 7;
/// - the line is of no more than the 4,096 bytes that a refusal's may be, and holds no part of the certificate.
#[test]
fn a_file_of_certificates_that_is_not_in_pem_is_a_line_of_its_path_alone() {
    let (begin, end) = ("-----BEGIN CERTIFICATE-----", "-----END CERTIFICATE-----");
    let body = "A".repeat(2_000 - begin.len() - end.len() - 4);
    let held = format!("{begin}\\n{body}\\n{end}");
    assert_eq!(held.len(), 2_000);
    let ca = folder("not-in-pem").join("ca.pem");
    fs::write(&ca, held).unwrap();
    let url = "postgresql://kinegraph@127.0.0.1:1/kinegraph";

    let ran = program(&["migrate"], url, "kinegraph")
        .env("KINEGRAPH_STORE_CA", &ca)
        .output()
        .unwrap();

    let path = cli_runtime::cut_path(&ca);
    let unreachable = output::StoreUnreachable {
        why: format!("{path} is not a file of certificates in PEM"),
        sqlstate: None,
    };
    let (out, _, _) = streams(&ran);
    let [ran, expected] = refused(&ran, &ProgramRefusal::StoreUnreachable(unreachable), 7);
    assert_eq!(ran, expected);
    assert!(out.len() <= 4_096 && !out.contains("AAAA"), "{out}");
}

/// A schema that holds another program's table of the name that a store's version has is no store: its line is `not_a_store`, and the table is left as it stood (command line §5).
///
/// Scenario: `migrate` is run on a store in the test's schema, which holds a table `store_version` of two columns, `version`, a `bigint`, and `name`, a text, with two rows.
///
/// Expected behavior:
/// - nothing on standard error, and one line, the refusal `not_a_store` with the schema, and exit 4;
/// - the schema holds that table alone, with its two columns, each of its type, and its two rows.
#[test]
fn another_program_s_table_of_the_version_s_name_is_no_store_and_is_left() {
    let Some(place) = database("another") else {
        return;
    };
    let table = place.schema.table("store_version");
    run(async {
        let pool = Pool::new(&place).unwrap();
        let made = format!("CREATE TABLE {table} (version bigint, name text)");
        let filled = format!("INSERT INTO {table} VALUES (1, 'one'), (4, 'four')");
        said_to(&pool, &[&made, &filled]).await;
    });

    let ran = migrated(&place);

    let schema = place.schema.name().to_owned();
    let columns = format!(
        "SELECT string_agg(concat_ws(' ', table_name, column_name, data_type), ', ' ORDER BY table_name, ordinal_position) FROM information_schema.columns WHERE table_schema = '{schema}'"
    );
    let cause = StoreRefused::SchemaNotAStore { schema };
    let [ran, expected] = refused(&ran, &ProgramRefusal::StoreRefused(cause), 4);
    assert_eq!(ran, expected);
    let rows =
        format!("SELECT string_agg(version || ' ' || name, ', ' ORDER BY version) FROM {table}");
    let stood: [String; 2] = run(async {
        let pool = Pool::new(&place).unwrap();
        [
            row(&pool, &columns).await.get(0),
            row(&pool, &rows).await.get(0),
        ]
    });
    assert_eq!(
        stood,
        [
            "store_version version bigint, store_version name text",
            "1 one, 4 four",
        ]
    );
}

/// A server takes no store in Postgres: `serve` and `dev` refuse the setting of its kind, and reach nothing, where `migrate` takes it.
///
/// Scenario: `serve`, and `dev` of a folder of the test's, are run with the variables of a `postgres` store in the test's schema, which holds nothing.
///
/// Expected behavior:
/// - each says nothing on standard error, prints one line and exits 6;
/// - the line is the refusal `settings_refused`, of one setting, `store.kind` from its variable, with the change that gives `memory` or `sqlite`;
/// - the schema holds nothing.
#[test]
fn a_server_takes_no_postgres_store() {
    let Some(place) = database("served") else {
        return;
    };
    let (url, schema) = named(&place);
    let project = folder("no-postgres-store");

    for words in [["serve"].as_slice(), &["dev", project.to_str().unwrap()]] {
        let ran = program(words, &format!("{url}?sslmode=disable"), &schema)
            .output()
            .unwrap();
        let (out, err, code) = streams(&ran);
        assert_eq!((out.lines().count(), err.as_str(), code), (1, "", Some(6)));
        let line = parts(&out);
        assert_eq!(line["reason"], "settings_refused", "{out}");
        assert_eq!(
            line["details"],
            json!({
                "count": 1,
                "settings": [{
                    "setting": "store.kind",
                    "layer": "variable",
                    "change": "Set `KINEGRAPH_STORE_KIND` to `memory` or `sqlite`, or unset it.",
                }],
            }),
            "{out}"
        );
    }
    run(async {
        let pool = Pool::new(&place).unwrap();
        assert_eq!(stands(&pool, &place.schema).await, Ok(Found::Empty));
    });
}
