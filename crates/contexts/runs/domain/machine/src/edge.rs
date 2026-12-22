// SPDX-License-Identifier: Apache-2.0
//! The state of an edge that reads a firing, from that firing and the port that the edge leaves (foundations §2.2).
//!
//! An edge reads a token, a firing or nothing under a tag (foundations §2.1), and [`edge_state`] reads only one that reads a firing. An edge has no state until that firing has settled, so a join that reads it waits. Its guard is read only where the edge would be taken were it to hold, and a guard that cannot be evaluated is never read as false: [`edge_state`] hands its failure back.

use runs::Phase;

/// The state of an edge under a tag, once what it reads has settled (foundations §2.2). A join takes one for each of its in-edges, whatever the edge reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeState {
    /// The edge reads a token and its guard holds; or it reads a firing that succeeded and made the edge's port active, or one that failed while the edge leaves its node's `error` port, and its guard holds.
    Taken,
    /// In every case that is neither taken nor failed: the edge reads nothing, its port was not active, its guard was false, its firing was skipped or cancelled, or its firing failed while another edge leaves its node's `error` port.
    NotTaken,
    /// The edge reads a firing that failed while no edge leaves its node's `error` port, or one that is `upstream_failed`.
    Failed,
}

/// The port that an edge leaves, as the edge's state reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Port {
    /// The node's `error` port. Nothing is emitted on it (foundations §2.3): an edge that leaves it reads the firing that failed.
    Error,
    /// Another port, which the firing made active.
    Active(ErrorEdge),
    /// Another port, which the firing did not make active.
    Inactive(ErrorEdge),
}

/// Whether the node has an `error` edge: an edge that leaves its `error` port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorEdge {
    /// It has one: that edge reads the firing that failed, and such a failure fails none of the node's other edges.
    Present,
    /// It has none: a failure of the node's firing fails each of its edges.
    Absent,
}

/// Returns the state of an edge that leaves `port` of a node and reads that node's firing, which is in `source`, or none while that firing has not settled.
///
/// `guard` evaluates the edge's guard, and is called only where the edge would be taken were it to hold: a firing that succeeded on an active port, or one that failed, read by its node's `error` port. An edge with no guard is given one that holds.
///
/// # Errors
///
/// Returns the guard's failure where it is called and cannot be evaluated, which is never read as false.
///
/// # Examples
///
/// ```
/// use std::convert::Infallible;
///
/// use kinegraph_machine::{EdgeState, ErrorEdge, Port, edge_state};
/// use runs::Phase;
///
/// let holds = || Ok::<_, Infallible>(true);
/// let active = Port::Active(ErrorEdge::Absent);
/// assert_eq!(edge_state(Phase::Succeeded, active, holds), Ok(Some(EdgeState::Taken)));
/// assert_eq!(edge_state(Phase::Failed, active, holds), Ok(Some(EdgeState::Failed)));
/// assert_eq!(edge_state(Phase::Running, active, holds), Ok(None));
/// ```
pub fn edge_state<E>(
    source: Phase,
    port: Port,
    guard: impl FnOnce() -> Result<bool, E>,
) -> Result<Option<EdgeState>, E> {
    let state = match (source, port) {
        // An edge has a state once what it reads has settled.
        (Phase::Pending | Phase::Running, Port::Error | Port::Active(_) | Port::Inactive(_)) => {
            return Ok(None);
        }
        // Taken where its guard holds.
        (Phase::Succeeded, Port::Active(_)) | (Phase::Failed, Port::Error) => {
            if guard()? {
                EdgeState::Taken
            } else {
                EdgeState::NotTaken
            }
        }
        // A failure of a node with no `error` edge fails every edge of the node.
        (Phase::Failed, Port::Active(ErrorEdge::Absent) | Port::Inactive(ErrorEdge::Absent))
        | (Phase::UpstreamFailed, Port::Error | Port::Active(_) | Port::Inactive(_)) => {
            EdgeState::Failed
        }
        // Every other case.
        (Phase::Succeeded, Port::Error | Port::Inactive(_))
        | (Phase::Failed, Port::Active(ErrorEdge::Present) | Port::Inactive(ErrorEdge::Present))
        | (Phase::Skipped | Phase::Cancelled, Port::Error | Port::Active(_) | Port::Inactive(_)) => {
            EdgeState::NotTaken
        }
    };
    Ok(Some(state))
}
