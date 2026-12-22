// SPDX-License-Identifier: Apache-2.0
//! What a worker is handed, as the tests make it: an attempt at a job of the shop's space. A folder of secrets of the test's own is the aids' `Folder`.

use std::num::NonZeroU32;

use graphs::{KindName, KindVersion, Name};
use runs::{Job, JobKey, Pointer, RunId, SecretRead, Tag, Work};
use serde_json::{Map, Value};

/// The trace under which every test's attempt is asked for.
pub(crate) const TRACE: &str = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";

/// Returns the first attempt at the job `k1` of the space `shop`, at the kind given, with its configuration and each read of a secret, by its name and its position.
pub(crate) fn handed(kind: &str, config: &Value, reads: &[(&str, Pointer)]) -> Job {
    let (name, version) = kind.split_once('@').unwrap();
    Job {
        key: JobKey("k1".to_owned()),
        attempt: NonZeroU32::MIN,
        space: "shop".parse().unwrap(),
        work: Work::Effect {
            kind: KindName(name.to_owned()),
            version: KindVersion(version.to_owned()),
            run: RunId("run-1".to_owned()),
            node: Name("refund".to_owned()),
            tag: Tag("[]".to_owned()),
            config: config.as_object().cloned().unwrap_or_else(Map::new),
            connection: None,
            secrets: (reads.iter())
                .map(|(name, at)| SecretRead::new(name.parse().unwrap(), at.clone()).unwrap())
                .collect(),
        },
        deadline: "2026-12-20T23:00:30Z".parse().unwrap(),
        trace: TRACE.to_owned(),
    }
}
