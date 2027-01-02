// SPDX-License-Identifier: Apache-2.0
//! What an old scenario expects of its run (converting §6): its status, the firings that become tokens, with the type of an error that one holds written as [`Node::owned`] says, the sends that become receipts, and a hash of a whole path, which goes.

use output::{ChangeWord, LeftWhat};
use runs::Receipt;

use super::Node;
use crate::document::{each, object};
use crate::fields::{Fields, Made};
use crate::new::{New, Origin};
use crate::old::{Json, Old};
use crate::said::Said;

/// The statuses with which a rehearsal stops (scenario §5).
const STATUSES: [&str; 4] = ["completed", "failed", "cancelled", "running"];

/// The receipt that each old verdict of a send is (foundations §2.5).
const VERDICTS: [(&str, Receipt); 4] = [
    ("guard_false", Receipt::GuardFalse),
    ("render_failed", Receipt::PayloadFailed),
    ("no_live_child", Receipt::NotLive),
    ("signal_failed", Receipt::SendFailed),
];

/// Returns the expectations that `old`, those of a scenario beside a document whose nodes are `nodes`, becomes, and says what goes with them.
pub(super) fn expect(old: &Old, nodes: &[Node], said: &mut Said) -> New {
    object(old, said, |fields, made, said| {
        if let Some(status) = fields.take("run_status") {
            let word = status.text().map(str::to_ascii_lowercase);
            match word.filter(|word| STATUSES.contains(&word.as_str())) {
                Some(word) => made.put("status", New::text(&word, Origin::of(status))),
                None => made.leave("status", status, LeftWhat::Value, said),
            }
        }
        let firings = fields.take("firings");
        each("tokens", firings, made, said, |old, said| {
            token(old, nodes, said)
        });
        receipts(fields.take("sends"), made, said);
        fields.dropped("trajectory_hash", said);
    })
}

/// Returns the token that `old`, a firing that the old scenario expects, becomes. Its matcher stands as it is, but for the type of an error of one of `nodes`, where the firing names that node and the port that stands for its failure.
fn token(old: &Old, nodes: &[Node], said: &mut Said) -> New {
    object(old, said, |fields, made, said| {
        let (id, port) = (fields.required("node"), fields.take("port"));
        made.stand_required("node", id, said);
        made.stand("port", port);
        if let Some(matcher) = fields.take("payload_matcher") {
            let (id, port) = (id.and_then(Old::text), port.and_then(Old::text));
            let failed = nodes.iter().find(|node| {
                let failing = node.failing_port();
                id == Some(&node.id) && failing.is_some_and(|failing| port == Some(failing))
            });
            let holds = failed.map_or_else(
                || New::stood(matcher),
                |node| node.owned_at("/type", matcher),
            );
            made.put("holds", holds);
        }
    })
}

/// Adds to `made` the receipts that `old`, the sends that the old scenario expects, become; one that names no one receipt goes, and is said to.
fn receipts(old: Option<&Old>, made: &mut Made, said: &mut Said) {
    let Some(old) = old else {
        return;
    };
    let Some(sends) = old.items() else {
        made.leave("receipts", old, LeftWhat::Value, said);
        return;
    };
    let receipts = sends.iter().filter_map(|send| receipt(send, said));
    let receipts = receipts.collect();
    made.put("receipts", New::list(receipts, Origin::of(old)));
}

/// Returns the receipt that `old`, a send that the old scenario expects, becomes, or none where it names no one receipt.
fn receipt(old: &Old, said: &mut Said) -> Option<New> {
    let stated =
        Fields::of(old).map(|mut fields| (fields.take("delivered"), fields.take("verdict")));
    let unnamed = |delivered: Option<&Old>| {
        delivered.is_none_or(|delivered| delivered.json == Json::Bool(false))
    };
    if matches!(stated, Some((delivered, None)) if unnamed(delivered)) {
        said.changed(old, ChangeWord::Dropped);
        return None;
    }
    Some(object(old, said, |fields, made, said| {
        made.stand_required("edge", fields.required("edge"), said);
        let (delivered, verdict) = (fields.take("delivered"), fields.take("verdict"));
        if let Some(delivered) = delivered.filter(|delivered| delivered.json == Json::Bool(true)) {
            let sent = New::text(Receipt::Sent.name(), Origin::of(delivered));
            made.put("receipt", sent);
            if let Some(verdict) = verdict {
                made.leave("verdict", verdict, LeftWhat::Field, said);
            }
            return;
        }
        let named = verdict.and_then(Old::text).and_then(|verdict| {
            let row = VERDICTS.iter().find(|(old, _)| *old == verdict);
            row.map(|(_, receipt)| *receipt)
        });
        match (named, verdict) {
            (Some(receipt), Some(verdict)) => {
                made.put("receipt", New::text(receipt.name(), Origin::of(verdict)));
            }
            (_, Some(verdict)) => made.leave("receipt", verdict, LeftWhat::Value, said),
            (_, None) => {}
        }
        if let Some(delivered) = delivered.filter(|delivered| delivered.json != Json::Bool(false)) {
            made.leave("delivered", delivered, LeftWhat::Value, said);
        }
    }))
}
