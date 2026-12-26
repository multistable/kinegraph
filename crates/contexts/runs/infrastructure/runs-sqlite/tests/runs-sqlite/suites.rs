// SPDX-License-Identifier: Apache-2.0
//! The adapter passes the suite of the port that keeps the runs, that of the port that keeps what a live run goes on from, and that of the port that reads back the starts that were written, each over a database in a file and over one in memory.

use access::Space;
use at_once::at_once;
use kinegraph_runs_sqlite::Tables;

use crate::files::{connection, database, in_memory};
use crate::shared::PATIENT;

/// Returns the two spaces that the suite is run over.
fn spaces() -> (Space, Space) {
    ("shop".parse().unwrap(), "audit".parse().unwrap())
}

/// Returns the two spaces that the starts' suite is run over, which it asks to be named so that the one that comes first byte by byte comes last with each `-` left out.
fn hyphened() -> (Space, Space) {
    ("shop-z".parse().unwrap(), "shopa".parse().unwrap())
}

/// The adapter keeps to the port that keeps the runs, over a file.
///
/// Scenario: the port's suite is run over the adapter on a new database in a file, with runs' tables made in it.
///
/// Expected behavior:
/// - it passes when it is first asked.
#[test]
fn over_a_file_it_keeps_to_the_port_of_the_runs() {
    let path = database("kept-on-a-file");
    let tables = Tables::new(connection(&path, PATIENT));
    let (space, other) = spaces();

    assert_eq!(
        at_once(kept_runs::suite(&tables, &space, &other)),
        Some(Ok(()))
    );
}

/// The adapter keeps to the port that keeps the runs, in memory.
///
/// Scenario: the port's suite is run over the adapter on a new database in memory, with runs' tables made in it.
///
/// Expected behavior:
/// - it passes when it is first asked.
#[test]
fn in_memory_it_keeps_to_the_port_of_the_runs() {
    let (space, other) = spaces();

    assert_eq!(
        at_once(kept_runs::suite(&in_memory(), &space, &other)),
        Some(Ok(()))
    );
}

/// The adapter keeps to the port that keeps what a live run goes on from, and to the port that keeps the runs, over a file.
///
/// Scenario: the live runs' suite is run over the adapter on a new database in a file, with runs' tables made in it.
///
/// Expected behavior:
/// - it passes each of its clauses when it is first asked.
#[test]
fn over_a_file_it_keeps_to_the_port_of_the_live_runs() {
    let path = database("live-on-a-file");
    let tables = Tables::new(connection(&path, PATIENT));
    let (space, other) = spaces();

    assert_eq!(
        at_once(kept_live_runs::suite(&tables, &space, &other)),
        Some(Ok(()))
    );
}

/// The adapter keeps to the port that keeps what a live run goes on from, and to the port that keeps the runs, in memory.
///
/// Scenario: the live runs' suite is run over the adapter on a new database in memory, with runs' tables made in it.
///
/// Expected behavior:
/// - it passes each of its clauses when it is first asked.
#[test]
fn in_memory_it_keeps_to_the_port_of_the_live_runs() {
    let (space, other) = spaces();

    assert_eq!(
        at_once(kept_live_runs::suite(&in_memory(), &space, &other)),
        Some(Ok(()))
    );
}

/// The adapter keeps to the port that reads back the starts that were written, and to the port that keeps the runs, over a file.
///
/// Scenario: the starts' suite is run over the adapter on a new database in a file, with runs' tables made in it.
///
/// Expected behavior:
/// - it passes each of its clauses when it is first asked.
#[test]
fn over_a_file_it_keeps_to_the_port_of_the_starts() {
    let path = database("starts-on-a-file");
    let tables = Tables::new(connection(&path, PATIENT));
    let (space, other) = hyphened();

    assert_eq!(
        at_once(kept_starts::suite(&tables, &space, &other)),
        Some(Ok(()))
    );
}

/// The adapter keeps to the port that reads back the starts that were written, and to the port that keeps the runs, in memory.
///
/// Scenario: the starts' suite is run over the adapter on a new database in memory, with runs' tables made in it.
///
/// Expected behavior:
/// - it passes each of its clauses when it is first asked.
#[test]
fn in_memory_it_keeps_to_the_port_of_the_starts() {
    let (space, other) = hyphened();

    assert_eq!(
        at_once(kept_starts::suite(&in_memory(), &space, &other)),
        Some(Ok(()))
    );
}
