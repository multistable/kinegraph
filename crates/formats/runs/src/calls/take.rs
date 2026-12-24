// SPDX-License-Identifier: Apache-2.0
//! `take`: a worker asks for jobs of the kinds that it carries, and is answered with the attempts that it is handed (worker §3, API §7.1).
//!
//! 1 to 100 jobs, which API §7.1 sets, is its type's, [`MaxJobs`], and a wait of 60 seconds at most, which API §6 sets, is its type's, [`WaitSeconds`], which `read` takes too. API §7.1 asks that at least one of `kinds` and `namespaces` hold something; this build states no `namespaces` (providers §4), so a take names one kind at least: a [`Take`] of no kind is made and written as it is, and refused where it is read.

use schemars::JsonSchema;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};

use graphs::{KindAndVersion, One};

use crate::{Job, MaxJobs, WaitSeconds};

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
    pub max_jobs: MaxJobs,
    /// How long the worker will wait for a job, in seconds. Left out, it waits for none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wait_seconds: Option<WaitSeconds>,
}

/// The body of `take`, as it is written, before a body of no kind is refused.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    protocol: One,
    name: String,
    build: String,
    kinds: Vec<KindAndVersion>,
    max_jobs: MaxJobs,
    #[serde(default, deserialize_with = "crate::present")]
    wait_seconds: Option<WaitSeconds>,
}

impl<'de> Deserialize<'de> for Take {
    /// Reads a body from an object alone, with each member that the call takes in the form that its schema states and no other member, and refuses one of no kind.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let Written {
            protocol,
            name,
            build,
            kinds,
            max_jobs,
            wait_seconds,
        } = super::object(deserializer)?;
        if kinds.is_empty() {
            return Err(D::Error::custom("no kind"));
        }
        Ok(Self {
            protocol,
            name,
            build,
            kinds,
            max_jobs,
            wait_seconds,
        })
    }
}

/// What `take` answers: the attempts that the worker is handed, which may be none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TakeReply {
    /// The attempts that the worker is handed, at most as many as it said it would take.
    pub jobs: Vec<Job>,
}
