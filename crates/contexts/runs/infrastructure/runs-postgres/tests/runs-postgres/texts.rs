// SPDX-License-Identifier: Apache-2.0
//! The two facts of the database that bound the texts that it can keep: it takes no text that holds U+0000, and no row of an index past 2,704 bytes. What a call answers of each, and that nothing of it is kept; and that a value that holds U+0000 inside a `started` is kept, since JSON escapes it.

use kept_runs::{Keep, KeptRuns, NotKept, NotRead};
use kept_starts::KeptStarts;
use serde_json::json;

use crate::made::{as_started, key, part, shop, start, write};
use crate::place::{database, run};
use crate::store::{dense, run_of, store, unreached};

/// A run whose id holds U+0000 is one that is not kept, and the database is not asked for it.
///
/// Scenario: an adapter over a database that is not there, which answers each call that asks the database anything that it is unavailable, is asked for the record of a run whose id is `a`, U+0000 and `b`, and for what its start was kept with; and a write of its record is made. The record of the run `a` is asked for too.
///
/// Expected behavior:
/// - no record and no start is given, and the write answers that no such run is kept;
/// - the record of `a` is unavailable.
#[test]
fn a_run_whose_id_holds_u_0000_is_not_kept_and_the_database_is_not_asked() {
    let Some(place) = database("nul") else {
        return;
    };
    let tables = unreached(place);
    run(async {
        let (space, id) = (shop(), run_of("a\0b"));

        assert_eq!(
            (
                tables.parts(&space, &id, None).await,
                tables.written(&space, &id).await,
                tables.write(&space, &id, &write(2, vec![])).await,
                tables.parts(&space, &run_of("a"), None).await,
            ),
            (
                Ok(None),
                Ok(None),
                Err(NotKept::NoRun),
                Err(NotRead::Unavailable),
            )
        );
    });
}

/// A start of a run whose id holds U+0000 is unavailable, with a key and with none, and it keeps nothing.
///
/// Scenario: a start of a run whose id is `a`, U+0000 and `b` is kept with a key, and with none; then the run that the key names is asked for, and the starts of pending runs.
///
/// Expected behavior:
/// - each start answers that it is unavailable;
/// - the key names no run, and no start is pending.
#[test]
fn a_start_of_a_run_whose_id_holds_u_0000_is_unavailable_and_keeps_nothing() {
    let Some(place) = database("nul_start") else {
        return;
    };
    run(async {
        let (_, tables) = store(&place).await;
        let space = shop();
        let keyed = start("a\0b", Some("order-42"));

        assert_eq!(
            [
                tables.start(&space, &keyed).await,
                tables.start(&space, &start("a\0b", None)).await,
            ],
            [Err(NotKept::Unavailable), Err(NotKept::Unavailable)]
        );
        assert_eq!(
            (
                tables
                    .named(&space, &keyed.workflow, &key("order-42"))
                    .await,
                tables.pending().await,
            ),
            (Ok(None), Ok(Vec::new()))
        );
    });
}

/// A start whose event and input hold U+0000 is kept and read back, since its `started` is written in JSON.
///
/// Scenario: a start of `a` whose event and input each hold a text with U+0000 is kept, and what it was kept with is read.
///
/// Expected behavior:
/// - it is kept, and its `started` is read back as it was given.
#[test]
fn a_started_whose_values_hold_u_0000_is_read_back() {
    let Some(place) = database("nul_inside") else {
        return;
    };
    run(async {
        let (_, tables) = store(&place).await;
        let space = shop();
        let mut given = start("a", None);
        given.started.event = json!({"note": "a\0b"});
        given.started.input = json!({"a\0b": "\0"});

        assert_eq!(tables.start(&space, &given).await, Ok(Keep::Kept));
        let written = tables.written(&space, &run_of("a")).await;
        assert_eq!(
            written.map(|written| written.map(|written| written.started)),
            Ok(Some(given.started))
        );
    });
}

/// A write whose part, or a start whose run's id, takes more than a row of an index holds is refused by the database, and is unavailable; it keeps nothing.
///
/// Scenario: the run `a` is kept; a write numbered 2 keeps a firing of a node whose id is 1,000 characters that do not compress, which stands in the firing's name and in its place, as a record writes both; then a write numbered 3 keeps a firing of a node whose id is 2,000 such, beside a token; and the record is asked for after 2, and a start of a run whose id is 5,000 such characters, with a key, is kept.
///
/// Expected behavior:
/// - the first write is made;
/// - the second is unavailable, and the record is numbered 2 with neither the firing nor the token;
/// - the start is unavailable, its run is not kept and its key names no run.
#[test]
fn a_text_past_a_row_of_an_index_is_unavailable_and_keeps_nothing() {
    let Some(place) = database("index_row") else {
        return;
    };
    run(async {
        let (_, tables) = store(&place).await;
        let (space, a) = (shop(), run_of("a"));
        tables.start(&space, &start("a", None)).await.unwrap();
        let firing = |length: usize, changed: u64| {
            let name = format!("{} []", dense(length));
            part("firings", &name, &name, changed)
        };
        let first = write(2, vec![firing(1_000, 2)]);
        let second = write(3, vec![firing(2_000, 3), part("tokens", "t", "0", 3)]);
        let named = dense(5_000);
        let long = start(&named, Some("order-42"));

        assert_eq!(
            (
                tables.write(&space, &a, &first).await,
                tables.write(&space, &a, &second).await,
                tables.start(&space, &long).await,
            ),
            (Ok(()), Err(NotKept::Unavailable), Err(NotKept::Unavailable))
        );
        let record = tables.parts(&space, &a, None).await.unwrap().unwrap();
        let mut parts = first.parts;
        parts.extend(as_started().parts);
        assert_eq!((record.number.get(), record.parts), (2, parts));
        assert_eq!(
            (
                tables.parts(&space, &run_of(&named), None).await,
                tables.named(&space, &long.workflow, &key("order-42")).await,
            ),
            (Ok(None), Ok(None))
        );
    });
}
