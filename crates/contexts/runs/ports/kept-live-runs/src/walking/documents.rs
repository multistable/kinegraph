// SPDX-License-Identifier: Apache-2.0
//! The suite's own documents, and the manifest of the one kind that they name and the runners' fixture does not hold.

/// After its start, two refunds of `shop.refund@1` at once, `refund`, of 60 seconds, and `again`, of 300, so that a worker's attempt at the first passes its deadline before its 90 seconds and one at the second its 90 seconds first; and a wait of 30 seconds, `pause`. No document of the runners' fixture opens two attempts of one run at once, or an attempt and a timer.
pub(super) const BOTH: &str = r#"{
  "kinegraph": 1,
  "name": "both",
  "nodes": [
    {"id": "start", "kind": "on_start@1"},
    {"id": "refund", "kind": "shop.refund@1", "with": {"order_id": "o1"}, "timeout_seconds": 60},
    {"id": "again", "kind": "shop.refund@1", "with": {"order_id": "o1"}, "timeout_seconds": 300},
    {"id": "pause", "kind": "wait@1", "with": {"duration_seconds": 30}}
  ],
  "edges": [
    {"from": "start", "to": "refund"},
    {"from": "start", "to": "again"},
    {"from": "start", "to": "pause"}
  ],
  "output": {"done": true}
}"#;

/// After its start, a refund of `shop.refund@1`, `refund`; a wait of 30 seconds, `pause`; and, after the wait, `pack` and `label`, each of the mounted process [`PACK`]: so one step asks for the work of two once a run holds more than its start.
pub(super) const PACKING: &str = r#"{
  "kinegraph": 1,
  "name": "packing",
  "nodes": [
    {"id": "start", "kind": "on_start@1"},
    {"id": "refund", "kind": "shop.refund@1", "with": {"order_id": "o1"}},
    {"id": "pause", "kind": "wait@1", "with": {"duration_seconds": 30}},
    {"id": "pack", "kind": "shop.pack@1"},
    {"id": "label", "kind": "shop.pack@1"}
  ],
  "edges": [
    {"from": "start", "to": "refund"},
    {"from": "start", "to": "pause"},
    {"from": "pause", "to": "pack"},
    {"from": "pause", "to": "label"}
  ],
  "output": {"done": true}
}"#;

/// The manifest of the mounted process `shop.pack@1`, which closes on `packed`.
pub(super) const PACK: &str = r#"{
  "manifest": 1,
  "kind": "shop.pack",
  "version": "1",
  "shape": "process",
  "description": "Pack an order.",
  "config": {"type": "object", "additionalProperties": false},
  "ports": {"packed": {"closes": true, "schema": {"type": "object"}}},
  "runner": "temporal",
  "timeout_seconds": 60
}"#;
