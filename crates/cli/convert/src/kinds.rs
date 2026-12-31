// SPDX-License-Identifier: Apache-2.0
//! The kind that each type of an old node has here, and what becomes of each of its own fields (converting §3, the table of a node's kind and its own fields): the rows of the types whose fields the page gives, and the names of those that take another name, a type named `ctx_<context>_<name>`, and one that `--kind` names. A trigger, a node of the type `source`, has rows of its own (`trigger`).

use std::collections::BTreeMap;

use graphs::KindAndVersion;

use crate::value::Takes;

/// The type of an old node that is a trigger.
pub(crate) const SOURCE: &str = "source";

/// What becomes of a field of an old node, where its row says so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum How {
    /// It is a value, in a field that takes what is said.
    Value(Takes),
    /// It stands as it is written: a schema, which is no value that the old format read.
    Stands,
    /// It is the text of an expression.
    Expression,
    /// It is a switch's list of cases, each with its guard.
    Cases,
    /// It is an `if_else`'s guard, which becomes that of the one case of a switch.
    Choice,
    /// It is a count or a fraction of failures.
    Tolerated,
    /// It is how often a name is emitted or received, which becomes a cap.
    Cap,
    /// It is what a call gives its callee as the `data` of its input.
    Arguments,
    /// It is the name of a model, the old format's own where it is left out.
    Model,
    /// It goes, and is said to be dropped.
    Dropped,
}

/// Whether the old format required a field, whose `null` is then no field left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Need {
    /// It is taken to have required it, since this format does.
    Required,
    /// It did not.
    Optional,
}

/// A field of an old node of one type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Field {
    /// Its name in the old format.
    pub(crate) old: &'static str,
    /// Its name under `with` here.
    pub(crate) new: &'static str,
    /// What becomes of it.
    pub(crate) how: How,
    /// Whether the old format required it.
    pub(crate) need: Need,
}

/// Returns the field `old`, named `new` here, which `how` says the rest of, and which a node may leave out.
const fn may(old: &'static str, new: &'static str, how: How) -> Field {
    Field {
        old,
        new,
        how,
        need: Need::Optional,
    }
}

/// Returns the field `old`, named `new` here, which `how` says the rest of, and which a node states.
const fn must(old: &'static str, new: &'static str, how: How) -> Field {
    Field {
        need: Need::Required,
        ..may(old, new, how)
    }
}

/// A type of an old node: its kind here, and its own fields, in the order in which the new node states them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Row {
    /// The old type.
    pub(crate) old: &'static str,
    /// The kind here, with its version.
    pub(crate) kind: &'static str,
    /// Its own fields.
    pub(crate) fields: &'static [Field],
}

/// Each type whose fields the page gives, in the order of its table.
const ROWS: [Row; 11] = [
    Row {
        old: "transform",
        kind: "transform@1",
        fields: &[must("expression", "value", How::Expression)],
    },
    Row {
        old: "switch",
        kind: "switch@1",
        fields: &[
            must("cases", "cases", How::Cases),
            may("default_port", "default_port", How::Value(Takes::Other)),
            may("mode", "mode", How::Value(Takes::Other)),
        ],
    },
    Row {
        old: "if_else",
        kind: "switch@1",
        fields: &[must("condition", "cases", How::Choice)],
    },
    Row {
        old: "map",
        kind: "map@1",
        fields: &[
            must("over", "over", How::Value(Takes::Expression)),
            may("max_items", "max_items", How::Value(Takes::Other)),
            may("max_concurrent", "max_concurrent", How::Value(Takes::Other)),
        ],
    },
    Row {
        old: "collect",
        kind: "collect@1",
        fields: &[
            may("tolerated_failures", "tolerated_failures", How::Tolerated),
            may(
                "straggler_timeout_seconds",
                "straggler_timeout_seconds",
                How::Value(Takes::Other),
            ),
        ],
    },
    Row {
        old: "wait",
        kind: "wait@1",
        fields: &[
            may(
                "duration_seconds",
                "duration_seconds",
                How::Value(Takes::Expression),
            ),
            may("until", "until", How::Value(Takes::Expression)),
        ],
    },
    Row {
        old: "emit",
        kind: "emit@1",
        fields: &[
            must("emit", "name", How::Value(Takes::Other)),
            may("payload", "payload", How::Value(Takes::Expression)),
            may("data_schema", "data_schema", How::Stands),
            may("cardinality", "cap", How::Cap),
        ],
    },
    Row {
        old: "receive",
        kind: "receive@1",
        fields: &[
            must("receive", "name", How::Value(Takes::Other)),
            may("data_schema", "data_schema", How::Stands),
            may("cardinality", "cap", How::Cap),
        ],
    },
    Row {
        old: "workflow_call",
        kind: "call@1",
        fields: &[
            must("workflow", "workflow", How::Value(Takes::Other)),
            may("arguments", "arguments", How::Arguments),
            may("ports", "ports", How::Dropped),
        ],
    },
    Row {
        old: "human_approval",
        kind: "approval@1",
        fields: &[
            must("title", "title", How::Value(Takes::Template)),
            may("context", "context", How::Value(Takes::Template)),
            may(
                "timeout_seconds",
                "window_seconds",
                How::Value(Takes::Other),
            ),
        ],
    },
    Row {
        old: "llm",
        kind: "llm@1",
        fields: &[
            may("model", "model", How::Model),
            must("prompt", "prompt", How::Value(Takes::Template)),
            may(
                "system_prompt",
                "system_prompt",
                How::Value(Takes::Template),
            ),
            may("max_tokens", "max_tokens", How::Value(Takes::Other)),
            may("temperature", "temperature", How::Value(Takes::Other)),
            may("output_schema", "output_schema", How::Stands),
        ],
    },
];

/// What becomes of an old node of a type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Becomes {
    /// A node of a kind whose fields the page gives.
    Row(Row),
    /// A trigger, whose own type says its kind.
    Trigger,
    /// A node of the kind named, with its version, whose fields the page does not give.
    Named(String),
    /// It is left as it stood.
    Left,
}

/// Returns what becomes of an old node of the type `old`, where `--kind` named `named`, each a type with its kind.
pub(crate) fn becomes(old: &str, named: &BTreeMap<String, String>) -> Becomes {
    if let Some(row) = ROWS.iter().find(|row| row.old == old) {
        return Becomes::Row(*row);
    }
    if old == SOURCE {
        return Becomes::Trigger;
    }
    let kind = contributed(old).or_else(|| named.get(old).cloned());
    kind.map_or(Becomes::Left, Becomes::Named)
}

/// Returns the kind, with its version, of the type `old` where it is named `ctx_<context>_<name>`: `<context>.<name>@1`, the context being what stands before the next `_`, where that is a kind's name (document §2).
fn contributed(old: &str) -> Option<String> {
    let (context, name) = old.strip_prefix("ctx_")?.split_once('_')?;
    let kind = format!("{context}.{name}@1");
    KindAndVersion::written(&kind).map(|_| kind)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{Becomes, ROWS, becomes};

    /// Each type has the kind that its row gives it, whatever `--kind` names; a type of a context has the context for its namespace; and a type that no row names has the kind that `--kind` names, or none.
    ///
    /// Scenario: each type of the table; types of a context, one with a second `_`, and names that open as one does and give no kind's name, one with a kind named for it; `source`; and `agent_task` and `http_request`, with a kind named for the first alone.
    ///
    /// Expected behavior:
    /// - each of the table is its row, and each kind of a row is of the version `1`;
    /// - `ctx_shop_refund` is `shop.refund@1`, `ctx_shop_refund_order` is `shop.refund_order@1`, `ctx_shop`, `ctx__refund` and `ctx_Shop_refund` are left, and `ctx_Shop_tell` is the kind named;
    /// - `source` is a trigger;
    /// - `agent_task` is the kind named, and `http_request` is left.
    #[test]
    fn a_type_has_the_kind_of_its_row() {
        let named = [
            ("agent_task", "shop.agent@2"),
            ("ctx_Shop_tell", "shop.tell@1"),
        ];
        let named = named.map(|(old, kind)| (old.to_owned(), kind.to_owned()));
        let named = BTreeMap::from(named);
        let of = |old: &str| becomes(old, &named);

        for row in ROWS {
            assert_eq!(of(row.old), Becomes::Row(row));
            assert!(row.kind.ends_with("@1"), "{}", row.kind);
        }
        let kind = |kind: &str| Becomes::Named(kind.to_owned());
        assert_eq!(of("ctx_shop_refund"), kind("shop.refund@1"));
        assert_eq!(of("ctx_shop_refund_order"), kind("shop.refund_order@1"));
        for left in ["ctx_shop", "ctx__refund", "ctx_Shop_refund", "http_request"] {
            assert_eq!(of(left), Becomes::Left, "{left}");
        }
        assert_eq!(of("ctx_Shop_tell"), kind("shop.tell@1"));
        assert_eq!(of("source"), Becomes::Trigger);
        assert_eq!(of("agent_task"), kind("shop.agent@2"));
    }
}
