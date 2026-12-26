// SPDX-License-Identifier: Apache-2.0
//! The store's runner (local §1): a server, whose runner is local, writes its runner into a store that names none as it takes it, and does not start on a store that the other runner has served, whose version, tables and rows it leaves as they were; `migrate` makes the runner's table, whose move writes `local` into a store that keeps a run, and reads no runner and writes none of its own. A store is read and its runner planted through `kinegraph-store` and runs' adapter, as a server of either runner writes its own, and no test names SQLite's library.

use std::fs;
use std::num::NonZeroU64;
use std::path::{Path, PathBuf};

use at_once::at_once;
use graphs::{Digest, Name, WorkflowName};
use kept_runs::{KeptRuns as _, KeptStart};
use output::{ProgramRefusal, StoreRefused};
use runs::record::RecordWrite;
use runs::{RunId, ServerRunner, Started};
use runs_sqlite::Whose;
use serde_json::json;
use settings::Store;

use crate::migrating::version;
use crate::running::DEVELOPMENT;
use crate::settings::PRODUCTION;
use crate::shared::folder;
use crate::starting::{
    IN_PRODUCTION, development, migrated_in, production, refusal, refused_in, served_and_stopped,
};

/// The program's three moves, in their order.
const MOVES: [&str; 3] = [
    releases_sqlite::MAKE_TABLES,
    runs_sqlite::MAKE_TABLES,
    runs_sqlite::MAKE_RUNNER_TABLE,
];

/// Returns the store in the file at `data`, opened by `kinegraph-store`'s `migrate` with the program's moves, which moves nothing where the store is at the program's version.
fn opened(data: &Path) -> store::Opened {
    let store = Store::Sqlite {
        data: data.to_path_buf(),
    };
    store::migrate(&store, &MOVES, store::BUSY).unwrap()
}

/// Returns the word of the runner that the store at `data` names, or none where it names none.
fn runner(data: &Path) -> Option<String> {
    opened(data)
        .connection
        .query_row("SELECT max(runner) FROM runs_runner", [], |row| row.get(0))
        .unwrap()
}

/// Returns the two bytes of the header of the file at `data` that say its journal, at offsets 18 and 19 of SQLite's file format: 1 and 1 in the rollback journal, 2 and 2 in the write-ahead log.
fn journal(data: &Path) -> [u8; 2] {
    let file = fs::read(data).unwrap();
    [file[18], file[19]]
}

/// Makes development's store in the folder `at` at version 2, by the program's two first moves, with the run `a` started in `shop` and ended there through runs' adapter, and returns its file.
fn older_with_a_run(at: &Path) -> PathBuf {
    let data = development(at);
    let store = Store::Sqlite { data: data.clone() };
    let older = store::migrate(&store, &MOVES[..2], store::BUSY).unwrap();
    let runs = runs_sqlite::Tables::new(older.further().unwrap());
    let shop = "shop".parse().unwrap();
    let run = RunId("a".to_owned());
    let start = KeptStart {
        workflow: WorkflowName::written("orders").unwrap(),
        key: None,
        revision: Digest::from_sha256([7; 32]),
        started: Started {
            run: run.clone(),
            trigger: Name::written("by_hand").unwrap(),
            event: json!({}),
            input: json!({}),
            space: "shop".parse().unwrap(),
        },
        at: "2026-12-26T12:00:00Z".parse().unwrap(),
        record: RecordWrite {
            number: NonZeroU64::MIN,
            parts: Vec::new(),
            ends: false,
        },
    };
    let ending = RecordWrite {
        number: NonZeroU64::MIN.saturating_add(1),
        parts: Vec::new(),
        ends: true,
    };
    assert!(at_once(runs.start(&shop, &start)).unwrap().is_ok());
    assert!(at_once(runs.write(&shop, &run, &ending)).unwrap().is_ok());
    drop((runs, older));
    assert_eq!(version(&data), 2);
    data
}

/// Writes the Temporal runner into the store at `data`, which names none, through runs' adapter, as a server of that runner writes it.
fn served_by_the_other(data: &Path) {
    let opened = opened(data);
    let runs = runs_sqlite::Tables::new(opened.further().unwrap());
    assert_eq!(runs.runner_written(ServerRunner::Temporal), Ok(Whose::This));
}

/// A server writes its runner, the local runner, into a store that names none, in either mode.
///
/// Scenario: `serve` is started in development in an empty folder, and in production over a store that `migrate` made; each is stopped once it listens.
///
/// Expected behavior:
/// - each listens, and ends when it is stopped;
/// - the store that `migrate` made names no runner before the server starts;
/// - each store names `local` once the server has ended.
#[test]
fn a_server_writes_its_runner_into_a_store_that_holds_none() {
    let made = folder("runners-made");
    let migrated = folder("runners-migrated");
    assert!(
        migrated_in(&migrated, &["--config", PRODUCTION])
            .status
            .success()
    );
    let before = runner(&production(&migrated));

    let stopped = [
        served_and_stopped(&made, &DEVELOPMENT),
        served_and_stopped(&migrated, &IN_PRODUCTION),
    ];

    assert_eq!(stopped, [true, true]);
    assert_eq!(before, None);
    assert_eq!(
        [runner(&development(&made)), runner(&production(&migrated))],
        [Some("local".to_owned()), Some("local".to_owned())]
    );
}

/// A server does not start on a store that the other runner has served: it is refused as `other_runner` before the server listens, and what the store holds is left as it was; a store in the write-ahead log is left byte for byte, and one in the rollback journal is in the write-ahead log once the server has opened it.
///
/// Scenario: in each mode, `migrate` makes the store, and the Temporal runner is written into it; then the same in development, the store put in the rollback journal once the runner is written; `serve` is started over each.
///
/// Expected behavior:
/// - standard output is the line of the refusal `store_refused` with `other_runner` alone, nothing on standard error, and exit 4, `refused`, each time;
/// - each store is at version 3 and names `temporal`;
/// - the two stores in the write-ahead log hold the bytes that they held before the start;
/// - the store in the rollback journal says so in its header before the start, and says the write-ahead log after it.
#[test]
fn a_server_does_not_start_on_a_store_that_the_other_runner_served_and_leaves_what_it_holds() {
    let in_development = folder("runners-other-development");
    let in_production = folder("runners-other-production");
    let in_the_journal = folder("runners-other-journal");
    let stores = [
        (
            &in_development,
            &[][..],
            &DEVELOPMENT[..],
            development(&in_development),
        ),
        (
            &in_production,
            &["--config", PRODUCTION][..],
            &IN_PRODUCTION[..],
            production(&in_production),
        ),
        (
            &in_the_journal,
            &[][..],
            &DEVELOPMENT[..],
            development(&in_the_journal),
        ),
    ];
    let mut journals = Vec::new();
    for (at, settings, words, data) in &stores {
        assert!(migrated_in(at, settings).status.success());
        served_by_the_other(data);
        if *at == &in_the_journal {
            opened(data)
                .connection
                .execute_batch("PRAGMA journal_mode = DELETE")
                .unwrap();
        }
        let before = (*at != &in_the_journal).then(|| fs::read(data).unwrap());
        let journal_before = journal(data);

        let refused = refused_in(at, words);

        assert_eq!(
            refused,
            refusal(&ProgramRefusal::StoreRefused(StoreRefused::OtherRunner)),
            "{words:?}"
        );
        if *at == &in_the_journal {
            journals.push((journal_before, journal(data)));
        } else {
            assert!(before == Some(fs::read(data).unwrap()), "{words:?}");
        }
        assert_eq!(version(data), 3, "{words:?}");
        assert_eq!(runner(data), Some("temporal".to_owned()), "{words:?}");
    }
    assert_eq!(journals, [([1, 1], [2, 2])]);
}

/// `migrate` makes the runner's table, whose move writes `local` into a store that keeps a run, and reads no runner and writes none of its own: a store that it makes names none, a store that the other runner has served is moved as any other, and an older store that keeps a run names `local` once it is moved.
///
/// Scenario: `migrate` is run in an empty folder; the Temporal runner is written into the store that it made; `migrate` is run again; then `migrate` is run on a store at version 2 that keeps a run.
///
/// Expected behavior:
/// - each exits 0; the second finds the store at 3 and leaves it there, and the third finds its store at 2 and leaves it at 3;
/// - the store names no runner after the first, and `temporal` after the second;
/// - the older store names `local`.
#[test]
fn migrate_writes_no_runner_of_its_own_and_its_move_names_the_local_runner_where_a_run_is_kept() {
    let at = folder("runners-migrate");
    let data = development(&at);
    let older = folder("runners-migrate-older");
    let older_data = older_with_a_run(&older);

    let first = migrated_in(&at, &[]);
    let after_first = runner(&data);
    served_by_the_other(&data);
    let second = migrated_in(&at, &[]);
    let third = migrated_in(&older, &[]);

    let result = |ran: &std::process::Output| String::from_utf8(ran.stdout.clone()).unwrap();
    assert!(first.status.success(), "{first:?}");
    assert_eq!(after_first, None);
    assert!(second.status.success(), "{second:?}");
    assert!(
        result(&second).contains(r#""result":{"left":3,"found":3}"#),
        "{second:?}"
    );
    assert_eq!(runner(&data), Some("temporal".to_owned()));
    assert!(third.status.success(), "{third:?}");
    assert!(
        result(&third).contains(r#""result":{"left":3,"found":2}"#),
        "{third:?}"
    );
    assert_eq!(runner(&older_data), Some("local".to_owned()));
}

/// A server in development runs the third move over an older store that keeps a run, and serves it as the local runner's. That the move itself writes `local` there is held by runs-sqlite's `a_store_moved_with_a_run_in_it_is_the_local_runner_s`.
///
/// Scenario: development's store is made at version 2, by the program's two first moves, and a run is started in `shop` and ended there through runs' adapter; `serve` is started in development over it, and stopped once it listens.
///
/// Expected behavior:
/// - it listens, and ends when it is stopped;
/// - the store is at version 3, and names `local`.
#[test]
fn a_development_server_moves_an_older_store_with_a_run_and_serves_it_as_the_local_runner_s() {
    let at = folder("runners-older-with-a-run");
    let data = older_with_a_run(&at);

    let stopped = served_and_stopped(&at, &DEVELOPMENT);

    assert!(stopped);
    assert_eq!(version(&data), 3);
    assert_eq!(runner(&data), Some("local".to_owned()));
}
