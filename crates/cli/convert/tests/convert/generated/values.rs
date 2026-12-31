// SPDX-License-Identifier: Apache-2.0
//! Generated paths, values and guards of the old format, each with what the rows of converting §3 say of it.
//!
//! A value of any form holds no text that the leaf reads, one that opens with `$.` or that holds `{{`: such texts are a sort of their own, of each of which it is expected only that the result names it.

use json_strategies::values;
use proptest::collection::vec;
use proptest::prelude::{BoxedStrategy, Just, Strategy, any, prop_oneof};
use proptest::sample::select;
use serde_json::{Value, json};

use super::{Field, Object, Part, list, unnamed};

/// What a field takes, where a value stands in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Takes {
    /// An expression, and no template.
    Expression,
    /// A template.
    Template,
    /// One of which converting does not know what it takes, or a literal alone.
    Other,
}

/// A path as the old format writes it and as this one does, and whether it holds an index between brackets.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Path {
    /// The old text.
    old: String,
    /// The new one.
    new: String,
    /// Whether it holds an index between brackets.
    indexed: bool,
}

/// The sources below which a path reads by further keys, whose names are the same in both formats.
const SOURCES: [&str; 5] = ["$.input", NODES, "$.secrets", "$.event", "$.subject"];

/// The source of the nodes, below which the id of one stands.
const NODES: &str = "$.steps";

/// The old sources that are read whole, each with its name here.
const WHOLE: [(&str, &str); 7] = [
    ("$.workflow.id", "$.run.id"),
    ("$.workflow.spec_id", "$.run.revision"),
    ("$.workflow.started_at", "$.run.started_at"),
    ("$.workflow.call_depth", "$.run.depth"),
    ("$.org_name", "$.space"),
    ("$.now", "$.run.started_at"),
    ("$.now_iso", "$.run.started_at"),
];

/// A key or an index of an old path, with how this format writes it: a plain name, one that is none, and an index in each of its three forms.
const KEYS: [(&str, &str); 7] = [
    (".data", ".data"),
    (".order_id", ".order_id"),
    (".fetch-order", ".`fetch-order`"),
    (".2nd", ".`2nd`"),
    (".0", "[0]"),
    (".-1", "[-1]"),
    ("[1]", "[1]"),
];

/// Returns paths of the old format.
fn paths() -> impl Strategy<Value = Path> {
    let below = (select(&SOURCES[..]), vec(select(&KEYS[..]), 1..4));
    let below = below.prop_map(|(source, keys)| {
        let keys = keys.into_iter().enumerate();
        let keys = keys.map(|(at, (old, new))| match old {
            // At once after `$.steps.` a node's id stands, of digits too.
            ".0" if source == NODES && at == 0 => (old, ".`0`"),
            ".-1" if source == NODES && at == 0 => (old, ".`-1`"),
            _ => (old, new),
        });
        let (old, new): (String, String) = keys.unzip();
        Path {
            indexed: old.contains('['),
            old: format!("{source}{old}"),
            new: format!("{source}{new}"),
        }
    });
    let whole = select(&WHOLE[..]).prop_map(|(old, new)| Path {
        old: old.to_owned(),
        new: new.to_owned(),
        indexed: false,
    });
    prop_oneof![3 => below, 1 => whole]
}

impl Path {
    /// Returns `part`, which holds this path at `place`, with the path's index between brackets said to read, where it holds one.
    fn read(&self, part: Part, place: &str) -> Part {
        if self.indexed {
            part.said("index_reads", place)
        } else {
            part
        }
    }
}

/// Returns whether `value` holds no text that the leaf reads, at any depth.
fn is_unread(value: &Value) -> bool {
    match value {
        Value::Null | Value::Bool(_) | Value::Number(_) => true,
        Value::String(text) => !text.starts_with("$.") && !text.contains("{{"),
        Value::Array(items) => items.iter().all(is_unread),
        Value::Object(members) => members.values().all(is_unread),
    }
}

/// Returns texts of any form that open with `$.` or that hold `{{`, in a field that takes what `takes` says: of each it is expected only that the result names it. A field that takes a template is given none whose braces open a read, since a template stays there without a word.
fn read_texts(takes: Takes) -> impl Strategy<Value = Part> {
    let texts = prop_oneof![
        "(?s)\\$\\..{0,6}",
        "(?s).{0,4}\\{\\{.{0,6}",
        "[a-z ]{0,3}\\{\\{ ?[a-z$.{ ]{0,6} ?(\\}\\})?[a-z }]{0,3}",
    ];
    let reads = |text: &str| {
        let opened = text.split("{{").skip(1);
        opened
            .into_iter()
            .any(|inside| inside.trim_start().starts_with("$."))
    };
    texts
        .prop_filter("a template stays without a word", move |text| {
            takes != Takes::Template || !reads(text)
        })
        .prop_map(|text| Part::named(json!(text)))
}

/// Returns values that stand in a field that takes what `takes` says: a value of any form; a read; an expression; a text that is nothing but a path; a template; a text of any form that opens as either does; and lists and objects of these.
pub(crate) fn valued(takes: Takes) -> BoxedStrategy<Part> {
    let read = paths().prop_map(|path| {
        let part = Part::becomes(json!({"$path": path.old}), json!({"$expr": path.new}));
        path.read(part, "/$path")
    });
    let text = paths().prop_map(|path| {
        let part = Part::becomes(json!(path.old), json!({"$expr": path.new}));
        path.read(part.said("text_read", ""), "")
    });
    let expression = "[a-z]{1,4} & \\$\\.workflow\\.id"
        .prop_map(|text: String| Part::stands(json!({"$expr": text})));
    let leaf = prop_oneof![
        2 => values()
            .prop_filter("a text that is read is a sort of its own", is_unread)
            .prop_map(Part::stands),
        1 => read_texts(takes),
        2 => read,
        1 => text,
        1 => expression,
        2 => template(takes),
    ];
    let whole = leaf.prop_recursive(2, 8, 3, |inner| {
        let fields = vec(inner.clone(), 0..3).prop_map(|parts| {
            let named = ["one", "two", "three"].into_iter().zip(parts);
            let fields = named.map(|(name, part)| Field {
                from: name.to_owned(),
                to: name.to_owned(),
                part,
            });
            Object::of(fields.collect()).part()
        });
        prop_oneof![vec(inner, 0..3).prop_map(list), fields]
    });
    whole.boxed()
}

/// Returns templates of one slot or more, with a text before each or none, and one after the last or none, in a field that takes what `takes` says.
fn template(takes: Takes) -> impl Strategy<Value = Part> {
    let text = || prop_oneof![Just(String::new()), "[a-z \"é,\\\\]{1,6}"];
    let space = prop_oneof![Just(""), Just(" ")];
    (vec((text(), paths()), 1..3), text(), space).prop_map(move |(slots, last, space)| {
        let written = |path: fn(&Path) -> &str| {
            let slots = slots
                .iter()
                .map(|(before, slot)| format!("{before}{{{{{space}{}{space}}}}}", path(slot)));
            slots.collect::<String>() + &last
        };
        let old = json!(written(|path| &path.old));
        let part = match takes {
            Takes::Expression => {
                let mut joined: Vec<String> = Vec::new();
                for (before, path) in &slots {
                    joined.extend((!before.is_empty()).then(|| json!(before).to_string()));
                    joined.push(path.new.clone());
                }
                joined.extend((!last.is_empty()).then(|| json!(last).to_string()));
                if joined.len() == 1 {
                    joined.insert(0, "\"\"".to_owned());
                }
                let joined = json!({"$expr": joined.join(" & ")});
                Part::becomes(old, joined).said("template_joined", "")
            }
            Takes::Template => Part::becomes(old, json!(written(|path| &path.new))),
            Takes::Other => {
                Part::becomes(old, json!(written(|path| &path.new))).said("template_kept", "")
            }
        };
        (slots.iter()).fold(part, |part, (_, path)| path.read(part, ""))
    })
}

/// The operators that compare a subject with a value.
const COMPARED: [&str; 13] = [
    "equals",
    "not_equals",
    "greater_than",
    "greater_than_or_equal",
    "less_than",
    "less_than_or_equal",
    "in",
    "not_in",
    "contains",
    "not_contains",
    "starts_with",
    "ends_with",
    "matches",
];

/// The operators that ask of a subject alone.
const ASKED: [&str; 6] = [
    "exists",
    "not_exists",
    "is_null",
    "is_not_null",
    "is_truthy",
    "is_falsy",
];

/// Returns guards: a text, which is left; a tree of each of the 22 operators, with a `null` beside it or none, and with a field that no row names or none; a subject that is no path; and an operator of no such name.
pub(crate) fn guards() -> BoxedStrategy<Part> {
    let subject = || {
        let path =
            paths().prop_map(|path| path.read(Part::becomes(json!(path.old), json!(path.new)), ""));
        let text = Just(Part::stands(json!("order")).said("value", ""));
        prop_oneof![5 => path, 1 => text]
    };
    let compared = (select(&COMPARED[..]), subject(), values()).prop_map(|(op, subject, value)| {
        vec![
            ("op", Part::stands(json!(op))),
            ("subject", subject),
            ("value", Part::stands(value)),
        ]
    });
    let asked = (select(&ASKED[..]), subject(), any::<bool>()).prop_map(|(op, subject, null)| {
        let mut tree = vec![("op", Part::stands(json!(op))), ("subject", subject)];
        if null {
            tree.push(("value", Part::goes(Value::Null)));
        }
        tree
    });
    let more = || unnamed("", "");
    let tree = |(fields, more): (Vec<(&str, Part)>, Vec<Field>)| {
        let fields = fields.into_iter().map(|(name, part)| Field {
            from: name.to_owned(),
            to: name.to_owned(),
            part,
        });
        Object::of(fields.chain(more).collect()).part()
    };
    let leaf = prop_oneof![
        1 => "[a-z]{1,4} > 1".prop_map(|text: String| Part::stands(json!(text)).said("guard", "")),
        1 => Just(Part::stands(json!({"op": "between", "subject": "$.input.data"})).said("value", "")),
        3 => (compared, more()).prop_map(tree),
        2 => (asked, more()).prop_map(tree),
    ];
    let whole = leaf.prop_recursive(2, 6, 2, move |inner| {
        let not = inner
            .clone()
            .prop_map(|inner| vec![("op", Part::stands(json!("not"))), ("condition", inner)]);
        let several = (select(vec!["and", "or"]), vec(inner, 1..3)).prop_map(|(op, inner)| {
            vec![("op", Part::stands(json!(op))), ("conditions", list(inner))]
        });
        (prop_oneof![not, several], more()).prop_map(tree)
    });
    whole.boxed()
}
