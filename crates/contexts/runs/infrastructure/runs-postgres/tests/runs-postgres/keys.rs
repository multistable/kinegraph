// SPDX-License-Identifier: Apache-2.0
//! A start's key is kept as its SHA-256: so a key of any length, and one that holds U+0000, is kept and names its run, and one who reads the table finds a run by its key in plain SQL.

use kept_runs::{Keep, KeptRuns};

use crate::made::{key, orders, shop, start};
use crate::place::{database, run};
use crate::store::{dense, run_of, store, texts};

/// Keeps a start of `a` with the key `text` in a schema of its own, then one of `b` with the same key, and asserts that the first is kept, that the second is answered with `a`, and that the key names `a`.
fn kept_and_named(text: &str) {
    let Some(place) = database("keys") else {
        return;
    };
    run(async {
        let (_, tables) = store(&place).await;
        let space = shop();

        assert_eq!(
            (
                tables.start(&space, &start("a", Some(text))).await,
                tables.start(&space, &start("b", Some(text))).await,
                tables.named(&space, &orders(), &key(text)).await,
            ),
            (
                Ok(Keep::Kept),
                Ok(Keep::Named(run_of("a"))),
                Ok(Some(run_of("a"))),
            )
        );
    });
}

/// A long key that does not compress is kept, and names its run.
///
/// Scenario: a start of the run `a` is kept with a key of 100,000 characters, the SHA-256 of one number after another, whose digits repeat nothing that a compression could take out; then a start of the run `b` with the same key, and the run that the key names.
///
/// Expected behavior:
/// - the first start is kept;
/// - the second is answered with `a`, and the key names `a`.
#[test]
fn a_long_key_that_does_not_compress_is_kept_and_names_its_run() {
    kept_and_named(&dense(100_000));
}

/// A key that holds U+0000, which no text of the database's can hold, is kept, and names its run.
///
/// Scenario: a start of the run `a` is kept with the key of U+0000 and then `k`; then a start of the run `b` with the same key, and the run that the key names.
///
/// Expected behavior:
/// - the first start is kept;
/// - the second is answered with `a`, and the key names `a`.
#[test]
fn a_key_that_holds_u_0000_is_kept_and_names_its_run() {
    kept_and_named("\u{0}k");
}

/// A key that the adapter kept is found in plain SQL by the expression that the crate's head gives.
///
/// Scenario: two starts are kept, of `a` with a key past ASCII, `bestellung-ü✓`, and of `b` with the key `order-43`; the run whose `key_sha256` is the expression's over the first key is read from the table.
///
/// Expected behavior:
/// - it is `a` alone.
#[test]
fn a_run_is_found_by_its_key_in_plain_sql() {
    let Some(place) = database("keys_in_sql") else {
        return;
    };
    run(async {
        let (pool, tables) = store(&place).await;
        for (run, key) in [("a", "bestellung-ü✓"), ("b", "order-43")] {
            let kept = tables.start(&shop(), &start(run, Some(key))).await;
            assert_eq!(kept, Ok(Keep::Kept));
        }

        let found = texts(
            &place,
            &pool,
            "SELECT run FROM @runs_keys WHERE space = 'shop' AND workflow = 'orders' \
             AND key_sha256 = encode(sha256(convert_to('bestellung-ü✓', 'UTF8')), 'hex')",
        )
        .await;

        assert_eq!(found, ["a"]);
    });
}
