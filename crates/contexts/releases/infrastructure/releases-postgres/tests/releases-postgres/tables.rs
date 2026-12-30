// SPDX-License-Identifier: Apache-2.0
//! releases' tables: each is named for releases, each refuses what its types, checks and keys do not admit, each is keyed by the columns that name its row, each name that is ordered or keyed is compared byte by byte, and the two moves leave a store at version 2.

use postgres::{Fault, Found, NotCommitted, Pool, Row, Schema};

use crate::place::{database, plain, run, said_to, stands};
use crate::store::store;

/// Returns the rows that `text` answers, in a read of its own.
async fn rows(pool: &Pool, text: &str) -> Vec<Row> {
    let connection = pool.take().await.unwrap();
    let (_, answers) = connection.read().commit(&[plain(text)]).await.unwrap();
    answers.into_iter().next().unwrap()
}

/// Returns the first column of each row that `text` answers, a text.
async fn names(pool: &Pool, text: &str) -> Vec<String> {
    (rows(pool, text).await.iter())
        .map(|row| row.get(0))
        .collect()
}

/// releases' two moves leave a store at version 2, and everything that they make is named for releases.
///
/// Scenario: the two moves are made in an empty schema, and the name of each table, index, constraint and other relation of the schema is read from the catalog, but for the table of the store's version and its key.
///
/// Expected behavior:
/// - the store stands at version 2;
/// - each name starts `releases_`;
/// - there are ten tables and ten indexes, one for each table's key.
#[test]
fn every_name_that_releases_moves_make_is_releases_own() {
    let Some(place) = database("names") else {
        return;
    };
    run(async {
        let (pool, _) = store(&place).await;
        let schema = place.schema.name();
        let made = names(
            &pool,
            &format!(
                "SELECT relkind::text || ' ' || relname FROM pg_catalog.pg_class \
                 WHERE relnamespace = (SELECT oid FROM pg_catalog.pg_namespace WHERE nspname = '{schema}') \
                 AND relname NOT LIKE 'store\\_version%' \
                 UNION ALL SELECT 'c ' || conname FROM pg_catalog.pg_constraint \
                 WHERE connamespace = (SELECT oid FROM pg_catalog.pg_namespace WHERE nspname = '{schema}') \
                 AND conname NOT LIKE 'store\\_version%'"
            ),
        )
        .await;

        assert_eq!(
            stands(&pool, &place.schema).await,
            Ok(Found::Store { version: 2 })
        );
        let foreign: Vec<_> = (made.iter())
            .filter(|name| {
                name.split_once(' ')
                    .is_none_or(|(_, name)| !name.starts_with("releases_"))
            })
            .collect();
        let of = |kind: &str| made.iter().filter(|name| name.starts_with(kind)).count();
        assert_eq!((foreign, of("r "), of("i ")), (Vec::new(), 10, 10));
    });
}

/// Each text by which a row is found or a read is ordered is compared byte by byte, whatever the database's own collation.
///
/// Scenario: of each text column of releases' tables, the name of its collation is read from the catalog, with whether a key or a foreign key of its table holds it.
///
/// Expected behavior:
/// - each column that a key or a foreign key holds, the columns by which the reads order their rows among them, has the collation `C`;
/// - there are 22 of them.
#[test]
fn every_text_of_a_key_is_compared_byte_by_byte() {
    let Some(place) = database("collated") else {
        return;
    };
    run(async {
        let (pool, _) = store(&place).await;
        let schema = place.schema.name();
        let keyed = rows(
            &pool,
            &format!(
                "SELECT c.relname || '.' || a.attname, l.collname::text \
                 FROM pg_catalog.pg_class AS c \
                 JOIN pg_catalog.pg_attribute AS a ON a.attrelid = c.oid AND a.attnum > 0 \
                 JOIN pg_catalog.pg_collation AS l ON l.oid = a.attcollation \
                 WHERE c.relnamespace = (SELECT oid FROM pg_catalog.pg_namespace WHERE nspname = '{schema}') \
                 AND EXISTS (SELECT FROM pg_catalog.pg_constraint AS k WHERE k.conrelid = c.oid \
                             AND k.contype IN ('p', 'f') AND a.attnum = ANY (k.conkey))"
            ),
        )
        .await;

        let by_a_language: Vec<String> = (keyed.iter())
            .filter(|row| row.get::<_, &str>(1) != "C")
            .map(|row| row.get(0))
            .collect();
        assert_eq!((by_a_language, keyed.len()), (Vec::new(), 22));
    });
}

/// Each table's key is the columns that name its row, and no other: a column more would admit two rows of one thing, such as two revisions live after one change.
///
/// Scenario: in a schema with releases' tables, the columns of each table's primary key are read from the catalog, in the key's order.
///
/// Expected behavior:
/// - they are those of [`KEYS`], of ten tables.
#[test]
fn each_table_is_keyed_by_the_columns_that_name_its_row() {
    let Some(place) = database("keys") else {
        return;
    };
    run(async {
        let (pool, _) = store(&place).await;
        let keys = names(
            &pool,
            &format!(
                "SELECT c.relname || ': ' || string_agg(a.attname, ', ' ORDER BY keyed.place) \
                 FROM pg_catalog.pg_constraint AS k \
                 CROSS JOIN LATERAL unnest(k.conkey) WITH ORDINALITY AS keyed (number, place) \
                 JOIN pg_catalog.pg_class AS c ON c.oid = k.conrelid \
                 JOIN pg_catalog.pg_attribute AS a \
                 ON a.attrelid = k.conrelid AND a.attnum = keyed.number \
                 WHERE k.contype = 'p' AND c.relname LIKE 'releases\\_%' AND k.connamespace = \
                 (SELECT oid FROM pg_catalog.pg_namespace WHERE nspname = '{}') \
                 GROUP BY c.relname ORDER BY c.relname",
                place.schema.name()
            ),
        )
        .await;

        assert_eq!(keys, KEYS);
    });
}

/// The columns of each table's key, in the key's order, after the table's name.
const KEYS: [&str; 10] = [
    "releases_changed_to: space, number, workflow",
    "releases_changes: space, number, workflow",
    "releases_deployments: space, number",
    "releases_differs: space, number, workflow, list, place",
    "releases_evidence: space, number",
    "releases_labels: space, number, name",
    "releases_live: space, workflow",
    "releases_made: space, number",
    "releases_manifests: space, workflow, digest, place",
    "releases_revisions: space, workflow, digest",
];

/// Each table refuses a value of another type than its column's, a number out of its range, a digest not of its form, a place below 0, a manifest or a live revision of no revision kept, a record, a label, evidence or a change of no deployment, a change's word or a list of what differs other than its three, a revision changed to of no change or of no revision kept, a name of what differs of no change, a NULL in any column, and a second row of one key; and a text that is not UTF-8 or that holds a NUL is no text of the database's.
///
/// Scenario: in a schema with releases' tables and a row in each, of one deployment of `orders`, a change of `refunds` with no revision after it, and a second deployment with no record, a row is written for each, as [`refusals`] lists them with the code that says why; then, for each table, its rows are written again, and written with a NULL in each of its columns in turn, as the catalog lists them.
///
/// Expected behavior:
/// - each row of the list is refused with its code;
/// - each second row of one key is refused as one (`23505`), and each NULL as one (`23502`);
/// - each table then holds the rows that it held.
#[test]
fn each_table_refuses_what_its_types_checks_and_keys_do_not_admit() {
    let Some(place) = database("refuses") else {
        return;
    };
    run(async {
        let (pool, _) = store(&place).await;
        let texts: Vec<String> = (SEEDED.iter())
            .map(|row| written(&place.schema, row))
            .collect();
        said_to(&pool, &texts.iter().map(String::as_str).collect::<Vec<_>>()).await;

        for (code, row) in refusals() {
            let row = written(&place.schema, &row);
            assert_eq!(refused(&pool, &row).await.as_deref(), Some(code), "{row}");
        }

        let tables = names(
            &pool,
            &format!(
                "SELECT table_name::text FROM information_schema.tables \
                 WHERE table_schema = '{}' AND table_name LIKE 'releases\\_%'",
                place.schema.name()
            ),
        )
        .await;
        assert_eq!(tables.len(), 10);
        for table in tables {
            let on = place.schema.table(&table);
            let again = format!("INSERT INTO {on} SELECT * FROM {on}");
            assert_eq!(
                refused(&pool, &again).await.as_deref(),
                Some("23505"),
                "{table}"
            );
            let columns = names(
                &pool,
                &format!(
                    "SELECT column_name::text FROM information_schema.columns \
                     WHERE table_schema = '{}' AND table_name = '{table}'",
                    place.schema.name()
                ),
            )
            .await;
            assert!(!columns.is_empty(), "{table}");
            for column in &columns {
                let values: Vec<&str> = (columns.iter())
                    .map(|other| if other == column { "NULL" } else { other })
                    .collect();
                let row = format!(
                    "INSERT INTO {on} ({}) SELECT {} FROM {on}",
                    columns.join(", "),
                    values.join(", ")
                );
                assert_eq!(
                    refused(&pool, &row).await.as_deref(),
                    Some("23502"),
                    "{row}"
                );
            }
            let held = rows(&pool, &format!("SELECT FROM {on}")).await.len();
            let seeded = (SEEDED.iter()).filter(|row| row.starts_with(&format!("{table} ")));
            assert_eq!(held, seeded.count(), "{table}");
        }
    });
}

/// Returns the code with which the database refuses `text`, sent in a write of its own, or none where it takes it.
async fn refused(pool: &Pool, text: &str) -> Option<String> {
    let connection = pool.take().await.unwrap();
    match connection.write().commit(&[plain(text)]).await {
        Err(NotCommitted::Never(Fault::Failed { sqlstate, said: _ })) => sqlstate,
        _ => None,
    }
}

/// Returns `row` as a statement: the table that it names first, in `schema`, and then its values, in which `$kept` and `$other` are the digest of the revision kept and another's, and `$noughts` 64 digits.
fn written(schema: &Schema, row: &str) -> String {
    let (table, values) = row.split_once(' ').unwrap();
    let values = values
        .replace("$kept", &format!("sha256:{}", "0".repeat(64)))
        .replace("$other", &format!("sha256:{}", "1".repeat(64)))
        .replace("$noughts", &"0".repeat(64));
    format!("INSERT INTO {} VALUES ({values})", schema.table(table))
}

/// A row in each table, of one deployment of `orders`, a change of `refunds` with no revision after it, and a second deployment with no record.
const SEEDED: [&str; 12] = [
    "releases_deployments 'shop', 1",
    "releases_deployments 'shop', 2",
    "releases_revisions 'shop', 'orders', '$kept', '{}'",
    "releases_manifests 'shop', 'orders', '$kept', 0, '{}'",
    "releases_live 'shop', 'orders', '$kept'",
    "releases_made 'shop', 1, 'dev', '2026-12-27T09:30:00Z', false",
    "releases_labels 'shop', 1, 'commit', '4fc4313'",
    "releases_evidence 'shop', 1, '{}'",
    "releases_changes 'shop', 1, 'orders', 'changed'",
    "releases_changes 'shop', 1, 'refunds', 'changed'",
    "releases_changed_to 'shop', 1, 'orders', '$kept'",
    "releases_differs 'shop', 1, 'orders', 'nodes', 0, 'make'",
];

/// Returns the rows that [`each_table_refuses_what_its_types_checks_and_keys_do_not_admit`] writes, each after the code that refuses it: `23514`, a check; `23503`, a foreign key; `42804` and `22P02`, a value of another type; and `22021`, bytes that are no text.
fn refusals() -> Vec<(&'static str, String)> {
    let digest = |digest: &str| format!("releases_revisions 'shop', 'orders', {digest}, '{{}}'");
    let mut refusals: Vec<(&str, String)> = [
        "'sha512:$noughts'",
        "'sha256:' || substr('$noughts', 2)",
        "'sha256:0$noughts'",
        "'sha256:' || replace('$noughts', '0', 'A')",
        "'x$kept'",
        "E'$kept\\n'",
        "'sha256:' || replace('$noughts', '0', 'g')",
    ]
    .map(|text| ("23514", digest(text)))
    .to_vec();
    refusals.extend(
        [
            ("23514", "releases_deployments 'shop', 0"),
            ("23514", "releases_deployments 'shop', 4294967296"),
            ("22P02", "releases_deployments 'shop', 'one'"),
            (
                "23514",
                "releases_manifests 'shop', 'orders', '$kept', -1, '{}'",
            ),
            (
                "23503",
                "releases_manifests 'shop', 'orders', '$other', 0, '{}'",
            ),
            ("23503", "releases_live 'shop', 'refunds', '$kept'"),
            (
                "42804",
                "releases_made 'shop', 2, 'dev', '2026-12-27T09:30:00Z', 2",
            ),
            (
                "23503",
                "releases_made 'shop', 3, 'dev', '2026-12-27T09:30:00Z', false",
            ),
            ("23503", "releases_labels 'shop', 2, 'commit', '4fc4313'"),
            ("23503", "releases_evidence 'shop', 2, '{}'"),
            ("23514", "releases_changes 'shop', 1, 'audit', 'removed'"),
            ("23503", "releases_changes 'shop', 2, 'orders', 'added'"),
            ("23503", "releases_changed_to 'shop', 2, 'orders', '$kept'"),
            (
                "23503",
                "releases_changed_to 'shop', 1, 'refunds', '$other'",
            ),
            (
                "23514",
                "releases_differs 'shop', 1, 'orders', 'edges', 0, 'make'",
            ),
            (
                "23514",
                "releases_differs 'shop', 1, 'orders', 'nodes', -1, 'make'",
            ),
            (
                "23503",
                "releases_differs 'shop', 2, 'orders', 'nodes', 0, 'make'",
            ),
            (
                "22021",
                "releases_evidence 'shop', 1, convert_from('\\xff', 'UTF8')",
            ),
            (
                "22021",
                "releases_evidence 'shop', 1, convert_from('\\x00', 'UTF8')",
            ),
        ]
        .map(|(code, row)| (code, row.to_owned())),
    );
    refusals
}
