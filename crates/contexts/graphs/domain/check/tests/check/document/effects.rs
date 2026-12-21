// SPDX-License-Identifier: Apache-2.0
//! A node of an effect, checked by its kind's manifest in the lock file beside the document: the
//! lookup of the manifest, the node's ports `main` and `error`, its `retry` and
//! `timeout_seconds`, its configuration against `config`, what this build does not check of it,
//! and the manifests that a graph holds.

use graphs::{Join, Name};
use kinegraph_check::{LockFile, Shape};
use serde_json::{Value, json};

use crate::document::{changed, checked, checked_beside, document, found};
use crate::lock::{lock_file, pick, refund};

/// The finding of an object with the key `$expr` that is no expression.
const NO_EXPRESSION: &str = "An expression is an object with the one key \"$expr\", whose value \
                             is text, and this object, which holds \"$expr\", is not one.";

/// Returns the name of a node or a port.
fn name(name: &str) -> Name {
    Name(name.to_owned())
}

/// Returns the lock file that the check makes of `manifests`.
fn lock_of(manifests: &[Value]) -> LockFile {
    crate::lock::checked(&json!({"lock": 1, "kinds": manifests})).unwrap()
}

/// Returns the lock file of the page's effect and process.
fn lock() -> LockFile {
    crate::lock::checked(&lock_file()).unwrap()
}

/// Returns the manifest of an effect of `kind`, at version `1`, whose `config` is `config` and
/// whose port `main` emits what `schema` says.
fn effect(kind: &str, config: &Value, schema: &Value) -> Value {
    json!({
        "manifest": 1,
        "kind": kind,
        "version": "1",
        "shape": "effect",
        "description": "Do one thing.",
        "config": config,
        "ports": {"main": {"schema": schema}}
    })
}

/// Returns the thin path's document: the [`document`], whose last node, `done`, is a refund of
/// `shop.refund@1` that two edges enter, with a retry of its own and its configuration in
/// expressions.
fn refunds() -> Value {
    let refund = json!({
        "id": "done",
        "kind": "shop.refund@1",
        "join": "any_success",
        "retry": {"attempts": 3},
        "with": {"order_id": {"$expr": "input.order_id"}, "cents": {"$expr": "input.cents"}}
    });
    changed(document(), "/nodes/4", Some(refund))
}

/// Returns the findings that refuse the [`refunds`] document, with `value` at `at`, or with
/// nothing there where `value` is none, beside the lock file of the page's effect and process.
fn refused_with(at: &str, value: Option<Value>) -> Vec<(String, String)> {
    checked_beside(&changed(refunds(), at, value), &lock()).unwrap_err()
}

/// Returns the findings that refuse the [`refunds`] document whose refund is a node of `kind`
/// configured with `with`, beside `lock_file`; none where it is checked.
fn configured(kind: &str, with: &Value, lock_file: &LockFile) -> Vec<(String, String)> {
    let node = json!({"id": "done", "kind": kind, "join": "any_success", "with": with});
    let document = changed(refunds(), "/nodes/4", Some(node));
    checked_beside(&document, lock_file)
        .err()
        .unwrap_or_default()
}

/// The thin path's document checks beside its lock file, and its refund is a node of an
/// effect, with the ports `main` and `error`.
///
/// Scenario: the document of a start, a transform, a switch, a wait and a refund of
/// `shop.refund@1`, which two edges enter, is checked beside the lock file of the page's effect
/// and process.
///
/// Expected behavior:
/// - it is a graph;
/// - the refund is of the kind `shop.refund` at version `1`, an effect, with the ports `main`
///   and `error` in that order, its join `any_success`, and its configuration as written.
#[test]
fn the_thin_path_s_document_checks_beside_its_lock_file() {
    let graph = checked_beside(&refunds(), &lock()).unwrap();
    let refund = graph.node(&name("done")).unwrap();
    assert_eq!(
        (refund.kind().0.as_str(), refund.version().0.as_str()),
        ("shop.refund", "1")
    );
    assert!(matches!(refund.shape(), Shape::Effect(_)));
    assert_eq!(refund.ports(), [name("main"), name("error")]);
    assert_eq!(refund.join(), Join::AnySuccess);
    let with = json!({"order_id": {"$expr": "input.order_id"}, "cents": {"$expr": "input.cents"}});
    assert_eq!(refund.with(), with.as_object());
}

/// A start and an effect whose `config` declares no field, on a node that writes no `with`,
/// check into a graph: the first document that a machine runs.
///
/// Scenario: the document of a start and a node of `shop.ping@1`, one edge between them, is
/// checked beside a lock file that holds the manifest of `shop.ping@1`, whose `config` is an
/// exact object of no field.
///
/// Expected behavior:
/// - it is a graph of the two nodes, `start` the one trigger;
/// - `ping` is an effect, with no configuration and the ports `main` and `error`.
#[test]
fn a_start_and_an_effect_of_no_configuration_check_into_a_graph() {
    let config = json!({"type": "object", "additionalProperties": false});
    let ping = effect("shop.ping", &config, &json!({"type": "object"}));
    let document = json!({
        "kinegraph": 1,
        "name": "pings",
        "nodes": [{"id": "start", "kind": "on_start@1"}, {"id": "ping", "kind": "shop.ping@1"}],
        "edges": [{"from": "start", "to": "ping"}]
    });
    let graph = checked_beside(&document, &lock_of(&[ping])).unwrap();
    let triggers: Vec<&str> = graph.triggers().map(|node| node.id().0.as_str()).collect();
    assert_eq!(triggers, ["start"]);
    let ping = graph.node(&name("ping")).unwrap();
    assert!(matches!(ping.shape(), Shape::Effect(_)));
    assert_eq!(ping.with(), None);
    assert_eq!(ping.ports(), [name("main"), name("error")]);
}

/// A node of a kind with a namespace is refused at its kind where the lock file holds no
/// manifest of the kind at that version (document §2).
///
/// Scenario: the thin path's document is checked beside the lock file of a project of no kinds;
/// beside the page's lock file with the refund at version `2`; and with the refund of
/// `shop.hold@v2.1-beta_1`, a version of the namespace's characters.
///
/// Expected behavior:
/// - one finding each, at the refund's kind, which names the kind and its version and says to
///   add its manifest to the lock file.
#[test]
fn a_kind_whose_manifest_the_lock_file_does_not_hold_is_refused() {
    let message = |kind: &str| {
        format!(
            "The lock file holds no manifest of \"{kind}\", which the check needs of a kind with a \
             namespace: add the manifest that the kind's code gives to the lock file."
        )
    };
    let none = checked_beside(&refunds(), &LockFile::empty()).unwrap_err();
    assert_eq!(none, [found("/nodes/4/kind", &message("shop.refund@1"))]);
    let second = refused_with("/nodes/4/kind", Some(json!("shop.refund@2")));
    assert_eq!(second, [found("/nodes/4/kind", &message("shop.refund@2"))]);
    let hold = refused_with("/nodes/4/kind", Some(json!("shop.hold@v2.1-beta_1")));
    assert_eq!(
        hold,
        [found("/nodes/4/kind", &message("shop.hold@v2.1-beta_1"))]
    );
}

/// A node of a kind whose manifest is a process's or a trigger's is refused as not checked.
///
/// Scenario: the refund is made a node of `shop.pick@1`, the page's process; and, beside a lock
/// file that holds a trigger's manifest of `shop.on_order@1`, a node of that kind.
///
/// Expected behavior:
/// - one finding each, at the kind: "This build does not check" and the kind.
#[test]
fn a_node_of_a_process_or_a_trigger_is_refused_as_not_checked() {
    let process = refused_with("/nodes/4/kind", Some(json!("shop.pick@1")));
    let says = "This build does not check \"shop.pick@1\".";
    assert_eq!(process, [found("/nodes/4/kind", says)]);
    let trigger = json!({"shape": "trigger", "kind": "shop.on_order", "version": "1"});
    let lock_file = lock_of(&[refund(), pick(), trigger]);
    let document = changed(refunds(), "/nodes/4/kind", Some(json!("shop.on_order@1")));
    let says = "This build does not check \"shop.on_order@1\".";
    assert_eq!(
        checked_beside(&document, &lock_file).unwrap_err(),
        [found("/nodes/4/kind", says)]
    );
}

/// A node of an effect takes `retry` and `timeout_seconds`, each of its form (document §2).
///
/// Scenario: the refund's retry gives no attempt, names an `exhausted` of neither name and
/// holds a field `x`, and its `timeout_seconds` is 0; in another document its retry and
/// timeout each hold the least value that they take; and in a third, the most.
///
/// Expected behavior:
/// - four findings, at `attempts`, `exhausted`, `x` and `timeout_seconds`, each of which says
///   what the field holds;
/// - the others are graphs.
#[test]
fn an_effect_s_node_takes_retry_and_timeout_seconds_each_of_its_form() {
    let retry = json!({"attempts": 0, "exhausted": "x", "x": 1});
    let broken = changed(refunds(), "/nodes/4/retry", Some(retry));
    let broken = changed(broken, "/nodes/4/timeout_seconds", Some(json!(0)));
    assert_eq!(
        checked_beside(&broken, &lock()).unwrap_err(),
        [
            found(
                "/nodes/4/retry/attempts",
                "\"attempts\" is a whole number from 1 to 4,294,967,295, and this value is not \
                 one."
            ),
            found(
                "/nodes/4/retry/exhausted",
                "\"exhausted\" is one of fail, hold, and this value is none of them."
            ),
            found(
                "/nodes/4/retry/x",
                "The field \"retry\" takes no field \"x\"."
            ),
            found(
                "/nodes/4/timeout_seconds",
                "\"timeout_seconds\" is a whole number of seconds from 1 to 4,294,967,295, and \
                 this value is not one."
            ),
        ]
    );
    let retry = json!({
        "attempts": 1, "first_seconds": 0, "factor": 1, "exhausted": "hold", "hold_seconds": 60
    });
    let least = changed(refunds(), "/nodes/4/retry", Some(retry));
    let least = changed(least, "/nodes/4/timeout_seconds", Some(json!(1)));
    assert!(checked_beside(&least, &lock()).is_ok());
    let retry = json!({"attempts": 4_294_967_295_u32, "hold_seconds": 2_592_000});
    let most = changed(refunds(), "/nodes/4/retry", Some(retry));
    let most = changed(
        most,
        "/nodes/4/timeout_seconds",
        Some(json!(4_294_967_295_u32)),
    );
    assert!(checked_beside(&most, &lock()).is_ok());
}

/// What this build does not check of an effect's node is refused, never tried:
/// `non_retryable_error_types` and `connection`, where the node or its kind's manifest states
/// them.
///
/// Scenario: the refund's manifest states `non_retryable_error_types` in its retry; in another
/// lock file it states `connection`; the refund itself states `non_retryable_error_types` in
/// its retry; and it states a `connection`.
///
/// Expected behavior:
/// - one finding each: at the refund's kind where its manifest states the field, which names
///   the field and the kind; and at the field where the node states it, which names the field.
#[test]
fn what_an_effect_s_node_or_manifest_states_that_is_not_checked_is_refused() {
    let listed = changed(
        refund(),
        "/retry/non_retryable_error_types",
        Some(json!(["shop.busy"])),
    );
    let connected = changed(refund(), "/connection", Some(json!("optional")));
    for (manifest, field) in [
        (listed, "non_retryable_error_types"),
        (connected, "connection"),
    ] {
        let says = format!(
            "This build does not check \"{field}\", which the manifest of \"shop.refund@1\" states."
        );
        assert_eq!(
            checked_beside(&refunds(), &lock_of(&[manifest])).unwrap_err(),
            [found("/nodes/4/kind", &says)]
        );
    }
    let at = "/nodes/4/retry/non_retryable_error_types";
    let says = "This build does not check \"non_retryable_error_types\".";
    assert_eq!(
        refused_with(at, Some(json!(["shop.busy"]))),
        [found(at, says)]
    );
    let says = "This build does not check \"connection\".";
    assert_eq!(
        refused_with("/nodes/4/connection", Some(json!("shop"))),
        [found("/nodes/4/connection", says)]
    );
}

/// An effect's node writes in `with` the fields that its kind's `config` declares, and each that
/// it requires: `config` is an exact object (manifest §2).
///
/// Scenario: the refund's configuration holds a field `x` too; leaves `cents` out; is a list;
/// and is left out.
///
/// Expected behavior:
/// - one finding at `x`, which the configuration does not take;
/// - one at the configuration, which states `cents`;
/// - one at the configuration, which is an object;
/// - two at the node, which state `cents` and `order_id`, by their messages as text.
#[test]
fn an_effect_s_configuration_holds_the_fields_that_config_declares() {
    let named = "The configuration of a node of this kind";
    let extra = refused_with("/nodes/4/with/x", Some(json!(1)));
    let takes = format!("{named} takes no field \"x\".");
    assert_eq!(extra, [found("/nodes/4/with/x", &takes)]);
    let left = refused_with("/nodes/4/with/cents", None);
    let states = |field: &str| format!("{named} states \"{field}\", and this one does not.");
    assert_eq!(left, [found("/nodes/4/with", &states("cents"))]);
    let list = refused_with("/nodes/4/with", Some(json!([])));
    let object = format!("{named} is an object, and this value is not one.");
    assert_eq!(list, [found("/nodes/4/with", &object)]);
    assert_eq!(
        refused_with("/nodes/4/with", None),
        [
            found("/nodes/4", &states("cents")),
            found("/nodes/4", &states("order_id"))
        ]
    );
}

/// Each field of an effect's configuration holds a form that its position takes (manifest §2,
/// document §4), and what this build does not check of it is refused as not checked.
///
/// Scenario: of `shop.refund@1`, the template `note` holds text, and an expression; `order_id`,
/// which takes an expression, holds a literal, and each of three objects with the key `$expr`
/// that are no expression: one whose `$expr` is a number, one with another key, and a guard's
/// form in CEL. Of `shop.label@1`, whose `size` says nothing of what it takes, whose
/// `data_schema` is a field that `x-stated-by` names, and whose `address` takes a secret: `size`
/// holds an expression, a literal, and an object whose `$expr` is a number; `data_schema` holds
/// a schema, a number, and an expression; `address` holds text. Of `shop.tag@1`, whose `config`
/// takes an expression at every position: `tag` holds one.
///
/// Expected behavior:
/// - what a position that takes a template or a secret holds is refused as not checked, at the
///   field, whatever it holds;
/// - a literal where an expression may stand, and a literal where none may, are refused as not
///   checked, at the field;
/// - an object with the key `$expr` that is no expression is refused at the field, with what an
///   expression is, where an expression may stand and where none may;
/// - an expression where none may stand is refused at the field, with the mend: a literal;
/// - the schema that the field of `x-stated-by` holds is taken, a number there is refused as no
///   schema, and an expression there as one where none may stand;
/// - an expression under a `config` that takes one at every position is taken.
#[test]
fn each_field_holds_a_form_that_its_position_takes() {
    let not = |what: &str| {
        format!("This build does not check what a position that takes a {what} holds.")
    };
    let literal = "This build does not check a literal in a node's configuration, since it would \
                   read the type of its position.";
    let none = "This position takes no expression, as the kind's manifest leaves it without \
                \"x-takes\", and this value is one: write a literal.";
    let schema = "This field holds a schema, which is an object, and this value is not one.";
    let expression = json!({"$expr": "input.order_id"});
    let lock = lock();
    let refund = |field: &str, value: &Value| {
        let mut with =
            json!({"order_id": {"$expr": "input.order_id"}, "cents": {"$expr": "input.cents"}});
        with[field] = value.clone();
        configured("shop.refund@1", &with, &lock)
    };
    let at = |field: &str| format!("/nodes/4/with/{field}");
    assert_eq!(
        refund("note", &json!("hi")),
        [found(&at("note"), &not("\"template\""))]
    );
    assert_eq!(
        refund("note", &expression),
        [found(&at("note"), &not("\"template\""))]
    );
    assert_eq!(
        refund("order_id", &json!("o1")),
        [found(&at("order_id"), literal)]
    );
    for value in [
        json!({"$expr": 5}),
        json!({"$expr": "input.cents", "junk": true}),
        json!({"$expr": "input.cents > 1", "lang": "cel"}),
    ] {
        let refused = refund("order_id", &value);
        assert_eq!(refused, [found(&at("order_id"), NO_EXPRESSION)], "{value}");
    }
    let config = json!({
        "type": "object",
        "properties": {
            "size": {"type": "integer"},
            "data_schema": {"type": "object"},
            "address": {"type": "string", "x-takes": "secret"}
        },
        "additionalProperties": false
    });
    let data = json!({"type": "object", "properties": {"data": {"x-stated-by": "data_schema"}}});
    let tag_config = json!({
        "type": "object",
        "x-takes": "expression",
        "properties": {"tag": {"type": "string"}},
        "additionalProperties": false
    });
    let labels = lock_of(&[
        effect("shop.label", &config, &data),
        effect("shop.tag", &tag_config, &json!({"type": "object"})),
    ]);
    let label =
        |field: &str, value: &Value| configured("shop.label@1", &json!({field: value}), &labels);
    assert_eq!(label("size", &expression), [found(&at("size"), none)]);
    assert_eq!(label("size", &json!(3)), [found(&at("size"), literal)]);
    let refused = label("size", &json!({"$expr": 5}));
    assert_eq!(refused, [found(&at("size"), NO_EXPRESSION)]);
    assert_eq!(label("data_schema", &json!({"type": "string"})), []);
    assert_eq!(
        label("data_schema", &json!(3)),
        [found(&at("data_schema"), schema)]
    );
    assert_eq!(
        label("data_schema", &expression),
        [found(&at("data_schema"), none)]
    );
    assert_eq!(
        label("address", &json!("x")),
        [found(&at("address"), &not("\"secret\""))]
    );
    assert_eq!(
        configured("shop.tag@1", &json!({"tag": expression}), &labels),
        []
    );
}

/// An edge leaves the port `error` only of a node that says `on_error: continue` (document §7,
/// 7; foundations §2.3), and that is judged where the node's `on_error` was read.
///
/// Scenario: an edge from the refund's port `error` enters a new transform, `notify`, while the
/// refund leaves `on_error` out; says `fail_run`; says `continue`; and names neither of the two.
///
/// Expected behavior:
/// - where it leaves it out or says `fail_run`, one finding, at the edge's port, which says that
///   only a node that says `continue` has an edge on its port `error`;
/// - the document where the refund says `continue` is a graph;
/// - one finding, at the refund's `on_error`, and none at the edge.
#[test]
fn an_edge_leaves_the_port_error_only_of_a_node_that_says_on_error_continue() {
    let notify = json!({"id": "notify", "kind": "transform@1", "with": {"value": 1}});
    let error = json!({"from": "done", "port": "error", "to": "notify"});
    let document = changed(refunds(), "/nodes/5", Some(notify));
    let document = changed(document, "/edges/5", Some(error));
    let says = "The node it leaves does not say \"on_error\": \"continue\", and only a node that \
                says so has an edge on its port \"error\".";
    assert_eq!(
        checked_beside(&document, &lock()).unwrap_err(),
        [found("/edges/5/port", says)]
    );
    let fails = changed(
        document.clone(),
        "/nodes/4/on_error",
        Some(json!("fail_run")),
    );
    assert_eq!(
        checked_beside(&fails, &lock()).unwrap_err(),
        [found("/edges/5/port", says)]
    );
    let continues = changed(
        document.clone(),
        "/nodes/4/on_error",
        Some(json!("continue")),
    );
    assert!(checked_beside(&continues, &lock()).is_ok());
    let neither = changed(document, "/nodes/4/on_error", Some(json!("x")));
    let says = "\"on_error\" is one of fail_run, continue, and this value is none of them.";
    assert_eq!(
        checked_beside(&neither, &lock()).unwrap_err(),
        [found("/nodes/4/on_error", says)]
    );
}

/// A graph holds the manifests that it was checked against, those of the kinds that its nodes
/// name and no others, so that it equals another only where both were checked against the same.
///
/// Scenario: the thin path's document is checked beside the page's lock file; beside a lock
/// file of the refund alone; and beside one whose refund has another description; and the
/// document with a second refund after the first, beside the page's lock file.
///
/// Expected behavior:
/// - the first two graphs are equal: the process, which no node names, is held by neither;
/// - the third differs from them, though its document is the same;
/// - the document of the four kinds, checked beside the page's lock file and beside none, gives
///   equal graphs;
/// - the graph of two refunds holds the refund's manifest once, as its written form shows: the
///   manifest's description stands in it once.
#[test]
fn a_graph_holds_the_manifests_of_the_kinds_that_its_nodes_name() {
    let page = checked_beside(&refunds(), &lock()).unwrap();
    let alone = checked_beside(&refunds(), &lock_of(&[refund()])).unwrap();
    assert_eq!(page, alone);
    let described = changed(refund(), "/description", Some(json!("Refund an order.")));
    let other = checked_beside(&refunds(), &lock_of(&[described])).unwrap();
    assert_ne!(page, other);
    let four = checked_beside(&document(), &lock()).unwrap();
    assert_eq!(four, checked(&document()).unwrap());
    let with = json!({"order_id": {"$expr": "input.order_id"}, "cents": {"$expr": "input.cents"}});
    let again = json!({"id": "again", "kind": "shop.refund@1", "with": with});
    let twice = changed(refunds(), "/nodes/5", Some(again));
    let twice = changed(
        twice,
        "/edges/5",
        Some(json!({"from": "done", "to": "again"})),
    );
    let twice = format!("{:?}", checked_beside(&twice, &lock()).unwrap());
    let description = "Refund an order at the shop's payment desk.";
    assert_eq!(twice.matches(description).count(), 1, "{twice}");
}
