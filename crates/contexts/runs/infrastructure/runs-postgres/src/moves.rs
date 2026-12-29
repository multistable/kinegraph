// SPDX-License-Identifier: Apache-2.0
//! runs' tables: their names in the store's schema, and the two moves that make them, whose texts are a stored format: a store that a move has moved is never moved by it again, so no text here changes once a build has made a store by it, and a change of a table is a move of its own.

use postgres::Schema;

/// The names of runs' nine tables, each with the store's schema, as a statement writes it.
#[derive(Clone, Debug)]
pub(crate) struct Names {
    /// Each run kept: its revision's digest, its record's number, and whether it ended.
    pub(crate) records: String,
    /// Each start's key, as its SHA-256, with the run that it names.
    pub(crate) keys: String,
    /// The `started` of each run that has not ended, with its instant.
    pub(crate) started: String,
    /// Each part of a record.
    pub(crate) parts: String,
    /// Each occurrence of a live run after its `started`.
    pub(crate) occurrences: String,
    /// The last occurrence taken and the last given, of a live run.
    pub(crate) progress: String,
    /// Each attempt that a step opened.
    pub(crate) attempts: String,
    /// Each timer that is set.
    pub(crate) timers: String,
    /// The store's runner.
    pub(crate) runner: String,
}

impl Names {
    /// Returns the names of runs' tables in `schema`.
    pub(crate) fn in_schema(schema: &Schema) -> Self {
        Self {
            records: schema.table("runs_records"),
            keys: schema.table("runs_keys"),
            started: schema.table("runs_started"),
            parts: schema.table("runs_parts"),
            occurrences: schema.table("runs_occurrences"),
            progress: schema.table("runs_progress"),
            attempts: schema.table("runs_attempts"),
            timers: schema.table("runs_timers"),
            runner: schema.table("runs_runner"),
        }
    }
}

/// Returns runs' first move for a store in `schema`: the text of the statements that make its first eight tables and their indexes, as the crate's head describes them.
#[must_use]
pub fn make_tables(schema: &Schema) -> String {
    let names = Names::in_schema(schema);
    [kept(&names), live(&names)].concat()
}

/// Returns the statements that make the tables of the records, the keys, the starts' `started` and the parts, with their index.
fn kept(names: &Names) -> String {
    format!(
        r#"
CREATE TABLE {records} (
    space text COLLATE "C" NOT NULL,
    run text COLLATE "C" NOT NULL,
    digest text NOT NULL CHECK (digest ~ '^sha256:[0-9a-f]{{64}}$'),
    number bigint NOT NULL CHECK (number >= 1),
    ended boolean NOT NULL,
    PRIMARY KEY (space, run)
);

CREATE TABLE {keys} (
    space text COLLATE "C" NOT NULL,
    workflow text COLLATE "C" NOT NULL,
    key_sha256 text COLLATE "C" NOT NULL CHECK (key_sha256 ~ '^[0-9a-f]{{64}}$'),
    run text COLLATE "C" NOT NULL,
    PRIMARY KEY (space, workflow, key_sha256),
    FOREIGN KEY (space, run) REFERENCES {records} (space, run) DEFERRABLE INITIALLY DEFERRED
);

CREATE TABLE {started} (
    space text COLLATE "C" NOT NULL,
    run text COLLATE "C" NOT NULL,
    started text NOT NULL,
    at text NOT NULL,
    PRIMARY KEY (space, run),
    FOREIGN KEY (space, run) REFERENCES {records} (space, run)
);

CREATE TABLE {parts} (
    space text COLLATE "C" NOT NULL,
    run text COLLATE "C" NOT NULL,
    kind text COLLATE "C" NOT NULL,
    name text COLLATE "C" NOT NULL,
    place text COLLATE "C" NOT NULL,
    changed bigint NOT NULL CHECK (changed >= 1),
    text text NOT NULL,
    PRIMARY KEY (space, run, kind, name),
    FOREIGN KEY (space, run) REFERENCES {records} (space, run)
);

CREATE INDEX runs_parts_in_order ON {parts} (space, run, kind, place, name);
"#,
        records = names.records,
        keys = names.keys,
        started = names.started,
        parts = names.parts,
    )
}

/// Returns the statements that make the tables of the occurrences, the progress, the attempts and the timers, with their indexes.
fn live(names: &Names) -> String {
    format!(
        r#"
CREATE TABLE {occurrences} (
    space text COLLATE "C" NOT NULL,
    run text COLLATE "C" NOT NULL,
    number bigint NOT NULL CHECK (number >= 2),
    at text NOT NULL,
    occurrence text NOT NULL,
    PRIMARY KEY (space, run, number),
    FOREIGN KEY (space, run) REFERENCES {records} (space, run)
);

CREATE TABLE {progress} (
    space text COLLATE "C" NOT NULL,
    run text COLLATE "C" NOT NULL,
    taken bigint NOT NULL CHECK (taken >= 0),
    given bigint NOT NULL CHECK (given >= 1 AND taken <= given),
    PRIMARY KEY (space, run),
    FOREIGN KEY (space, run) REFERENCES {records} (space, run)
);

CREATE TABLE {attempts} (
    space text COLLATE "C" NOT NULL,
    key text COLLATE "C" NOT NULL,
    run text COLLATE "C" NOT NULL,
    kind text NOT NULL,
    version text NOT NULL,
    ready_at text COLLATE "C" NOT NULL CHECK (char_length(ready_at) = 30 AND octet_length(ready_at) = 30),
    handed_out_at text,
    ended boolean NOT NULL,
    first_limit text NOT NULL CHECK (first_limit IN ('wait', 'lost', 'deadline')),
    first_limit_at text COLLATE "C" NOT NULL CHECK (char_length(first_limit_at) = 30 AND octet_length(first_limit_at) = 30),
    attempt text,
    PRIMARY KEY (space, key),
    FOREIGN KEY (space, run) REFERENCES {records} (space, run)
);

CREATE INDEX runs_attempts_waiting ON {attempts} (space, ready_at, key)
    WHERE handed_out_at IS NULL AND NOT ended AND attempt IS NOT NULL;

CREATE INDEX runs_attempts_of_a_run ON {attempts} (space, run);

CREATE INDEX runs_attempts_by_first_limit ON {attempts} (first_limit_at, key, space)
    WHERE NOT ended AND attempt IS NOT NULL;

CREATE TABLE {timers} (
    space text COLLATE "C" NOT NULL,
    run text COLLATE "C" NOT NULL,
    key text COLLATE "C" NOT NULL,
    at text COLLATE "C" NOT NULL CHECK (char_length(at) = 30 AND octet_length(at) = 30),
    PRIMARY KEY (space, run, key),
    FOREIGN KEY (space, run) REFERENCES {records} (space, run)
);

CREATE INDEX runs_timers_in_order ON {timers} (at, key, space, run);
"#,
        records = names.records,
        occurrences = names.occurrences,
        progress = names.progress,
        attempts = names.attempts,
        timers = names.timers,
    )
}

/// Returns runs' second move for a store in `schema`: the text of the statements that make `runs_runner` and write `local` into a store that keeps a run, as the crate's head describes it. It comes after [`make_tables`]'s in a host's list of moves.
#[must_use]
pub fn make_runner_table(schema: &Schema) -> String {
    let names = Names::in_schema(schema);
    format!(
        "
CREATE TABLE {runner} (
    store bigint NOT NULL PRIMARY KEY CHECK (store = 1),
    runner text NOT NULL
);

INSERT INTO {runner} (store, runner) SELECT 1, 'local' WHERE EXISTS (SELECT FROM {records});
",
        runner = names.runner,
        records = names.records,
    )
}
