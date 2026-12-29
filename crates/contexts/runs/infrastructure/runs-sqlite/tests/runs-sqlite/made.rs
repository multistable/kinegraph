// SPDX-License-Identifier: Apache-2.0
//! What the tests of runs' adapters keep: a start in the space `shop`, with a key or none, the record that it alone keeps, the writes and parts of its record, and the instant at which each start is taken, as a statement compares it. It names no type of an adapter's, so the store's module's own tests take it too, and so do the tests of the adapter over Postgres, `kinegraph-runs-postgres`, each by its path.

use std::num::NonZeroU64;

use access::Space;
use graphs::{Digest, Name, WorkflowName};
use kept_runs::{KeptParts, KeptStart};
use runs::record::{PartKind, PartText, RecordWrite};
use runs::{GivenInstant, RunId, StartKey, Started};
use serde_json::json;

/// Noon on 23 December 2026, the instant at which each start is taken, as a statement compares an instant: with nine digits of a fraction.
pub(crate) const COMPARED: &str = "2026-12-23T12:00:00.000000000Z";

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

/// Returns the start in `shop` of the run `run` of `orders`, with the key that `key` writes where it has one, taken at the instant that [`COMPARED`] names, whose first write holds the run's own fields, pending.
pub(crate) fn start(run: &str, key: Option<&str>) -> KeptStart {
    KeptStart {
        workflow: orders(),
        key: key.map(self::key),
        revision: revision(),
        started: Started {
            run: RunId(run.to_owned()),
            trigger: Name::written("by_hand").unwrap(),
            event: json!({"order": run}),
            input: json!({"order": run, "note": "ünïcode ✓"}),
            space: shop(),
        },
        at: COMPARED.parse::<GivenInstant>().unwrap().instant(),
        record: write(1, vec![part("run", "", "", 1)]),
    }
}

/// Returns the record of a run as its start alone keeps it.
pub(crate) fn as_started() -> KeptParts {
    KeptParts {
        number: numbered(1),
        parts: vec![part("run", "", "", 1)],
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

/// Returns a part of `kind`, named `name`, standing at `place`, changed at `changed`, written as an object that names all four.
pub(crate) fn part(kind: &str, name: &str, place: &str, changed: u64) -> PartText {
    PartText {
        kind: PartKind::new(kind.to_owned()),
        name: name.to_owned(),
        place: place.to_owned(),
        changed: numbered(changed),
        text: json!({"kind": kind, "name": name, "place": place, "changed": changed}).to_string(),
    }
}

/// Returns the record's number `number`, which is not 0.
pub(crate) fn numbered(number: u64) -> NonZeroU64 {
    NonZeroU64::new(number).unwrap()
}
