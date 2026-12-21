// SPDX-License-Identifier: Apache-2.0
//! The state of an edge under a tag, from the firing that it reads (foundations §2.2).
//!
//! An edge has no state until that firing has settled, so a join that reads it waits. Its guard is read only where the edge would be taken but for it, and a guard that cannot be evaluated is neither true nor false: it fails the edge's target, which the caller is told by the guard's own failure.

use crate::Phase;

/// The state of an edge under a tag, once the firing that it reads has settled (foundations §2.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeState {
    /// The firing made the edge's port active, or failed with the edge on its node's `error` port, and the edge's guard holds.
    Taken,
    /// In every case that is neither taken nor failed: the port was not active, the guard was false, or the firing was skipped or cancelled.
    NotTaken,
    /// The firing failed and no edge leaves its node's `error` port, or the firing is `upstream_failed`.
    Failed,
}

/// The port that an edge leaves, as the edge's state reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Port {
    /// The node's `error` port, on which a failure of its firing travels.
    Error,
    /// Another port, which the firing made active.
    Active(ErrorPort),
    /// Another port, which the firing did not make active.
    Inactive(ErrorPort),
}

/// Whether any edge leaves the `error` port of a node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorPort {
    /// One does: a failure of the node's firing travels there, and fails none of its other edges.
    Used,
    /// None does: a failure of the node's firing fails each of its edges.
    Unused,
}

/// Returns the state of an edge that leaves `port` of a node whose firing, under the edge's tag, is in `source`, or none while that firing has not settled.
///
/// `guard` evaluates the edge's guard, and is called only where the edge would otherwise be taken: a firing that succeeded on an active port, or one that failed, read by its node's `error` port. An edge with no guard is given one that holds.
///
/// # Errors
///
/// Returns the guard's failure where it is called and cannot be evaluated. The edge then has no state, and its target fails (foundations §2.2).
///
/// # Examples
///
/// ```
/// use std::convert::Infallible;
///
/// use kinegraph_machine::{EdgeState, ErrorPort, Phase, Port, edge_state};
///
/// let holds = || Ok::<_, Infallible>(true);
/// let active = Port::Active(ErrorPort::Unused);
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
        // A failure that travels on no `error` port fails every edge of its node.
        (Phase::Failed, Port::Active(ErrorPort::Unused) | Port::Inactive(ErrorPort::Unused))
        | (Phase::UpstreamFailed, Port::Error | Port::Active(_) | Port::Inactive(_)) => {
            EdgeState::Failed
        }
        // Every other case.
        (Phase::Succeeded, Port::Error | Port::Inactive(_))
        | (Phase::Failed, Port::Active(ErrorPort::Used) | Port::Inactive(ErrorPort::Used))
        | (Phase::Skipped | Phase::Cancelled, Port::Error | Port::Active(_) | Port::Inactive(_)) => {
            EdgeState::NotTaken
        }
    };
    Ok(Some(state))
}
