// SPDX-License-Identifier: Apache-2.0
//! What the check takes and refuses of a receive's node (kinds §5, §9, 5; document §7, 5, 6 and 9):
//! its configuration, its name beside another's, the fields that a node with no firing does not
//! take, the edges that enter and leave it, and what a graph gives of it.

use graphs::{Join, Name, OnError, Rule};
use kinegraph_check::{Graph, Receive, Shape};
use serde_json::{Value, json};

use super::{found_of, found_with, nudged};
use crate::document::{changed, checked, found, judges_as};

/// Returns the receive of the node `asked` in `graph`.
fn asked(graph: &Graph) -> &Receive {
    let Shape::Receive(receive) = graph.node(&Name("asked".to_owned())).unwrap().shape() else {
        panic!("`asked` is no receive");
    };
    receive
}

/// A graph gives a receive with its name, the validator of a message's payload where its document
/// states a schema, and its cap, which holds as 500 where it is left out (kinds §5); its one port is
/// `main`, and no edge enters it.
///
/// Scenario: a document whose receive `asked` states a name, a schema and a cap of 3 is checked; and
/// again with the schema and the cap left out.
///
/// Expected behavior:
/// - it is a graph, whose one trigger is the start, and in which `asked` has the port `main` alone,
///   no guard, and the join and the failure of a node that leaves them out;
/// - its name is `nudge`, its payload is judged as the schema written judges it, and its cap is 3;
/// - with both left out, no validator is given, and the cap is 500.
#[test]
fn a_graph_gives_a_receive_with_its_name_its_payload_s_validator_and_its_cap() {
    let graph = checked(&nudged()).unwrap();
    let triggers: Vec<&str> = (graph.triggers())
        .map(|node| node.id().0.as_str())
        .collect();
    assert_eq!(triggers, ["start"]);
    let node = graph.node(&Name("asked".to_owned())).unwrap();
    assert_eq!(node.ports(), [Name::main()]);
    assert_eq!(
        (node.join(), node.on_error(), node.when()),
        (Join::LEFT_OUT, OnError::LEFT_OUT, None)
    );
    let receive = asked(&graph);
    assert_eq!(
        (receive.name().0.as_str(), receive.cap().get()),
        ("nudge", 3)
    );
    let schema = nudged()["nodes"][2]["with"]["data_schema"].clone();
    let payloads = [json!({"by": "Ann"}), json!({"by": 1}), json!({})];
    judges_as(receive.payload_validator().unwrap(), "", &schema, &payloads);

    let with = json!({"name": "nudge"});
    let graph = checked(&changed(nudged(), "/nodes/2/with", Some(with))).unwrap();
    let receive = asked(&graph);
    assert!(receive.payload_validator().is_none());
    assert_eq!(receive.cap().get(), 500);
}

/// A receive's configuration holds `name`, which it states, written as a node's id is, and
/// `data_schema`, a schema that the validator reads, and `cap`, a whole number of 1 or more; each is
/// a literal, and it holds nothing else (kinds §5, §9, 1 and 3).
///
/// Scenario: `asked` leaves its name out, and its whole configuration; its name holds a space, and
/// is an expression; its schema is a list, is an expression, and holds a reference that leads
/// nowhere; its cap is 0, 4,294,967,296, 1.5 and an expression; and it holds `cardinality`.
///
/// Expected behavior:
/// - the name left out is refused at the configuration, and the configuration left out at the node;
/// - each other is refused at its field, by one finding.
#[test]
fn a_receive_s_configuration_holds_three_literals_each_of_its_form() {
    let with = "/nodes/2/with";
    let says = "The configuration of a receive states \"name\", and this one does not.";
    assert_eq!(
        found_with("/nodes/2/with/name", None),
        [found(with, Rule::FieldNotStated, says)]
    );
    assert_eq!(
        found_with(with, None),
        [found("/nodes/2", Rule::FieldNotStated, says)]
    );
    let name = "This is not a name, which is 1 to 63 of letters, digits, `_` and `-`.";
    let schema = "This field holds a schema, which is an object, and this value is not one.";
    let literal = "A schema is a literal, which holds no expression at any position inside it, and \
                   this object is one.";
    let nowhere = "A \"$ref\" or a \"$dynamicRef\" in \"data_schema\" leads nowhere inside it, and \
                   nothing is fetched.";
    let cap = "\"cap\" is a whole number from 1 to 4,294,967,295, and this value is not one.";
    let other = "The configuration of a receive takes no field \"cardinality\".";
    for (field, value, rule, says) in [
        ("name", json!("a nudge"), Rule::NotAName, name),
        ("name", json!({"$expr": "input.n"}), Rule::NotAName, name),
        ("data_schema", json!([]), Rule::WrongForm, schema),
        (
            "data_schema",
            json!({"$expr": "input.n"}),
            Rule::ExpressionNotTaken,
            literal,
        ),
        (
            "data_schema",
            json!({"$ref": "#/$defs/gone"}),
            Rule::SchemaUnread,
            nowhere,
        ),
        ("cap", json!(0), Rule::OutOfBounds, cap),
        ("cap", json!(4_294_967_296_u64), Rule::OutOfBounds, cap),
        ("cap", json!(1.5), Rule::WrongForm, cap),
        ("cap", json!({"$expr": "input.n"}), Rule::WrongForm, cap),
        ("cardinality", json!(1), Rule::FieldNotTaken, other),
    ] {
        let at = format!("{with}/{field}");
        let refused = found_with(&at, Some(value.clone()));
        assert_eq!(refused, [found(&at, rule, says)], "{field}: {value}");
    }
}

/// No two receives of a document share a name, the case of letters ignored, and the second is
/// refused at its name, whatever its other fields are (kinds §5, §9, 5).
///
/// Scenario: a second receive, with a transform after it, is given the name `nudge`; `NUDGE`; `NUDGE`
/// beside a cap of 0; and `nudged`; and a third, after one of `NUDGE`, the name `Nudge`.
///
/// Expected behavior:
/// - the first two are refused at the second's name, which names the first's, and the third there and
///   at its cap;
/// - `nudged` is taken;
/// - of three, the second and the third are each refused at its name.
#[test]
fn two_receives_share_no_name_the_case_of_letters_ignored() {
    let says = "Another receive has the name \"nudge\", and no two receives share a name, the case \
                of letters ignored.";
    let beside = |receives: &[Value]| {
        let mut document = nudged();
        for (index, with) in receives.iter().enumerate() {
            let (id, after) = (format!("r{index}"), format!("after{index}"));
            let nodes = document["nodes"].as_array_mut().unwrap();
            nodes.push(json!({"id": id, "kind": "receive@1", "with": with}));
            nodes.push(crate::reads::transform(&after, &json!(1)));
            let edges = document["edges"].as_array_mut().unwrap();
            edges.push(crate::reads::edge(&id, &after));
        }
        found_of(&document)
    };
    let second = found("/nodes/4/with/name", Rule::StatedTwice, says);
    for name in ["nudge", "NUDGE"] {
        assert_eq!(
            beside(&[json!({"name": name})]),
            std::slice::from_ref(&second),
            "{name}"
        );
    }
    let cap = "\"cap\" is a whole number from 1 to 4,294,967,295, and this value is not one.";
    assert_eq!(
        beside(&[json!({"name": "NUDGE", "cap": 0})]),
        [
            second.clone(),
            found("/nodes/4/with/cap", Rule::OutOfBounds, cap)
        ]
    );
    assert_eq!(beside(&[json!({"name": "nudged"})]), []);
    let third = found("/nodes/6/with/name", Rule::StatedTwice, says);
    assert_eq!(
        beside(&[json!({"name": "NUDGE"}), json!({"name": "Nudge"})]),
        [second, third]
    );
}

/// A receive has no firing, so it takes no `join`, `when` or `on_error`, and no `retry` or
/// `timeout_seconds`, each refused at its field, whatever it holds (document §7, 9).
///
/// Scenario: `asked` states each of the five in turn, of the form that a node takes; and then a
/// `join`, a `when` and an `on_error` of no such form.
///
/// Expected behavior:
/// - each is refused at its field, by one finding that says why.
#[test]
fn a_receive_takes_nothing_of_a_firing_and_nothing_of_attempts() {
    let fired = |field: &str| format!("A receive takes no \"{field}\", since it has no firing.");
    let tried = |field: &str| {
        format!(
            "A node of \"receive@1\" takes no \"{field}\", since its kind's work is not done in \
             attempts."
        )
    };
    for (field, value, says) in [
        ("join", json!("any_success"), fired("join")),
        ("when", json!({"$expr": "true"}), fired("when")),
        ("on_error", json!("continue"), fired("on_error")),
        ("retry", json!({"attempts": 1}), tried("retry")),
        ("timeout_seconds", json!(60), tried("timeout_seconds")),
        ("join", json!("most"), fired("join")),
        ("when", json!(1), fired("when")),
        ("on_error", json!("go_on"), fired("on_error")),
    ] {
        let at = format!("/nodes/2/{field}");
        assert_eq!(
            found_with(&at, Some(value.clone())),
            [found(&at, Rule::FieldNotTaken, &says)],
            "{field}: {value}"
        );
    }
}

/// No edge enters a receive, and it is no trigger: a document whose only roots are receives has no
/// trigger (document §7, 5 and 6; kinds §5).
///
/// Scenario: an edge leads from `sent` into `asked`, and another from the start; and the start and
/// what follows it are taken out.
///
/// Expected behavior:
/// - each edge into `asked` is refused at its `to`, and `asked` is not said to name no join;
/// - the document of the receive alone is refused at its nodes, since it holds no trigger.
#[test]
fn no_edge_enters_a_receive_and_it_is_no_trigger() {
    let into = |from: &str| json!({"from": from, "to": "asked"});
    let twice = changed(nudged(), "/edges/2", Some(into("sent")));
    let twice = changed(twice, "/edges/3", Some(into("start")));
    let says = "The node \"asked\" is a receive, and no edge enters a receive.";
    assert_eq!(
        found_of(&twice),
        [
            found("/edges/2/to", Rule::InEdgeNotTaken, says),
            found("/edges/3/to", Rule::InEdgeNotTaken, says)
        ]
    );
    let alone = changed(nudged(), "/nodes/1", None);
    let alone = changed(alone, "/nodes/0", None);
    let alone = changed(alone, "/edges/0", None);
    let says = "The document holds no trigger, and a run starts from one.";
    assert_eq!(found_of(&alone), [found("/nodes", Rule::NoTrigger, says)]);
}

/// A receive's one port is `main`, and it has no port `error`, since it has no firing that could
/// fail (kinds §5, foundations §2.5).
///
/// Scenario: the edge from `asked` to `told`, which reads what `asked` emitted, leaves by `error`.
///
/// Expected behavior:
/// - one finding, at the edge's port, which says that the node's port is `main`, and none of the
///   read.
#[test]
fn a_receive_has_the_port_main_alone() {
    let says = "The node it leaves has no port \"error\", and its ports are \"main\".";
    assert_eq!(
        found_with("/edges/1/port", Some(json!("error"))),
        [found("/edges/1/port", Rule::UnknownReference, says)]
    );
}
