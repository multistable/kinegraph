// SPDX-License-Identifier: Apache-2.0
//! What the tests keep: a start in the space `shop`, with a key or none, and the writes and parts of its record. It names no type of the adapter's, so the store's module's own tests read it too, by its path.

use std::num::NonZeroU64;

use access::Space;
use graphs::{Digest, Name, WorkflowName};
use kept_runs::KeptStart;
use runs::record::{PartKind, PartText, RecordWrite};
use runs::{Occurrence, RunId, StartKey};
use serde_json::json;

/// Returns the space `shop`, in which the tests keep their starts.
pub(crate) fn shop() -> Space {
    "shop".parse().unwrap()
}

/// Returns the workflow `orders`, of which each start is.
pub(crate) fn orders() -> WorkflowName {
    WorkflowName::written("orders").unwrap()
}

/// Returns the start's key that `text` writes.
pub(crate) fn key(text: &str) -> StartKey {
    StartKey::new(text.to_owned()).unwrap()
}

/// Returns the digest of the revision that each start runs.
pub(crate) fn revision() -> Digest {
    Digest::from_sha256([7; 32])
}

/// Returns the start in `shop` of the run `run` of `orders`, with the key that `key` writes where it has one, taken at noon on 23 December 2026, whose first write holds the run's own fields, pending.
pub(crate) fn start(run: &str, key: Option<&str>) -> KeptStart {
    KeptStart {
        run: RunId(run.to_owned()),
        workflow: orders(),
        key: key.map(self::key),
        revision: revision(),
        started: Occurrence::Started {
            run: RunId(run.to_owned()),
            trigger: Name::written("by_hand").unwrap(),
            event: json!({"order": run}),
            input: json!({"order": run, "note": "ünïcode ✓"}),
            space: shop(),
        },
        at: "2026-12-23T12:00:00Z".parse().unwrap(),
        record: write(1, vec![part("run", "", "", 1)]),
    }
}

/// Returns the write numbered `number` of `parts`, which does not end the run.
pub(crate) fn write(number: u64, parts: Vec<PartText>) -> RecordWrite {
    RecordWrite {
        number: numbered(number),
        parts,
        ends: false,
    }
}

/// Returns a part of `kind`, named `key`, standing at `place`, changed at `changed`, written as an object that names all four.
pub(crate) fn part(kind: &str, key: &str, place: &str, changed: u64) -> PartText {
    PartText {
        kind: PartKind::new(kind.to_owned()),
        key: key.to_owned(),
        place: place.to_owned(),
        changed: numbered(changed),
        text: json!({"kind": kind, "key": key, "place": place, "changed": changed}).to_string(),
    }
}

/// Returns the record's number `number`, which is not 0.
pub(crate) fn numbered(number: u64) -> NonZeroU64 {
    NonZeroU64::new(number).unwrap()
}
