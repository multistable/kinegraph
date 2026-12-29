// SPDX-License-Identifier: Apache-2.0
//! The adapter passes both ports' suites, over a database in a file and over one in memory.

use std::collections::BTreeSet;
use std::num::NonZeroU32;

use access::Space;
use at_once::at_once;
use kept_deployments::KeptDeployments;
use kinegraph_releases_sqlite::Tables;

use crate::files::{connection, database, in_memory};
use crate::kept::{over, revision};
use crate::shared::PATIENT;

/// Returns the two spaces that the suites are run over.
fn spaces() -> (Space, Space) {
    ("shop".parse().unwrap(), "audit".parse().unwrap())
}

/// Keeps a deployment in each of `spaces` through `tables`, the first that each has.
fn deploy_in(tables: &Tables, spaces: &[&Space]) {
    let made = revision("orders", 1, "{}", &[]);
    for space in spaces {
        assert_eq!(
            at_once(tables.keep(space, &over(0, &[&made]))),
            Some(Ok(NonZeroU32::MIN))
        );
    }
}

/// The adapter keeps to the port that keeps the deployments, over a file.
///
/// Scenario: the port's suite is run over the adapter on a new database in a file, with releases' tables made in it.
///
/// Expected behavior:
/// - it passes when it is first asked.
#[test]
fn over_a_file_it_keeps_to_the_port_of_the_deployments() {
    let path = database("kept-on-a-file");
    let tables = Tables::new(connection(&path, PATIENT));
    let (space, other) = spaces();

    assert_eq!(
        at_once(kept_deployments::suite(&tables, &space, &other)),
        Some(Ok(()))
    );
}

/// The adapter keeps to the port that keeps the deployments, in memory.
///
/// Scenario: the port's suite is run over the adapter on a new database in memory, with releases' tables made in it.
///
/// Expected behavior:
/// - it passes when it is first asked.
#[test]
fn in_memory_it_keeps_to_the_port_of_the_deployments() {
    let (space, other) = spaces();

    assert_eq!(
        at_once(kept_deployments::suite(&in_memory(), &space, &other)),
        Some(Ok(()))
    );
}

/// The adapter names the spaces in which something was deployed, and no other, over a file.
///
/// Scenario: on a new database in a file, nothing is deployed and access's suite is run; then a deployment is kept in each of two spaces and it is run again.
///
/// Expected behavior:
/// - it passes with no space, and then with the two.
#[test]
fn over_a_file_it_names_the_spaces_deployed_in() {
    let path = database("spaces-on-a-file");
    let tables = Tables::new(connection(&path, PATIENT));
    let (space, other) = spaces();

    assert_eq!(
        at_once(deployed_spaces::suite(&tables, &BTreeSet::new())),
        Some(Ok(()))
    );
    deploy_in(&tables, &[&space, &other]);
    assert_eq!(
        at_once(deployed_spaces::suite(
            &tables,
            &BTreeSet::from([space, other])
        )),
        Some(Ok(()))
    );
}

/// The adapter names the spaces in which something was deployed, and no other, in memory.
///
/// Scenario: on a new database in memory, nothing is deployed and access's suite is run; then a deployment is kept in one space and it is run again.
///
/// Expected behavior:
/// - it passes with no space, and then with the one.
#[test]
fn in_memory_it_names_the_spaces_deployed_in() {
    let tables = in_memory();
    let (space, _) = spaces();

    assert_eq!(
        at_once(deployed_spaces::suite(&tables, &BTreeSet::new())),
        Some(Ok(()))
    );
    deploy_in(&tables, &[&space]);
    assert_eq!(
        at_once(deployed_spaces::suite(&tables, &BTreeSet::from([space]))),
        Some(Ok(()))
    );
}
