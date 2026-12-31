// SPDX-License-Identifier: Apache-2.0
//! The scenarios of the suite whose documents hold the mounted process `shop.pack`, with the manifest of its kind and the error that they close it with.

use serde_json::{Value, json};

use super::super::documents::{Document, Failing};
use super::{Example, Rehearsal, rehearsal};

/// Returns the scenarios of how the work of a mounted process closes its firing, by its stand-in, its kind's example, or neither.
#[cfg(test)]
pub(super) fn closing() -> Vec<Rehearsal> {
    let pack = |name, failing, emits| {
        rehearsal(
            name,
            Document::Packing(failing),
            Example::None,
            json!({"stand_ins": {"pack": {"emits": emits}}}),
        )
    };
    let failed = |error: Value| json!([{"port": "failed", "payload": error}]);
    vec![
        pack(
            "packed as it starts, then lost",
            Failing::Unanswered,
            json!([
                {"port": "packed", "payload": {"boxes": 2}},
                {"port": "lost", "after_seconds": 60}
            ]),
        ),
        pack(
            "packed after a day",
            Failing::Unanswered,
            json!([{"port": "packed", "payload": {"boxes": 2}, "after_seconds": 86_400}]),
        ),
        pack(
            "lost, then packed, at one instant",
            Failing::Unanswered,
            json!([
                {"port": "lost", "after_seconds": 30},
                {"port": "packed", "payload": {"boxes": 2}, "after_seconds": 30}
            ]),
        ),
        pack("no box, answered", Failing::Answered, failed(no_box())),
        pack("no box, unanswered", Failing::Unanswered, failed(no_box())),
        pack(
            "an end with nothing closed, answered",
            Failing::Answered,
            failed(json!({"type": "closing.missing", "message": "m"})),
        ),
        rehearsal(
            "packed by its example",
            Document::Packing(Failing::Unanswered),
            Example::Given,
            json!({}),
        ),
        rehearsal(
            "nothing that packs",
            Document::Packing(Failing::Unanswered),
            Example::None,
            json!({"expect": {"status": "completed"}}),
        ),
        rehearsal(
            "two packed beside a longer wait",
            Document::PackingLate,
            Example::None,
            json!({"stand_ins": {
                "pack": {"emits": [
                    {"port": "lost", "after_seconds": 30.5},
                    {"port": "packed", "payload": {"boxes": 2}, "after_seconds": 10}
                ]},
                "label": {"emits": [{"port": "lost"}]}
            }}),
        ),
        rehearsal(
            "packed between two waits, at one instant",
            Document::PackingBetween,
            Example::None,
            json!({"stand_ins": {"pack": {"emits": [{"port": "lost", "after_seconds": 60}]}}}),
        ),
    ]
}

/// Returns the scenarios of a mounted process whose stand-in closes nothing, beside a manifest with examples, each by what it expects.
#[cfg(test)]
pub(super) fn waiting() -> Vec<Rehearsal> {
    let waiting = |name, expect| {
        rehearsal(
            name,
            Document::Packing(Failing::Unanswered),
            Example::Given,
            json!({"stand_ins": {"pack": {"emits": []}}, "expect": expect}),
        )
    };
    vec![
        waiting(
            "nothing closed, expecting running",
            json!({"status": "running", "tokens": [{"node": "start"}]}),
        ),
        waiting(
            "nothing closed, expecting completed",
            json!({"status": "completed", "tokens": [{"node": "sent"}]}),
        ),
    ]
}

/// Returns the error `shop.no_box`, which the kind of `pack` states, with its details.
#[cfg(test)]
pub(in crate::rehearse) fn no_box() -> Value {
    json!({"type": "shop.no_box", "message": "No box holds it.", "details": {"size": "large"}})
}

/// Returns the manifest of the mounted process `shop.pack` ([`crate::pack`]), and where `example` says so with two examples, the first closing on `packed` with one box and the second on `lost`.
#[cfg(test)]
pub(super) fn pack(example: Example) -> Value {
    let mut manifest = crate::pack();
    if let (Example::Given, Some(fields)) = (example, manifest.as_object_mut()) {
        fields.insert(
            "examples".to_owned(),
            json!([
                {"with": {}, "port": "packed", "output": {"boxes": 1}},
                {"with": {}, "port": "lost", "output": {}}
            ]),
        );
    }
    manifest
}
