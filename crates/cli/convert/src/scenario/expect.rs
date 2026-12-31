// SPDX-License-Identifier: Apache-2.0
//! What an old scenario expects of its run (converting §6): its status, the firings that become tokens, the sends that become receipts, and a hash of a whole path, which goes.

use output::{ChangeWord, LeftWhat};

use crate::document::{each, object};
use crate::fields::{Fields, Made};
use crate::new::{New, Origin};
use crate::old::{Json, Old};
use crate::said::Said;

/// The statuses with which a rehearsal stops (scenario §5).
const STATUSES: [&str; 4] = ["completed", "failed", "cancelled", "running"];

/// The receipt that each old verdict of a send is (foundations §2.5).
const VERDICTS: [(&str, &str); 4] = [
    ("guard_false", "guard_false"),
    ("render_failed", "payload_failed"),
    ("no_live_child", "not_live"),
    ("signal_failed", "send_failed"),
];

/// Returns the expectations that `old` becomes, and says what goes with them.
pub(super) fn expect(old: &Old, said: &mut Said) -> New {
    object(old, said, |fields, made, said| {
        if let Some(status) = fields.take("run_status") {
            let word = status.text().map(str::to_ascii_lowercase);
            match word.filter(|word| STATUSES.contains(&word.as_str())) {
                Some(word) => made.put("status", New::text(&word, Origin::of(status))),
                None => made.leave("status", status, LeftWhat::Value, said),
            }
        }
        each("tokens", fields.take("firings"), made, said, token);
        receipts(fields.take("sends"), made, said);
        fields.dropped("trajectory_hash", said);
    })
}

/// Returns the token that `old`, a firing that the old scenario expects, becomes.
fn token(old: &Old, said: &mut Said) -> New {
    object(old, said, |fields, made, said| {
        made.stand_required("node", fields.required("node"), said);
        made.stand("port", fields.take("port"));
        made.stand("holds", fields.take("payload_matcher"));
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
            made.put("receipt", New::text("sent", Origin::of(delivered)));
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
                made.put("receipt", New::text(receipt, Origin::of(verdict)));
            }
            (_, Some(verdict)) => made.leave("receipt", verdict, LeftWhat::Value, said),
            (_, None) => {}
        }
        if let Some(delivered) = delivered.filter(|delivered| delivered.json != Json::Bool(false)) {
            made.leave("delivered", delivered, LeftWhat::Value, said);
        }
    }))
}
