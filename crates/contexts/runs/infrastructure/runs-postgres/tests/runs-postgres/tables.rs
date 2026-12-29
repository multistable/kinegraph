// SPDX-License-Identifier: Apache-2.0
//! runs' tables: each is named for runs, each refuses what its types, checks and keys do not admit, each is keyed by the columns that name its row, each index holds what the crate's head says that it orders, each text of a key, a reference or an index is compared byte by byte, and the two moves leave a store at version 2.

use postgres::{Found, Pool};

use crate::made::COMPARED;
use crate::place::{Place, database, plain, run, stands};
use crate::store::{placed, planted, rows, store, texts};

/// runs' two moves leave a store at version 2, and everything that they make is named for runs.
///
/// Scenario: the two moves are made in an empty schema, and the name of each table, index, constraint and other relation of the schema is read from the catalog, but for the table of the store's version and its key.
///
/// Expected behavior:
/// - the store stands at version 2;
/// - each name starts `runs_`;
/// - there are nine tables and fourteen indexes, one for each table's key and five more.
#[test]
fn every_name_that_runs_moves_make_is_runs_own() {
    let Some(place) = database("names") else {
        return;
    };
    run(async {
        let (pool, _) = store(&place).await;
        let schema = place.schema.name();
        let made = texts(
            &place,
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
                    .is_none_or(|(_, name)| !name.starts_with("runs_"))
            })
            .collect();
        let of = |kind: &str| made.iter().filter(|name| name.starts_with(kind)).count();
        assert_eq!((foreign, of("r "), of("i ")), (Vec::new(), 9, 14));
    });
}

/// Each text of a key, a reference or an index is compared byte by byte, whatever the database's own collation.
///
/// Scenario: of each text column of runs' tables that a key, a foreign key or an index of its table holds, the name of its collation is read from the catalog.
///
/// Expected behavior:
/// - each has the collation `C`;
/// - there are 26 of them.
#[test]
fn every_text_of_a_key_or_an_index_is_compared_byte_by_byte() {
    let Some(place) = database("collated") else {
        return;
    };
    run(async {
        let (pool, _) = store(&place).await;
        let schema = place.schema.name();
        let held = rows(
            &pool,
            &format!(
                "SELECT c.relname || '.' || a.attname, l.collname::text \
                 FROM pg_catalog.pg_class AS c \
                 JOIN pg_catalog.pg_attribute AS a ON a.attrelid = c.oid AND a.attnum > 0 \
                 JOIN pg_catalog.pg_collation AS l ON l.oid = a.attcollation \
                 WHERE c.relkind = 'r' AND c.relnamespace = \
                 (SELECT oid FROM pg_catalog.pg_namespace WHERE nspname = '{schema}') \
                 AND (EXISTS (SELECT FROM pg_catalog.pg_constraint AS k WHERE k.conrelid = c.oid \
                              AND k.contype IN ('p', 'f') AND a.attnum = ANY (k.conkey)) \
                      OR EXISTS (SELECT FROM pg_catalog.pg_index AS i WHERE i.indrelid = c.oid \
                                 AND a.attnum = ANY (i.indkey)))"
            ),
        )
        .await;

        let by_a_language: Vec<String> = (held.iter())
            .filter(|row| row.get::<_, &str>(1) != "C")
            .map(|row| row.get(0))
            .collect();
        assert_eq!((by_a_language, held.len()), (Vec::new(), 26));
    });
}

/// Each table's key is the columns that name its row, and no other: a column more would admit two rows of one thing, such as two runs that one key names.
///
/// Scenario: in a schema with runs' tables, the columns of each table's primary key are read from the catalog, in the key's order.
///
/// Expected behavior:
/// - they are those of [`KEYS`], of nine tables.
#[test]
fn each_table_is_keyed_by_the_columns_that_name_its_row() {
    let Some(place) = database("keyed") else {
        return;
    };
    run(async {
        let (pool, _) = store(&place).await;
        let keys = texts(
            &place,
            &pool,
            &format!(
                "SELECT c.relname || ': ' || string_agg(a.attname, ', ' ORDER BY keyed.place) \
                 FROM pg_catalog.pg_constraint AS k \
                 CROSS JOIN LATERAL unnest(k.conkey) WITH ORDINALITY AS keyed (number, place) \
                 JOIN pg_catalog.pg_class AS c ON c.oid = k.conrelid \
                 JOIN pg_catalog.pg_attribute AS a \
                 ON a.attrelid = k.conrelid AND a.attnum = keyed.number \
                 WHERE k.contype = 'p' AND c.relname LIKE 'runs\\_%' AND k.connamespace = \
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
const KEYS: [&str; 9] = [
    "runs_attempts: space, key",
    "runs_keys: space, workflow, key_sha256",
    "runs_occurrences: space, run, number",
    "runs_parts: space, run, kind, name",
    "runs_progress: space, run",
    "runs_records: space, run",
    "runs_runner: store",
    "runs_started: space, run",
    "runs_timers: space, run, key",
];

/// Each index beside the keys holds the columns by which its rows are ordered or found, and, of the attempts, those that wait or have not ended alone.
///
/// Scenario: in a schema with runs' tables, the definition of each index that is no key's is read from the catalog, from its columns on.
///
/// Expected behavior:
/// - they are those of [`INDEXES`].
#[test]
fn each_index_holds_what_it_orders() {
    let Some(place) = database("indexed") else {
        return;
    };
    run(async {
        let (pool, _) = store(&place).await;
        let indexes = texts(
            &place,
            &pool,
            &format!(
                "SELECT c.relname || ' ' || split_part(pg_get_indexdef(c.oid), ' USING btree ', 2) \
                 FROM pg_catalog.pg_index AS i JOIN pg_catalog.pg_class AS c ON c.oid = i.indexrelid \
                 WHERE NOT i.indisprimary AND c.relnamespace = \
                 (SELECT oid FROM pg_catalog.pg_namespace WHERE nspname = '{}') ORDER BY c.relname",
                place.schema.name()
            ),
        )
        .await;

        assert_eq!(indexes, INDEXES);
    });
}

/// Each index that is no key's: its name, its columns, and the rows that it holds where it does not hold all.
const INDEXES: [&str; 5] = [
    "runs_attempts_by_first_limit (first_limit_at, key, space) WHERE ((NOT ended) AND (attempt IS NOT NULL))",
    "runs_attempts_of_a_run (space, run)",
    "runs_attempts_waiting (space, ready_at, key) WHERE ((handed_out_at IS NULL) AND (NOT ended) AND (attempt IS NOT NULL))",
    "runs_parts_in_order (space, run, kind, place, name)",
    "runs_timers_in_order (at, key, space, run)",
];

/// Each table refuses what the crate's head lists: a value of another type than its column's, a number out of its range, a digest or a key's SHA-256 not of its form, a row of no run kept, an instant that is not 30 characters of one byte each, a first limit other than its three, a NULL in any column but the two that hold one, a second row of one key, and a second runner; and a text that is not UTF-8 or that holds a NUL is no text of the database's.
///
/// Scenario: in a schema with runs' tables and a row in each, all of the run `a` of `shop`, a row is written for each, as [`refusals`] lists them with the code that says why; then, for each table, its row is written again, and written with a NULL in each of its columns in turn, as the catalog lists them; then the two columns that hold a NULL are each written so.
///
/// Expected behavior:
/// - each row of the list is refused with its code;
/// - each second row of one key is refused as one (`23505`), and each NULL as one (`23502`), but in the two columns;
/// - each table then holds the one row that it held, and the two columns take their NULL.
#[test]
fn each_table_refuses_what_its_types_checks_and_keys_do_not_admit() {
    let Some(place) = database("refuses") else {
        return;
    };
    run(async {
        let (pool, _) = store(&place).await;
        let seeded = SEEDED.map(written);
        planted(&place, &pool, &seeded.each_ref().map(String::as_str)).await;

        for (code, text) in refusals() {
            let refused = refused(&place, &pool, &text).await;
            assert_eq!(refused.as_deref(), Some(code), "{text}");
        }

        let of_schema = format!("table_schema = '{}'", place.schema.name());
        let tables = format!(
            "SELECT table_name::text FROM information_schema.tables \
             WHERE {of_schema} AND table_name LIKE 'runs\\_%'"
        );
        let tables = texts(&place, &pool, &tables).await;
        assert_eq!(tables.len(), 9);
        for table in tables {
            let again = format!("INSERT INTO @{table} SELECT * FROM @{table}");
            let again = refused(&place, &pool, &again).await;
            assert_eq!(again.as_deref(), Some("23505"), "{table}");
            let columns = format!(
                "SELECT column_name::text FROM information_schema.columns \
                 WHERE {of_schema} AND table_name = '{table}'"
            );
            let columns = texts(&place, &pool, &columns).await;
            assert!(!columns.is_empty(), "{table}");
            for column in &columns {
                if NULLABLE.contains(&(table.as_str(), column.as_str())) {
                    continue;
                }
                let values: Vec<&str> = (columns.iter())
                    .map(|other| if other == column { "NULL" } else { other })
                    .collect();
                let row = format!(
                    "INSERT INTO @{table} ({}) SELECT {} FROM @{table}",
                    columns.join(", "),
                    values.join(", ")
                );
                let refused = refused(&place, &pool, &row).await;
                assert_eq!(refused.as_deref(), Some("23502"), "{row}");
            }
            let held = placed(&place, &format!("SELECT FROM @{table}"));
            assert_eq!(rows(&pool, &held).await.len(), 1, "{table}");
        }
        for (table, column) in NULLABLE {
            let none = format!("UPDATE @{table} SET {column} = NULL");
            assert_eq!(refused(&place, &pool, &none).await, None, "{column}");
        }
    });
}

/// Returns the code with which the database refuses `text`, sent in a write of its own in the schema of `place`, or none where it takes it.
async fn refused(place: &Place, pool: &Pool, text: &str) -> Option<String> {
    let connection = pool.take().await.unwrap();
    let text = placed(place, text);
    match connection.write().commit(&[plain(&text)]).await {
        Err(postgres::Fault::Failed { sqlstate, said: _ }) => sqlstate,
        Err(other) => panic!("{other:?}"),
        Ok(_) => None,
    }
}

/// The two columns that hold NULL: an attempt's instant of its hand-out, before it is handed out, and its text, once its run has ended.
const NULLABLE: [(&str, &str); 2] = [
    ("runs_attempts", "handed_out_at"),
    ("runs_attempts", "attempt"),
];

/// Returns `row`, a table's name and then the values of a row, as a statement that writes it: `$noughts` in it is 64 digits, and `$at` an instant with nine digits of a fraction.
fn written(row: &str) -> String {
    let (table, values) = row.split_once(' ').unwrap();
    filled(&format!("INSERT INTO @{table} VALUES ({values})"))
}

/// Returns `text` with 64 digits in the place of `$noughts`, and an instant with nine digits of a fraction in that of `$at`.
fn filled(text: &str) -> String {
    text.replace("$noughts", &"0".repeat(64))
        .replace("$at", COMPARED)
}

/// A row in each table, all of the run `a` of `shop`.
const SEEDED: [&str; 9] = [
    "runs_records 'shop', 'a', 'sha256:$noughts', 1, false",
    "runs_keys 'shop', 'orders', '$noughts', 'a'",
    "runs_started 'shop', 'a', '{}', '2026-12-23T12:00:00Z'",
    "runs_parts 'shop', 'a', 'run', '', '', 1, '{}'",
    "runs_occurrences 'shop', 'a', 2, '2026-12-23T12:00:00Z', '{}'",
    "runs_progress 'shop', 'a', 1, 2",
    "runs_attempts 'shop', 'k', 'a', 'shop.pay', '1', '$at', '$at', false, 'deadline', '$at', '{}'",
    "runs_timers 'shop', 'a', 't', '$at'",
    "runs_runner 1, 'local'",
];

/// Returns the statements that [`each_table_refuses_what_its_types_checks_and_keys_do_not_admit`] writes, each after the code that refuses it: `23514`, a check; `23503`, a foreign key; `42804`, `22P02` and `22003`, a value of another type or past its type's range; and `22021`, bytes that are no text.
fn refusals() -> Vec<(&'static str, String)> {
    let digests = [
        "'sha512:$noughts'",
        "'sha256:' || substr('$noughts', 2)",
        "'sha256:0$noughts'",
        "'sha256:' || replace('$noughts', '0', 'A')",
        "'xsha256:$noughts'",
        "E'sha256:$noughts\\n'",
    ]
    .map(|digest| {
        (
            "23514",
            format!("runs_records 'shop', 'b', {digest}, 1, false"),
        )
    });
    let keys = [
        "''",
        "substr('$noughts', 2)",
        "'0$noughts'",
        "replace('$noughts', '0', 'A')",
        "'order-42'",
    ]
    .map(|key| ("23514", format!("runs_keys 'shop', 'orders', {key}, 'a'")));
    let rows = [
        ("23514", "runs_records 'shop', 'b', 'sha256:$noughts', 0, false"),
        ("22003", "runs_records 'shop', 'b', 'sha256:$noughts', 9223372036854775808, false"),
        ("22P02", "runs_records 'shop', 'b', 'sha256:$noughts', 'one', false"),
        ("42804", "runs_records 'shop', 'b', 'sha256:$noughts', 1, 2"),
        ("23503", "runs_keys 'shop', 'refunds', '$noughts', 'b'"),
        ("23503", "runs_started 'audit', 'a', '{}', 'noon'"),
        ("23503", "runs_parts 'shop', 'b', 'run', '', '', 1, '{}'"),
        ("23514", "runs_parts 'shop', 'a', 'tokens', 't', '0', 0, '{}'"),
        ("22003", "runs_parts 'shop', 'a', 'tokens', 't', '0', 9223372036854775808, '{}'"),
        ("23503", "runs_occurrences 'shop', 'b', 2, 'noon', '{}'"),
        ("23514", "runs_occurrences 'shop', 'a', 1, 'noon', '{}'"),
        ("23503", "runs_progress 'shop', 'b', 0, 1"),
        ("23503", "runs_attempts 'shop', 'k2', 'b', 'shop.pay', '1', '$at', NULL, false, 'wait', '$at', '{}'"),
        ("23503", "runs_timers 'shop', 'b', 't', '$at'"),
        ("23514", "runs_runner 2, 'temporal'"),
        ("22021", "runs_parts 'shop', 'a', 'tokens', 't', '0', 1, convert_from('\\xff', 'UTF8')"),
        ("22021", "runs_parts 'shop', 'a', 'tokens', 't', '0', 1, convert_from('\\x00', 'UTF8')"),
    ]
    .map(|(code, row)| (code, row.to_owned()));
    let changes = [
        "@runs_progress SET taken = -1",
        "@runs_progress SET given = 0, taken = 0",
        "@runs_progress SET taken = 3",
        "@runs_attempts SET first_limit = 'held'",
        "@runs_attempts SET first_limit = 'Lost'",
    ]
    .map(str::to_owned);
    let instants = [
        "@runs_attempts SET ready_at",
        "@runs_attempts SET first_limit_at",
        "@runs_timers SET at",
    ]
    .into_iter()
    .flat_map(|column| {
        [
            "2026-12-23T12:00:00Z",
            "2026-12-23T12:00:00.00000000éZ",
            "2026-12-23T12:00:00.0000000éZ",
        ]
        .map(|instant| format!("{column} = '{instant}'"))
    });
    (digests.into_iter().chain(keys).chain(rows))
        .map(|(code, row)| (code, written(&row)))
        .chain(
            (changes.into_iter().chain(instants))
                .map(|change| ("23514", format!("UPDATE {change}"))),
        )
        .collect()
}
