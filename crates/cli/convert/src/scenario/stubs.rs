// SPDX-License-Identifier: Apache-2.0
//! The stand-ins of a scenario (converting §6): what each stub of the old one becomes, by the work of its node's kind, and what stands for a node that it gives no stub, by its `on_unstubbed`.
//!
//! An effect's stub is one answer, and a process's or a call's a list of emissions, the last of them its `terminal`. A stub of a node that takes no stand-in is left as it stood. The type of the error of an effect's stub, and of a `terminal` that failed, is written as [`Node::owned`] says, and an emission's payload is carried as it stands. What an old rehearsal made up, an error of its own for a failure that states none, is an error of a type that this format's page gives for the node's work, with a message of this module's.

use cli_graphs::NodeWork;
use output::{ChangeWord, LeftWhat};

use super::Node;
use super::span::{after, is_zero};
use crate::document::object;
use crate::fields::{Fields, Made};
use crate::new::{New, Origin};
use crate::old::{Json, Old};
use crate::said::Said;

/// The message of an error that stands where the old rehearsal failed a node with one of its own.
const FAILED: &str = "The old rehearsal failed this node with an error of its own.";

/// What the work of a node that takes a stand-in is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Work {
    /// An effect's.
    Effect,
    /// A process's.
    Process,
    /// A call's.
    Call,
}

impl Work {
    /// Returns the work of `node`, where it takes a stand-in.
    fn of(node: &Node) -> Option<Self> {
        match node.work {
            NodeWork::Effect => Some(Self::Effect),
            NodeWork::Process => Some(Self::Process),
            NodeWork::Call => Some(Self::Call),
            NodeWork::Trigger { maps: _ } | NodeWork::Own => None,
        }
    }

    /// Returns the error that stands where the old rehearsal failed a node of this work with one of its own.
    fn error(self) -> New {
        let nothing = Origin::NOTHING;
        let mut error = Made::default();
        let named = match self {
            Self::Effect => "attempt.crashed",
            Self::Process => "closing.missing",
            Self::Call => "engine.failed",
        };
        error.put("type", New::text(named, nothing));
        error.put("message", New::text(FAILED, nothing));
        if self == Self::Effect {
            error.put("retryable", New::bare("false".to_owned(), nothing));
        }
        error.object(nothing)
    }
}

/// Adds to `made` the `stand_ins` of the document's `nodes`: of each stub of `stubs`, in the order of the file, and then of each node that takes a stand-in and has no stub, in the document's order, by what `unstubbed`, the old scenario's `on_unstubbed`, says.
pub(super) fn stand_ins(
    stubs: Option<&Old>,
    unstubbed: Option<&Old>,
    nodes: &[Node],
    made: &mut Made,
    said: &mut Said,
) {
    let stated = stubs.map_or_else(|| Some(Fields::default()), Fields::of);
    let Some(stated) = stated else {
        if let Some(stubs) = stubs {
            made.leave("stand_ins", stubs, LeftWhat::Value, said);
        }
        // Which nodes have no stub is not known, so no rule says what stands for one.
        if let Some(unstubbed) = unstubbed {
            made.leave("on_unstubbed", unstubbed, LeftWhat::Value, said);
        }
        return;
    };
    let mut stand_ins = Made::default();
    for (id, stub) in stated.rest() {
        let node = nodes.iter().find(|node| node.id == id);
        if node.is_some() && stub.json == Json::Null {
            continue;
        }
        match node.and_then(|node| Some((node, Work::of(node)?))) {
            Some((node, Work::Effect)) => stand_ins.put(id, answer(stub, node, said)),
            Some((node, work @ (Work::Process | Work::Call))) => {
                stand_ins.put(id, emits(stub, node, work, said));
            }
            None => stand_ins.leave(id, stub, LeftWhat::Field, said),
        }
    }
    let rule = match unstubbed.map(Old::text) {
        None | Some(Some("park")) => Some(Unstubbed::Park),
        Some(Some("fail")) => Some(Unstubbed::Fail),
        Some(Some("auto_complete")) => Some(Unstubbed::AutoComplete),
        Some(_) => None,
    };
    if let (None, Some(unstubbed)) = (rule, unstubbed) {
        made.leave("on_unstubbed", unstubbed, LeftWhat::Value, said);
    }
    for node in nodes {
        if let (Some(work), Some(rule)) = (Work::of(node), rule)
            && !stand_ins.has(&node.id)
        {
            match rule.stand_in(work) {
                Some(stand_in) => stand_ins.put(&node.id, stand_in),
                None => said.answered_otherwise(&node.id, unstubbed),
            }
        }
    }
    if stubs.is_some() || !stand_ins.is_empty() {
        let from = stubs.map_or(Origin::NOTHING, Origin::of);
        made.put("stand_ins", stand_ins.object(from));
    }
}

/// What the old rehearsal did at a node with no stub.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Unstubbed {
    /// It left the node's firing open.
    Park,
    /// It failed it.
    Fail,
    /// It completed it, with a payload that it made up.
    AutoComplete,
}

impl Unstubbed {
    /// Returns the stand-in that keeps the rule for a node of `work`, or none where this format has none that does.
    fn stand_in(self, work: Work) -> Option<New> {
        let nothing = Origin::NOTHING;
        let emits = |entries: Vec<New>| {
            let entries = New::list(entries, nothing);
            Some(New::object(vec![("emits".to_owned(), entries)], nothing))
        };
        let entry = |port: &str, payload: Option<New>| {
            let mut entry = Made::default();
            entry.put("port", New::text(port, nothing));
            if let Some(payload) = payload {
                entry.put("payload", payload);
            }
            entry.object(nothing)
        };
        match (self, work) {
            (Self::Fail, Work::Effect) => {
                let error = ("error".to_owned(), work.error());
                Some(New::object(vec![error], nothing))
            }
            (Self::Fail, Work::Process | Work::Call) => {
                emits(vec![entry("failed", Some(work.error()))])
            }
            (Self::Park, Work::Process | Work::Call) => emits(Vec::new()),
            (Self::AutoComplete, Work::Call) => emits(vec![entry("completed", None)]),
            (Self::Park, Work::Effect) | (Self::AutoComplete, Work::Effect | Work::Process) => None,
        }
    }
}

/// Returns the answer that `old`, the stub of `node`, an effect, becomes.
fn answer(old: &Old, node: &Node, said: &mut Said) -> New {
    object(old, said, |fields, made, said| {
        let _shape = fields.take("type");
        match (fields.take("error"), fields.take("output")) {
            (Some(error), output) => {
                made.put("error", failure(error, node, said));
                if let Some(output) = output {
                    said.changed(output, ChangeWord::Dropped);
                }
            }
            (None, Some(output)) => made.stand("output", Some(output)),
            (None, None) => made.put("output", New::object(Vec::new(), Origin::NOTHING)),
        }
        if let Some(after) = fields.take("after").filter(|after| !is_zero(after)) {
            said.changed(after, ChangeWord::Dropped);
        }
        fields.dropped("recorded_from", said);
    })
}

/// Returns the failure that `old`, the error of the stub of `node`, an effect, becomes: one that no further attempt follows, since the old stub failed its node in one.
fn failure(old: &Old, node: &Node, said: &mut Said) -> New {
    object(old, said, |fields, made, said| {
        let stated = fields.required("type");
        match stated.and_then(|stated| node.owned(stated)) {
            Some(owned) => made.put("type", owned),
            None => made.stand_required("type", stated, said),
        }
        made.stand_required("message", fields.required("message"), said);
        made.put("retryable", New::bare("false".to_owned(), Origin::NOTHING));
    })
}

/// Returns the emissions that `old`, the stub of `node`, whose work is `work`, a process's or a call's, becomes.
fn emits(old: &Old, node: &Node, work: Work, said: &mut Said) -> New {
    object(old, said, |fields, made, said| {
        let _shape = fields.take("type");
        let stated = fields.take("emissions");
        let mut entries: Vec<New> = match stated.map(|stated| (stated, stated.items())) {
            Some((_, Some(items))) => items.iter().map(|old| emission(old, said)).collect(),
            Some((stated, None)) => {
                made.leave("emits", stated, LeftWhat::Value, said);
                return;
            }
            None => Vec::new(),
        };
        let mut kept = None;
        if let Some(terminal) = fields.take("terminal") {
            match closing(terminal, node, work, said) {
                Closing::Entry(entry) => entries.push(entry),
                Closing::Open(rest) => kept = rest,
            }
        } else {
            if work == Work::Process {
                said.changed(old, ChangeWord::AnsweredOtherwise);
            }
            let mut entry = Made::default();
            entry.put("port", New::text("completed", Origin::NOTHING));
            entries.push(entry.object(Origin::NOTHING));
        }
        let from = stated.map_or(Origin::NOTHING, Origin::of);
        made.put("emits", New::list(entries, from));
        if let Some(kept) = kept {
            made.put("terminal", kept);
        }
    })
}

/// Returns the entry that `old`, an emission of the old stub, becomes.
fn emission(old: &Old, said: &mut Said) -> New {
    object(old, said, |fields, made, said| {
        after(fields, made, said);
        made.stand_required("port", fields.required("port"), said);
        made.stand("payload", fields.take("payload"));
        let _stamped = fields.take("port_id");
    })
}

/// What the end of an old stub becomes.
enum Closing {
    /// An entry on a port that closes.
    Entry(New),
    /// No entry, with what of the old end no row names, where it holds anything of the kind.
    Open(Option<New>),
}

/// Returns what `old`, the `terminal` of the stub of `node`, whose work is `work`, becomes.
fn closing(old: &Old, node: &Node, work: Work, said: &mut Said) -> Closing {
    let status = old.member("status").and_then(Old::text);
    let failed = match status {
        Some("completed") => false,
        Some("failed" | "crash") => true,
        Some("hang") => {
            let mut fields = Fields::of(old).unwrap_or_default();
            let _read_by_no_rehearsal = (fields.take("status"), fields.take("after"));
            fields.take_null("payload");
            let mut rest = Made::default();
            rest.leave_rest(fields, said);
            let rest = (!rest.is_empty()).then(|| rest.object(Origin::of(old)));
            return Closing::Open(rest);
        }
        Some(_) | None => {
            said.left(old, LeftWhat::Value);
            return Closing::Open(Some(New::stood(old)));
        }
    };
    let crashed = status == Some("crash");
    let entry = object(old, said, |fields, made, said| {
        after(fields, made, said);
        let port = if failed { "failed" } else { "completed" };
        let from = fields.take("status").map_or(Origin::NOTHING, Origin::of);
        made.put("port", New::text(port, from));
        let payload = if crashed {
            fields.take_null("payload");
            None
        } else {
            fields.take("payload")
        };
        match payload {
            Some(payload) if failed => made.put("payload", node.owned_at("type", payload)),
            Some(payload) => made.stand("payload", Some(payload)),
            None if failed => made.put("payload", work.error()),
            None if work == Work::Process => said.changed(old, ChangeWord::AnsweredOtherwise),
            None => {}
        }
    });
    Closing::Entry(entry)
}
