// SPDX-License-Identifier: Apache-2.0
//! The folder of a first session over a store in Postgres, under each runner: `dev` is told a store in a schema of the tests' database, in place of the one that it keeps in the project's folder, and a run of the project that `init` wrote, whose worker's program is in Python, completes as the session's own did (laws W1 and W8).
//!
//! The cases share one first session ([`left`]), which is made once, by the first case that asks for it, and has ended before either case uses its folder or the copy of it: the one under the local runner takes its folder as the session left it, and the one under the Temporal runner the copy, which its author edits. Each has a schema of its own, which no other server serves, in the database that `KINEGRAPH_TEST_POSTGRES_URL` names, and is not run where the variable is not set.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::Command;
use std::sync::OnceLock;

use postgres::Database;
use runs::RunId;
use serde_json::{Value, json};

use super::{ON_TEMPORAL, Session, changed, held, part_named};
use crate::dev_process::{DevProcess, NAMESPACE};
use crate::developed::developed;
use crate::going_on::on_postgres::{in_schema, numbers, runner};
use crate::initialized::manifests;
use crate::migrating::on_postgres::named;
use crate::place::database;
use crate::serving::on_temporal::temporal_settings;
use crate::shared::folder;
use crate::telling_the_runner::attempts;

/// The first session that the cases share, and the copy of its project's folder.
struct Left {
    /// The session, whose project's folder stands as it left it.
    session: Session,
    /// The folder that holds the copy, `refunds`, with every file that the session left in the project's, uv's environment and `dev`'s store among them: [`left`] holds it to that folder, file by file, but for those that [`held`] leaves out.
    copied: PathBuf,
}

/// Returns the first session that the cases share, run to its end, with the copy of what it left, both made once in a run of the tests. Holds the copy to the folder that it was made from, before either case uses one of the two: each file that [`held`] gives of that folder stands in the copy with the same bytes, and it gives no other of the copy.
fn left() -> &'static Left {
    static LEFT: OnceLock<Left> = OnceLock::new();
    LEFT.get_or_init(|| {
        let session = Session::ended("first-session-on-postgres");
        let copied = folder("first-session-on-postgres-temporal");
        let made = Command::new("/bin/cp")
            .arg("-RPp")
            .args([&session.refunds, &copied])
            .status()
            .unwrap();
        assert!(made.success(), "the project's folder was not copied");
        let (wanted, copy) = (held(&session.refunds), held(&copied.join("refunds")));
        assert_eq!(
            changed(&wanted, &copy),
            BTreeSet::new(),
            "the copy is not the project's folder"
        );
        Left { session, copied }
    })
}

/// Holds that the run of `read`, a line of `runs read`, made one attempt at `greet`, which ended with no failure; and that the store in the schema of `place` holds that run alone, and names the runner `word`.
fn kept_in(place: &Database, read: &Value, word: &str) {
    let attempts = attempts(&read["result"], "greet");
    assert_eq!(attempts, [(&json!(1), true, &Value::Null)], "{read}");
    let run = read["result"]["run"]["run"].as_str().unwrap();
    let kept: Vec<RunId> = numbers(place).into_keys().collect();
    assert_eq!(kept, [RunId(run.to_owned())]);
    assert_eq!(runner(place).as_deref(), Some(word));
}

/// The folder of a first session runs over a store in Postgres as it stands: `dev`, told the store by its variables alone, carries a run of the project to its end there, and leaves the store that it kept in the project's folder as it was.
///
/// Scenario: a first session has ended, which left uv's environment and `dev`'s store in the project's folder; `dev` of that folder is run as the session ran it, by `test`'s next action as it is written, with the variables of a store in the case's empty schema beside the session's own; a run is started by the `start` of its `ready`, waited for and read, and `dev` is told to end, each as the session had it.
///
/// Expected behavior:
/// - the run completes, greeting Ada, with one attempt at `greet`, ended with no failure;
/// - `dev`, told to end, ends well, and no program that it started runs;
/// - every file that the session left in the project's folder holds what it held, `dev`'s store among them, and none stands beside them: all but uv's lock and environment, and Python's `__pycache__`;
/// - the schema holds the store, with that run alone, and names the local runner.
#[test]
fn the_folder_of_a_first_session_runs_over_a_postgres_store() {
    let Some(place) = database("session") else {
        return;
    };
    let session = &left().session;
    let wanted = held(&session.refunds);
    let (url, schema) = named(&place);
    let mut told = session.variables.clone();
    told.extend([
        ("KINEGRAPH_STORE_KIND".into(), "postgres".into()),
        (
            "KINEGRAPH_STORE_URL".into(),
            format!("{url}?sslmode=disable").into(),
        ),
        ("KINEGRAPH_STORE_SCHEMA".into(), schema.into()),
    ]);

    let read = developed(&session.at, &session.dev, &told);

    let left = held(&session.refunds);
    assert_eq!(changed(&wanted, &left), BTreeSet::new());
    kept_in(&place, &read, "local");
}

/// The folder of a first session runs on Temporal over a store in Postgres once its author has named the library's part for Temporal, and has changed nothing else of the project (law W8).
///
/// Scenario: a first session has ended, and its project's folder, with the store of the local runner in it, is copied; in the copy, `pyproject.toml` requires `kinegraph[temporal]` in place of `kinegraph`, and the project's program is asked for its manifests, so that uv installs what the edit adds before any `dev` waits for it; then, over Temporal's development server, `dev` is started with a settings file that names a store in the case's empty schema, the Temporal runner, its address and its Temporal namespace; a run is started by the `start` of its `ready`, waited for and read, and `dev` is told to end, each as the session had it. The case needs what the first session's own case on Temporal needs.
///
/// Expected behavior:
/// - the run completes, greeting Ada, with one attempt at `greet`, ended with no failure;
/// - `dev`, told to end, ends well, and no program that it started runs;
/// - of the files that the session left in the project's folder, and of any beside them, `pyproject.toml` alone has changed, and holds that edit: all but uv's lock and environment, and Python's `__pycache__`;
/// - the schema holds the store, with that run alone, and names the Temporal runner.
#[test]
fn the_folder_of_a_first_session_runs_on_temporal_over_a_postgres_store() {
    let Some(place) = database("session_temporal") else {
        return;
    };
    let Left { session, copied } = left();
    let refunds = copied.join("refunds");
    let mut wanted = held(&refunds);
    wanted.insert("pyproject.toml".into(), part_named(&refunds));
    let _given = manifests(&refunds, &session.variables);
    let temporal = DevProcess::listening();
    let store = in_schema(&place, "");
    temporal_settings(copied, &store, &temporal.address(), NAMESPACE);

    let written = format!("kinegraph dev {}", ON_TEMPORAL.join(" "));
    let read = developed(copied, &written, &session.variables);

    let left = held(&refunds);
    assert_eq!(changed(&wanted, &left), BTreeSet::new());
    kept_in(&place, &read, "temporal");
}
