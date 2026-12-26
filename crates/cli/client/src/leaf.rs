// SPDX-License-Identifier: Apache-2.0
//! What a host hands a leaf that asks a server, the leaf's time, and the faults of the program's own where its line is not made.
//!
//! The work of such a leaf runs on a runtime of its own, one thread's, and ends where the time that its description states is up, whatever call is open (command line §7).

use std::collections::HashMap;
use std::ffi::OsString;
use std::fmt;
use std::future::Future;
use std::num::NonZeroU32;
use std::time::Duration;

use output::{LeafTimedOut, ProgramRefusal, Unmade, Unwritten};

use crate::{Files, Variables};

/// What a host hands a leaf that asks a server.
pub struct Asking<'a> {
    /// The variables of command line §6, judged before `--help`.
    pub judged: Variables,
    /// The process's variables, which name the certificates that verify an `https://` server.
    pub variables: &'a HashMap<OsString, OsString>,
    /// The caller's side of the files that the leaf reads and writes.
    pub files: Files<'a>,
}

/// A fault of the program's own, where a leaf's line is not made: no reason names it, and the host says it and exits 1.
#[derive(Debug)]
pub enum Fault {
    /// A line is not made.
    Unmade(Unmade),
    /// A result is not written as JSON.
    Unwritten(Unwritten),
    /// The system gives no runtime to run the leaf's work on.
    Runtime(std::io::Error),
}

impl fmt::Display for Fault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unmade(unmade) => unmade.fmt(formatter),
            Self::Unwritten(unwritten) => unwritten.fmt(formatter),
            Self::Runtime(error) => write!(formatter, "no runtime runs the leaf: {error}"),
        }
    }
}

impl std::error::Error for Fault {}

impl From<Unmade> for Fault {
    fn from(unmade: Unmade) -> Self {
        Self::Unmade(unmade)
    }
}

impl From<Unwritten> for Fault {
    fn from(unwritten: Unwritten) -> Self {
        Self::Unwritten(unwritten)
    }
}

/// Returns what `work` gives, run on a runtime of one thread with its sockets and its time, or none where `timeout_seconds` pass first, which ends whatever `work` has open.
///
/// # Errors
///
/// [`Fault::Runtime`] where the system gives no runtime.
pub fn within<T>(
    timeout_seconds: NonZeroU32,
    work: impl Future<Output = T>,
) -> Result<Option<T>, Fault> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(Fault::Runtime)?;
    let time = Duration::from_secs(u64::from(timeout_seconds.get()));
    Ok(runtime.block_on(async { tokio::time::timeout(time, work).await.ok() }))
}

/// Returns the refusal of a leaf whose time, `timeout_seconds`, was up before it finished.
#[must_use]
pub const fn timed_out(timeout_seconds: NonZeroU32) -> ProgramRefusal {
    ProgramRefusal::LeafTimedOut(LeafTimedOut {
        timeout_seconds: timeout_seconds.get(),
    })
}
