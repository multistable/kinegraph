// SPDX-License-Identifier: Apache-2.0
//! The rows of the table of kinds of converting §3 for a `source`, by its type: the trigger that it becomes, and what becomes of its own fields, of its mapping, and of what the old format stamped on it.

use serde_json::{Value, json};

use crate::aids::{hold, of_node};
use crate::shared::folder;

/// Returns the old document whose one node is the trigger `start`, with the field `source` and those beside it that `rest` states, beginning at the value of `source`.
fn source(rest: &str) -> String {
    of_node(&format!(
        r#"{{"node_id":"start","type":"source","source":{rest}}}"#
    ))
}

/// Returns the first node of `new` without its id, which is `start`.
fn of_start(new: &Value) -> Value {
    let mut node = new["nodes"][0].as_object().cloned().unwrap();
    assert_eq!(node.remove("id"), Some(json!("start")));
    Value::Object(node)
}

/// A trigger of each type that the table gives a kind becomes a trigger of that kind, and one of any other type is left.
///
/// Scenario: a `source` of `direct`, of `phone_call`, of `call`, the last with an `input_mapping` and with one stated as `null`, and of `schedule`; one with each thing that the old format stamped, as it wrote them and as another wrote them; and one that is no object.
///
/// Expected behavior:
/// - the first two are `on_start@1` and the third `on_call@1`, with nothing under `with`;
/// - a mapping that the kind does not take stands under its old name, left as a field;
/// - the `schedule` keeps `source`, its node's type, as its kind, with no version, and its `source` under `with`, as it stood;
/// - what the old format stamped goes without a word, but for an id that is not its node's, which is said to be dropped;
/// - a `source` that is no object, and so of no type, is left so too.
#[test]
fn a_source_of_each_type_becomes_a_trigger_of_its_kind() {
    let at = folder("sources");
    let cases = r#"
        direct | {"type":"direct"} | {"kind":"on_start@1"} | |
        phone_call | {"type":"phone_call"} | {"kind":"on_start@1"} | |
        call | {"type":"call"} | {"kind":"on_call@1"} | |
        call, with a mapping | {"type":"call","input_mapping":{"id":{"$path":"$.event.id"}}} | {"kind":"on_call@1","with":{"input_mapping":{"id":{"$path":"$.event.id"}}}} | | field /graph/nodes/0/source/input_mapping
        call, with a null mapping | {"type":"call","input_mapping":null} | {"kind":"on_call@1"} | |
        another type | {"type":"schedule","cron":"0 9 * * *","input_mapping":{"id":"$.event.id"}} | {"kind":"source","with":{"source":{"type":"schedule","cron":"0 9 * * *","input_mapping":{"id":"$.event.id"}}}} | | kind /graph/nodes/0/source/type
        what was stamped | {"type":"direct","_id":"start","id":"start","created_at":"2026-01-01","updated_at":"2026-01-02"} | {"kind":"on_start@1"} | |
        ids of another | {"type":"direct","_id":"begin","id":"other"} | {"kind":"on_start@1"} | dropped /graph/nodes/0/source/_id, dropped /graph/nodes/0/source/id |
        a field of a node beside it | {"type":"direct"},"label":"Begin","description":"Begins." | {"kind":"on_start@1","label":"Begin","description":"Begins."} | |
        no object | "direct" | {"kind":"source","with":{"source":"direct"}} | | kind /graph/nodes/0/source
    "#;
    hold(cases, &at, &json!({}), source, of_start);
}

/// A webhook's fields become what its row says of each.
///
/// Scenario: a `source` of `webhook` that states nothing; one that states its slug in capitals; its methods, one of them none of the three; its content type as JSON, as JSON with parameters, as a JSON of another name and as a text's; its mapping; and its own description, where the node states none and where it states one; and one that states nothing, in a document whose name has capitals.
///
/// Expected behavior:
/// - each has a slug in lower case, which is the workflow's name in lower case where the old one states none, and an `input_mapping`, which is empty where the old one states none;
/// - a method that is none of the three stays among them, left as a value;
/// - a content type that says JSON goes without a word, and another stands under its old name, left as a field;
/// - the mapping stands under `data`, its reads written as expressions;
/// - the description is the node's, and goes where the node states one, which is said.
#[test]
fn a_webhooks_fields_become_what_its_row_says() {
    let at = folder("webhooks");
    let plain = r#""slug":"refunds","input_mapping":{}"#;
    let cases = r#"
        nothing | {"type":"webhook"} | {"kind":"on_webhook@1","with":{PLAIN}} | |
        nulls | {"type":"webhook","slug":null,"allowed_methods":null,"auth":null,"content_type":null,"input_mapping":null,"description":null} | {"kind":"on_webhook@1","with":{PLAIN}} | |
        a slug | {"type":"webhook","slug":"Shop-Orders"} | {"kind":"on_webhook@1","with":{"slug":"shop-orders","input_mapping":{}}} | |
        methods | {"type":"webhook","allowed_methods":["POST","PUT"]} | {"kind":"on_webhook@1","with":{PLAIN,"methods":["POST","PUT"]}} | |
        another method | {"type":"webhook","allowed_methods":["POST","GET"]} | {"kind":"on_webhook@1","with":{PLAIN,"methods":["POST","GET"]}} | | value /graph/nodes/0/source/allowed_methods/1
        JSON | {"type":"webhook","content_type":"application/json"} | {"kind":"on_webhook@1","with":{PLAIN}} | |
        JSON, with its characters | {"type":"webhook","content_type":"Application/JSON; charset=utf-8"} | {"kind":"on_webhook@1","with":{PLAIN}} | |
        JSON, of a name of its own | {"type":"webhook","content_type":"application/orders+json"} | {"kind":"on_webhook@1","with":{PLAIN}} | |
        another content | {"type":"webhook","content_type":"text/csv"} | {"kind":"on_webhook@1","with":{PLAIN,"content_type":"text/csv"}} | | field /graph/nodes/0/source/content_type
        a mapping | {"type":"webhook","slug":"s","input_mapping":{"id":{"$path":"$.event.body.id"},"about":"$.subject.id","text":"Order {{ $.event.body.id }}"}} | {"kind":"on_webhook@1","with":{"slug":"s","input_mapping":{"data":{"id":{"$expr":"$.event.body.id"},"about":{"$expr":"$.subject.id"},"text":{"$expr":"\"Order \" & $.event.body.id"}}}}} | text_read /graph/nodes/0/source/input_mapping/about, template_joined /graph/nodes/0/source/input_mapping/text |
        a description | {"type":"webhook","description":"Takes orders."} | {"kind":"on_webhook@1","description":"Takes orders.","with":{PLAIN}} | |
        two descriptions | {"type":"webhook","description":"Takes orders."},"description":"Begins." | {"kind":"on_webhook@1","description":"Begins.","with":{PLAIN}} | dropped /graph/nodes/0/source/description |
        a field that no row names | {"type":"webhook","colour":"red"} | {"kind":"on_webhook@1","with":{PLAIN,"colour":"red"}} | | field /graph/nodes/0/source/colour
    "#
    .replace("PLAIN", plain);
    hold(&cases, &at, &json!({}), source, of_start);

    let named = |source_of: &str| source(source_of).replace("refunds", "Order-Refunds");
    let capitals = r#"
        nothing | {"type":"webhook"} | "order-refunds" | | value /name
    "#;
    hold(capitals, &at, &json!({}), named, |new| {
        new["nodes"][0]["with"]["slug"].clone()
    });
}

/// A webhook's proof becomes this format's where it names a secret, and is left where it asks for none or holds a credential as a text.
///
/// Scenario: a `source` of `webhook` whose `auth` is a bearer's and an hmac's, each naming its secret's key, the second with its six other fields; one that asks for no proof; one whose token is a text; and one with a field that no row names.
///
/// Expected behavior:
/// - each of the first two holds the secret's name under `secret`, the six under their own names;
/// - `none`, and the one whose token is a text, stand as they stood, each left as a value;
/// - the last is this format's, with the other field under its name, left as a field.
#[test]
fn a_webhooks_proof_is_written_where_it_names_a_secret() {
    let at = folder("proofs");
    let cases = r#"
        bearer | {"type":"bearer","token":{"key":"shop"}} | {"bearer":{"secret":"shop"}} | |
        hmac | {"type":"hmac","secret":{"key":"shop"},"algorithm":"sha256","header_name":"X-Sign","signature_format":"hex","signed_payload_format":"body","timestamp_header":"X-Time","timestamp_tolerance_seconds":300} | {"hmac":{"secret":"shop","algorithm":"sha256","header_name":"X-Sign","signature_format":"hex","signed_payload_format":"body","timestamp_header":"X-Time","timestamp_tolerance_seconds":300}} | |
        none | {"type":"none"} | {"type":"none"} | | value /graph/nodes/0/source/auth
        a text | {"type":"bearer","token":"words"} | {"type":"bearer","token":"words"} | | value /graph/nodes/0/source/auth
        a field that no row names | {"type":"bearer","token":{"key":"shop"},"colour":"red"} | {"bearer":{"secret":"shop","colour":"red"}} | | field /graph/nodes/0/source/auth/colour
    "#;
    let within = |auth: &str| source(&format!(r#"{{"type":"webhook","auth":{auth}}}"#));
    hold(cases, &at, &json!({}), within, |new| {
        new["nodes"][0]["with"]["auth"].clone()
    });
}
