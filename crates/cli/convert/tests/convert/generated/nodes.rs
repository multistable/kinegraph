// SPDX-License-Identifier: Apache-2.0
//! Generated nodes of the old format, one of each type that a row of converting §3 names and of types that none does, each with the fields that its row names, in each form that the row gives, with those that every node has, and with one that no row names.

use json_strategies::values;
use proptest::collection::vec;
use proptest::prelude::{BoxedStrategy, Just, Strategy, prop_oneof};
use proptest::sample::select;
use serde_json::{Value, json};

use super::values::{Takes, guards, valued};
use super::{Field, Object, Part, left, list, must, optional, required, unnamed};

/// The type for whose nodes the property names a kind, by `--kind`.
pub(crate) const NAMED: &str = "agent_task";

/// The kind that it names.
pub(crate) const NAMED_KIND: &str = "shop.greet@1";

/// A generated node: its fields but for its id, and what converting makes of what its fields do not state.
#[derive(Clone, Debug)]
pub(crate) struct Node {
    /// Its type and its kind, its own fields, and those that every node has.
    pub(crate) fields: Vec<Field>,
    /// What converting writes, each at its place, where no field states it.
    pub(crate) written: Vec<(&'static str, Value)>,
    /// Whether a node of its kind takes a join here.
    pub(crate) joins: bool,
    /// The change that the result says of the node itself, or none.
    pub(crate) said: Option<&'static str>,
}

/// Returns the fields that `strategies` gives, those of one object.
pub(crate) fn fields(strategies: Vec<BoxedStrategy<Vec<Field>>>) -> BoxedStrategy<Vec<Field>> {
    strategies.prop_map(|fields| fields.concat()).boxed()
}

/// Returns `part`, one for each of `values`, each a pair of an old text and what it becomes.
pub(crate) fn words(words: Vec<(&'static str, &'static str)>) -> impl Strategy<Value = Part> {
    select(words).prop_map(|(old, new)| Part::becomes(json!(old), json!(new)))
}

/// Returns one value of no form that a row gives, which stands and is left.
pub(crate) fn odd(value: Value) -> impl Strategy<Value = Part> {
    Just(Part::stands(value).said("value", ""))
}

/// Returns a text of words.
pub(crate) fn text() -> impl Strategy<Value = Part> {
    "[A-Za-z ]{0,12}".prop_map(|text: String| Part::stands(json!(text)))
}

/// Returns a whole number of a small size.
pub(crate) fn count() -> impl Strategy<Value = Part> {
    (1..1000_u32).prop_map(|count| Part::stands(json!(count)))
}

/// Why a value that is `null` is no form of a field: the old format took it as the field left out.
pub(crate) const NULL: &str = "a null states nothing";

/// Returns whether `part` is anything but `null`.
pub(crate) fn is_stated(part: &Part) -> bool {
    !part.old.is_null()
}

/// Returns values of any form, each of which stands as it is.
fn raw() -> impl Strategy<Value = Part> {
    values().prop_map(Part::stands)
}

/// Returns what an old node states of how often a name is sent or taken: its `cardinality`, an object of a `mode` and of a most, each stated, as `null` or left out; one of another form, a most beside `once`, a key of no such name and the word alone among them, which is left; and a `max_firings` of the node's own, which no row names.
fn cardinality() -> BoxedStrategy<Vec<Field>> {
    let once = select(vec![
        json!({"mode": "once"}),
        json!({"mode": "once", "max_firings": null}),
        json!({"mode": null}),
        json!({}),
    ]);
    let repeatable = select(vec![
        json!({"mode": "repeatable"}),
        json!({"mode": "repeatable", "max_firings": null}),
    ]);
    let most = (1..500_u32).prop_map(|most| {
        Part::becomes(
            json!({"mode": "repeatable", "max_firings": most}),
            json!(most),
        )
    });
    let other = select(vec![
        json!({"mode": "once", "max_firings": 2}),
        json!({"max_firings": 2}),
        json!({"mode": "repeatable", "max_firings": 0}),
        json!({"mode": "repeatable", "max_firings": 1.5}),
        json!({"mode": "twice"}),
        json!({"mode": "once", "unnamed": null}),
        json!({"type": "once"}),
        json!("once"),
        json!("repeatable"),
    ]);
    let stated = prop_oneof![
        2 => once.prop_map(|old| Part::becomes(old, json!(1))),
        2 => repeatable.prop_map(Part::goes),
        2 => most,
        3 => other.prop_map(|old| Part::stands(old).said("value", "")),
    ];
    fields(vec![
        optional("cardinality", "with/cap", stated),
        required("max_firings", "with/max_firings", left()),
    ])
}

/// Returns the cases of an old `switch`.
fn cases() -> impl Strategy<Value = Part> {
    let case = fields(vec![
        must(
            "port",
            "port",
            words(vec![("large", "large"), ("small", "small")]),
        ),
        must("condition", "when", guards()),
        unnamed("", ""),
    ]);
    vec(case.prop_map(|fields| Object::of(fields).part()), 0..3).prop_map(list)
}

/// A row of the table of kinds: the old type, its kind here, its own fields, and what converting writes where they do not state it.
type Row = (
    &'static str,
    &'static str,
    Vec<BoxedStrategy<Vec<Field>>>,
    Vec<(&'static str, Value)>,
);

/// Returns the rows of the types whose nodes compute, choose and fan out.
fn choosing_rows() -> Vec<Row> {
    let expression = prop_oneof![
        "[a-z]{1,5} \\* 2"
            .prop_map(|text: String| Part::becomes(json!(text), json!({"$expr": text}))),
        odd(json!(7)),
    ];
    let one_case = |part: Part| part.within(|when| json!([{"port": "true", "when": when}]));
    vec![
        (
            "transform",
            "transform@1",
            vec![must("expression", "with/value", expression)],
            vec![],
        ),
        (
            "switch",
            "switch@1",
            vec![
                must("cases", "with/cases", cases()),
                optional(
                    "default_port",
                    "with/default_port",
                    words(vec![("small", "small")]),
                ),
                optional(
                    "mode",
                    "with/mode",
                    words(vec![
                        ("first_match", "first_match"),
                        ("all_matches", "all_matches"),
                    ]),
                ),
            ],
            vec![],
        ),
        (
            "if_else",
            "switch@1",
            vec![required(
                "condition",
                "with/cases",
                prop_oneof![1 => odd(Value::Null), 8 => guards()].prop_map(one_case),
            )],
            vec![("with/cases", json!([{"port": "true"}]))],
        ),
        (
            "map",
            "map@1",
            vec![
                must(
                    "over",
                    "with/over",
                    valued(Takes::Expression).prop_filter(NULL, is_stated),
                ),
                optional("max_items", "with/max_items", count()),
                optional("max_concurrent", "with/max_concurrent", count()),
            ],
            vec![],
        ),
    ]
}

/// Returns the rows of the types whose nodes wait: for a time, for a person and for a model.
fn waiting_rows() -> Vec<Row> {
    vec![
        (
            "wait",
            "wait@1",
            vec![
                optional("duration_seconds", "with/duration_seconds", count()),
                optional(
                    "until",
                    "with/until",
                    Just(Part::becomes(
                        json!({"$path": "$.input.data.due"}),
                        json!({"$expr": "$.input.data.due"}),
                    )),
                ),
            ],
            vec![],
        ),
        (
            "human_approval",
            "approval@1",
            vec![
                must(
                    "title",
                    "with/title",
                    valued(Takes::Template).prop_filter(NULL, is_stated),
                ),
                optional(
                    "context",
                    "with/context",
                    valued(Takes::Template).prop_filter(NULL, is_stated),
                ),
                optional("timeout_seconds", "with/window_seconds", count()),
            ],
            vec![],
        ),
        (
            "llm",
            "llm@1",
            vec![
                optional("model", "with/model", words(vec![("small", "small")])),
                must(
                    "prompt",
                    "with/prompt",
                    valued(Takes::Template).prop_filter(NULL, is_stated),
                ),
                optional(
                    "system_prompt",
                    "with/system_prompt",
                    valued(Takes::Template).prop_filter(NULL, is_stated),
                ),
                optional("max_tokens", "with/max_tokens", count()),
                optional("temperature", "with/temperature", count()),
                optional(
                    "output_schema",
                    "with/output_schema",
                    raw().prop_filter(NULL, is_stated),
                ),
            ],
            vec![("with/model", json!("claude-sonnet-4-6"))],
        ),
    ]
}

/// Returns the rows of the types whose nodes gather, send, take and call.
fn sending_rows() -> Vec<Row> {
    let failures = prop_oneof![
        (0..9_u32).prop_map(|count| Part::becomes(json!(count), json!({"count": count}))),
        Just(Part::becomes(json!(0.5), json!({"fraction": 0.5}))),
        Just(Part::becomes(json!(1.0), json!({"fraction": 1.0}))),
        odd(json!("two")),
    ];
    let schema = || raw().prop_filter(NULL, is_stated);
    let called = json!({"scope": {"$expr": "$.input.scope"}, "data": {}});
    let arguments = valued(Takes::Expression).prop_filter(NULL, is_stated);
    let arguments = arguments.prop_map(|part| {
        part.within(|data| json!({"scope": {"$expr": "$.input.scope"}, "data": data}))
    });
    let gone = values().prop_filter("a null is left out", |value| !value.is_null());
    vec![
        (
            "collect",
            "collect@1",
            vec![
                optional("tolerated_failures", "with/tolerated_failures", failures),
                optional(
                    "straggler_timeout_seconds",
                    "with/straggler_timeout_seconds",
                    count(),
                ),
            ],
            vec![],
        ),
        (
            "emit",
            "emit@1",
            vec![
                must("emit", "with/name", words(vec![("found", "found")])),
                optional(
                    "payload",
                    "with/payload",
                    valued(Takes::Expression).prop_filter(NULL, is_stated),
                ),
                optional("data_schema", "with/data_schema", schema()),
                cardinality(),
            ],
            vec![],
        ),
        (
            "receive",
            "receive@1",
            vec![
                must("receive", "with/name", words(vec![("note", "note")])),
                optional("data_schema", "with/data_schema", schema()),
                cardinality(),
            ],
            vec![],
        ),
        (
            "workflow_call",
            "call@1",
            vec![
                must(
                    "workflow",
                    "with/workflow",
                    words(vec![("payouts", "payouts")]),
                ),
                optional("arguments", "with/arguments", arguments),
                optional("ports", "", gone.prop_map(Part::dropped)),
            ],
            vec![("with/arguments", called)],
        ),
    ]
}

/// Returns the rows of the types whose kind a worker of the project's carries: one that a context contributed, and the one that `--kind` names.
fn carried_rows() -> Vec<Row> {
    let own = |name: &str| {
        vec![required(
            name,
            &format!("with/{name}"),
            valued(Takes::Other),
        )]
    };
    vec![
        (
            "ctx_shop_refund_order",
            "shop.refund_order@1",
            own("order"),
            vec![],
        ),
        (NAMED, NAMED_KIND, own("goal"), vec![]),
    ]
}

/// Returns the fields that a node of the old `kind` has beside its own: those that every node has, but for an approval's time limit, which is its own.
fn common(kind: &str) -> BoxedStrategy<Vec<Field>> {
    let (collects, receives) = (kind == "collect", kind == "receive");
    let unnamed_here = |part: Part| Part::stands(part.old).said("field", "");
    let joins = [
        "all_success",
        "none_failed_min_one_success",
        "all_done",
        "any_success",
        "any_failed",
        "all_failed",
    ];
    let rule = prop_oneof![
        6 => words(joins.map(|word| (word, word)).to_vec()),
        1 => odd(json!("one_success")),
    ];
    let on_error = prop_oneof![
        4 => words(vec![("fail_graph", "fail_run"), ("continue", "continue")]),
        1 => odd(json!("stop")),
    ];
    let mut all = vec![
        optional("label", "label", text()),
        optional("description", "description", text()),
        if collects || receives {
            optional("join_rule", "join_rule", rule.prop_map(unnamed_here))
        } else {
            optional("join_rule", "join", rule)
        },
        if collects || receives {
            optional("when", "when", guards().prop_map(unnamed_here))
        } else {
            optional("when", "when", guards())
        },
        if receives {
            optional("on_error", "on_error", on_error.prop_map(unnamed_here))
        } else {
            optional("on_error", "on_error", on_error)
        },
        optional("retry", "retry", retry()),
    ];
    if kind != "human_approval" {
        all.push(optional("timeout_seconds", "timeout_seconds", count()));
    }
    fields(all)
}

/// Returns an old `retry`.
fn retry() -> impl Strategy<Value = Part> {
    let most = count().prop_map(|part| part.said("field", ""));
    let fields = fields(vec![
        optional("maximum_attempts", "attempts", count()),
        optional("initial_interval_seconds", "first_seconds", count()),
        optional("backoff_coefficient", "factor", count()),
        optional(
            "non_retryable_error_types",
            "non_retryable_error_types",
            Just(Part::stands(json!(["shop.gone"]))),
        ),
        optional("maximum_interval_seconds", "maximum_interval_seconds", most),
        unnamed("", ""),
    ]);
    fields.prop_map(|fields| Object::of(fields).part())
}

/// Returns a node of the type `old`, which becomes one of the kind `kind`, or which is left where it has none, whose own fields are of `own`, and which converting gives `written` where they state none.
pub(crate) fn node(
    (old, kind): (&'static str, Option<&'static str>),
    own: BoxedStrategy<Vec<Field>>,
    written: Vec<(&'static str, Value)>,
) -> BoxedStrategy<Node> {
    let joins = !matches!(old, "collect" | "receive");
    (own, common(old))
        .prop_map(move |(own, common)| {
            let part = match kind {
                Some(kind) => Part::becomes(json!(old), json!(kind)),
                None if old == "source" => Part::stands(json!(old)),
                None => Part::stands(json!(old)).said("kind", ""),
            };
            let typed = Field {
                from: "type".to_owned(),
                to: "kind".to_owned(),
                part,
            };
            Node {
                fields: [vec![typed], common, own].concat(),
                written: written.clone(),
                joins,
                said: (old == "if_else").then_some("choice_rewritten"),
            }
        })
        .boxed()
}

/// Returns nodes of every type that is no `source`.
pub(crate) fn nodes() -> BoxedStrategy<Node> {
    let rows = [
        choosing_rows(),
        waiting_rows(),
        sending_rows(),
        carried_rows(),
    ]
    .into_iter()
    .flatten();
    let mut every: Vec<BoxedStrategy<Node>> = rows
        .map(|(old, kind, mut own, written)| {
            own.push(if matches!(old, NAMED | "ctx_shop_refund_order") {
                required("own", "with/own", valued(Takes::Other))
            } else {
                unnamed("", "with/")
            });
            node((old, Some(kind)), fields(own), written)
        })
        .collect();
    for left in ["agent", "http_request", "webhook"] {
        every.push(node(
            (left, None),
            required("goal", "with/goal", raw()),
            vec![],
        ));
    }
    proptest::strategy::Union::new(every).boxed()
}
