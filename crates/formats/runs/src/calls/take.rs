// SPDX-License-Identifier: Apache-2.0
//! `take`: a worker asks for jobs of the kinds that it carries, and is answered with the attempts that it is handed (worker §3, API §7.1).
//!
//! The bounds that API §7.1 sets, at least one kind and 1 to 100 jobs, are stated by the schema alone: a [`Take`] out of them is made and written as it is. A wait of 60 seconds at most is its type's, [`WaitSeconds`], which `read` takes too.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use graphs::{KindAndVersion, One};

use crate::{Job, WaitSeconds};

/// The body of `take`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct Take {
    /// The protocol's version, which is `1`.
    pub protocol: One,
    /// The worker's name, which the engine shows beside what the worker took, and reads for nothing else.
    pub name: String,
    /// The worker's build, which the engine shows beside what the worker took, and reads for nothing else.
    pub build: String,
    /// The kinds that the worker carries, each by its name and its version.
    #[schemars(length(min = 1))]
    pub kinds: Vec<KindAndVersion>,
    /// How many jobs the worker will take.
    #[schemars(range(min = 1, max = 100))]
    pub max_jobs: u8,
    /// How long the worker will wait for a job, in seconds. Left out, it waits for none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wait_seconds: Option<WaitSeconds>,
}

/// What `take` answers: the attempts that the worker is handed, which may be none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TakeReply {
    /// The attempts that the worker is handed, at most as many as it said it would take.
    pub jobs: Vec<Job>,
}
