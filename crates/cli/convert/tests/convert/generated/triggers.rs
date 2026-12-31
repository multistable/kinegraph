// SPDX-License-Identifier: Apache-2.0
//! Generated triggers of the old format, a `source` of each type that a row of converting §3 names and of one that none does, each with the fields that its row names, with what the old format stamped on it, with a field that no row names in its `source` and one beside it, and with a field that stands at the other of the two places.

use json_strategies::values;
use proptest::collection::vec;
use proptest::prelude::{BoxedStrategy, Just, Strategy, prop_oneof};
use serde_json::json;

use super::nodes::{NULL, Node, fields, is_stated, node, odd, text, words};
use super::values::{Takes, valued};
use super::{Field, Object, Part, left, list, optional, required, unnamed};

/// Returns triggers of each type that a row names, and of one that none does.
pub(crate) fn triggers() -> BoxedStrategy<Node> {
    let typed = |old: &'static str| {
        Just(vec![Field {
            from: "source/type".to_owned(),
            to: String::new(),
            part: Part::goes(json!(old)),
        }])
        .boxed()
    };
    let stamps = || {
        fields(vec![
            required(
                "source/created_at",
                "",
                Just(Part::goes(json!("2026-01-01"))),
            ),
            required(
                "source/updated_at",
                "",
                Just(Part::goes(json!("2026-01-02"))),
            ),
            required(
                "source/_id",
                "",
                prop_oneof![
                    Just(Part::goes(json!("start"))),
                    Just(Part::dropped(json!("begin")))
                ],
            ),
            required(
                "source/id",
                "",
                prop_oneof![
                    Just(Part::goes(json!("start"))),
                    Just(Part::dropped(json!("begin")))
                ],
            ),
            unnamed("source/", "with/"),
            unnamed("beside_", "with/beside_"),
        ])
    };
    let mapped = valued(Takes::Expression).prop_filter(NULL, is_stated);
    let kept = || {
        let stated = left().prop_filter(NULL, is_stated);
        prop_oneof![
            optional("input_mapping", "with/input_mapping", stated),
            required("source/input_mapping", "with/input_mapping", left()),
        ]
        .boxed()
    };
    let schedule = values().prop_map(|cron| {
        let source = json!({"type": "schedule", "cron": cron, "_id": "begin"});
        vec![Field {
            from: "source".to_owned(),
            to: "with/source".to_owned(),
            part: Part::stands(source).said("kind", "/type"),
        }]
    });
    let taking_none = |old, kind| {
        let own = fields(vec![typed(old), stamps(), kept()]);
        node(("source", Some(kind)), own, vec![])
    };
    let dropped = values().prop_map(Part::dropped);
    let webhook = vec![
        typed("webhook"),
        stamps(),
        webhook(),
        optional("input_mapping", "with/input_mapping/data", mapped),
        required("source/input_mapping", "", dropped),
        required("allowed_methods", "with/allowed_methods", left()),
    ];
    prop_oneof![
        1 => taking_none("direct", "on_start@1"),
        1 => taking_none("phone_call", "on_start@1"),
        1 => taking_none("call", "on_call@1"),
        1 => node(("source", None), schedule.boxed(), vec![]),
        3 => node(("source", Some("on_webhook@1")), fields(webhook), vec![("with/input_mapping", json!({}))]),
    ]
    .boxed()
}

/// Returns the own fields of a webhook's trigger, but for its mapping.
fn webhook() -> BoxedStrategy<Vec<Field>> {
    let methods = vec(
        prop_oneof![
            words(vec![("POST", "POST"), ("PUT", "PUT"), ("PATCH", "PATCH")]),
            odd(json!("GET")),
        ],
        0..3,
    );
    let signed = [
        "algorithm",
        "header_name",
        "signature_format",
        "signed_payload_format",
        "timestamp_header",
        "timestamp_tolerance_seconds",
    ];
    let mut signed: Vec<_> = signed
        .iter()
        .map(|name| optional(name, name, text()))
        .collect();
    signed.push(unnamed("", ""));
    let key = |part: &'static str| Field {
        from: part.to_owned(),
        to: "secret".to_owned(),
        part: Part::becomes(json!({"key": "shop"}), json!("shop")),
    };
    let named = |kind: &'static str| Field {
        from: "type".to_owned(),
        to: String::new(),
        part: Part::goes(json!(kind)),
    };
    let proof = move |kind: &'static str, secret: &'static str, more: Vec<Field>| {
        let fields = [vec![named(kind), key(secret)], more].concat();
        Object::of(fields)
            .part()
            .within(|proof| json!({kind: proof}))
    };
    let auth = prop_oneof![
        unnamed("", "").prop_map(move |more| proof("bearer", "token", more)),
        fields(signed).prop_map(move |more| proof("hmac", "secret", more)),
        odd(json!({"type": "none"})),
        odd(json!({"type": "bearer", "token": "words"})),
    ];
    let content = prop_oneof![
        Just(Part::goes(json!("application/json"))),
        Just(Part::stands(json!("application/json; charset=utf-8")).said("field", "")),
        Just(Part::stands(json!("text/csv")).said("field", "")),
    ];
    fields(vec![
        optional(
            "source/slug",
            "with/slug",
            words(vec![("Shop-Orders", "shop-orders"), ("orders", "orders")]),
        ),
        optional(
            "source/allowed_methods",
            "with/methods",
            methods.prop_map(list),
        ),
        optional("source/auth", "with/auth", auth),
        optional("source/content_type", "with/content_type", content),
        optional("source/description", "description", text()),
    ])
}
