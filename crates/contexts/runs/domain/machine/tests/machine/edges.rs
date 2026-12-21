// SPDX-License-Identifier: Apache-2.0
//! The state of an edge that reads a firing, against foundations §2.2: what it reads of a settled firing by the port that it leaves, no state before the firing settles, and a guard that cannot be evaluated.

use std::convert::Infallible;

use kinegraph_machine::{EdgeState, ErrorEdge, Port, edge_state};
use runs::Phase;

/// The ports that an edge may leave, as its state reads them.
const PORTS: [Port; 5] = [
    Port::Error,
    Port::Active(ErrorEdge::Present),
    Port::Active(ErrorEdge::Absent),
    Port::Inactive(ErrorEdge::Present),
    Port::Inactive(ErrorEdge::Absent),
];

/// A guard's failure to be evaluated.
#[derive(Debug, PartialEq)]
struct Unevaluated;

/// Returns the state of an edge where its guard holds, and where it is false.
fn states(source: Phase, port: Port) -> (Option<EdgeState>, Option<EdgeState>) {
    let read = |holds| edge_state(source, port, || Ok::<_, Infallible>(holds)).unwrap();
    (read(true), read(false))
}

/// An edge reads a settled firing by the port that it leaves: taken where the firing made its port active, or failed with the edge on the `error` port, and its guard holds; failed where the firing failed with no edge on its `error` port, or is `upstream_failed`; and not taken in every other case.
///
/// Scenario: an edge that leaves each port, the `error` port or another, active or not, of a node with an `error` edge or with none, reads that node's firing in each of the five settled phases, with a guard that holds and with one that is false.
///
/// Expected behavior:
/// - each of the 25 pairs of a phase and a port gives the state of its row, where the guard holds and where it is false.
#[test]
fn an_edge_reads_a_settled_firing_by_the_port_that_it_leaves() {
    use EdgeState::{Failed, NotTaken, Taken};
    let rows = [
        // By the ports in the order of `PORTS`, each where the guard holds and where it is false.
        (
            Phase::Succeeded,
            [
                (NotTaken, NotTaken),
                (Taken, NotTaken),
                (Taken, NotTaken),
                (NotTaken, NotTaken),
                (NotTaken, NotTaken),
            ],
        ),
        (
            Phase::Failed,
            [
                (Taken, NotTaken),
                (NotTaken, NotTaken),
                (Failed, Failed),
                (NotTaken, NotTaken),
                (Failed, Failed),
            ],
        ),
        (Phase::Skipped, [(NotTaken, NotTaken); 5]),
        (Phase::UpstreamFailed, [(Failed, Failed); 5]),
        (Phase::Cancelled, [(NotTaken, NotTaken); 5]),
    ];
    for (source, row) in rows {
        for (port, (holds, not)) in PORTS.into_iter().zip(row) {
            let expected = (Some(holds), Some(not));
            assert_eq!(states(source, port), expected, "{source:?} by {port:?}");
        }
    }
}

/// An edge has no state while the firing that it reads has not settled, so no join that reads it judges yet, and its guard is not read.
///
/// Scenario: an edge that leaves each port reads a firing that is pending and one that is running, with a guard that cannot be evaluated.
///
/// Expected behavior:
/// - the edge has no state, and nothing fails.
#[test]
fn an_edge_has_no_state_while_its_firing_has_not_settled() {
    for source in [Phase::Pending, Phase::Running] {
        for port in PORTS {
            assert_eq!(
                edge_state(source, port, || Err(Unevaluated)),
                Ok(None),
                "{source:?} by {port:?}"
            );
        }
    }
}

/// A guard that cannot be evaluated is never read as false: its failure is handed back, and only where the guard is read, which is where the edge would be taken were it to hold.
///
/// Scenario: an edge whose guard cannot be evaluated leaves each port and reads a firing in each of the five settled phases.
///
/// Expected behavior:
/// - by an active port of a firing that succeeded, and by the `error` port of one that failed, the guard's failure is handed back;
/// - in every other case the guard is not read, and the edge has the state that it has whatever its guard says.
#[test]
fn a_guard_that_cannot_be_evaluated_is_handed_back_where_it_is_read() {
    for source in Phase::ALL.into_iter().filter(|phase| phase.is_settled()) {
        for port in PORTS {
            let read = matches!(
                (source, port),
                (Phase::Succeeded, Port::Active(_)) | (Phase::Failed, Port::Error)
            );
            let expected = if read {
                Err(Unevaluated)
            } else {
                Ok(states(source, port).0)
            };
            assert_eq!(
                edge_state(source, port, || Err(Unevaluated)),
                expected,
                "{source:?} by {port:?}"
            );
        }
    }
}
