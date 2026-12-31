// SPDX-License-Identifier: Apache-2.0
//! The rows of the table of values of converting §3: a read, an expression, a text that is nothing but a path, a template in each of the three places, and how a path is written here.

use serde_json::{Value, json};

use crate::aids::{hold, of_node};
use crate::shared::folder;

/// A value in a field that takes an expression becomes what its row says, at any depth.
///
/// Scenario: a document's `output` whose one key holds a read, an expression, a text that is nothing but a path, texts that are none, texts that open as a path does and hold a key with a space, a key with a quote between brackets, `[*]` and a key with parentheses, a template of texts and reads, of one read alone and of quotation marks and a line break, a `null`, a number, and lists and objects of these.
///
/// Expected behavior:
/// - each read and each path is an expression of the path, and an expression's text stands as it is;
/// - a text that is nothing but a path is said to be read, and a template to be joined, one read alone to an empty text, so that it gives a text too;
/// - a text that does not open as a path does, a `null` and a number stand as they are;
/// - a text that opens as a path does and is none, an object that holds `$path` and another key, and one whose `$path` is no path, stand, each left as a value.
#[test]
fn a_value_where_an_expression_stands_becomes_what_its_row_says() {
    let at = folder("values");
    let within = |value: &str| {
        format!(
            r#"{{"agent_spec_version":4,"name":"refunds","graph":{{"nodes":[],"edges":[],"output":{{"v":{value}}}}}}}"#
        )
    };
    let cases = r#"
        a read | {"$path":"$.input.data.id"} | {"$expr":"$.input.data.id"} | |
        an expression | {"$expr":"$.workflow.id & now"} | {"$expr":"$.workflow.id & now"} | |
        a text that is a path | "$.input.data.id" | {"$expr":"$.input.data.id"} | text_read /graph/output/v |
        a path in a sentence | "read $.input.data.id" | "read $.input.data.id" | |
        a text | "refund" | "refund" | |
        a key with a space | "$.input.data.First Name" | "$.input.data.First Name" | | value /graph/output/v
        a key with a quote | "$.input.data[\"id\"]" | "$.input.data[\"id\"]" | | value /graph/output/v
        every item | "$.input.data.rows[*].id" | "$.input.data.rows[*].id" | | value /graph/output/v
        a key with parentheses | "$.input.data.total(eur)" | "$.input.data.total(eur)" | | value /graph/output/v
        a template | "Order {{ $.input.data.id }}, {{ $.org_name }}" | {"$expr":"\"Order \" & $.input.data.id & \", \" & $.space"} | template_joined /graph/output/v |
        one read alone | "{{ $.input.data.id }}" | {"$expr":"\"\" & $.input.data.id"} | template_joined /graph/output/v |
        a read, then a text | "{{ $.input.data.id }}!" | {"$expr":"$.input.data.id & \"!\""} | template_joined /graph/output/v |
        marks to escape | "a \"b\"\n\\ {{ $.input.data.id }}" | {"$expr":"\"a \\\"b\\\"\\n\\\\ \" & $.input.data.id"} | template_joined /graph/output/v |
        null | null | null | |
        a number | 1.50 | 1.50 | |
        a list | [null,"$.input.data.id",{"a":{"$path":"$.input.data.id"}}] | [null,{"$expr":"$.input.data.id"},{"a":{"$expr":"$.input.data.id"}}] | text_read /graph/output/v/1 |
        a read with a key beside it | {"$path":"$.input.data.id","or":1} | {"$path":"$.input.data.id","or":1} | | value /graph/output/v
        a read of no path | {"$path":"id"} | {"$path":"id"} | | value /graph/output/v
    "#;
    hold(cases, &at, &json!({}), within, |new| {
        new["output"]["v"].clone()
    });
}

/// A template stays one, its paths written as this format writes them: without a word where its field takes a template, and said to be kept where converting does not know, or where the field takes a literal alone.
///
/// Scenario: a template in an approval's `title`, in a field of a node of a contributed kind, in the kind that `--kind` names, in a field that no row names of a wait, and in the name of an emit.
///
/// Expected behavior:
/// - each is the text as it stood, its slots' paths written for this format;
/// - nothing is said of the approval's, the template is said to be kept in the two whose fields are not known and in the emit's name;
/// - the wait's field is left as it stood, its path among it.
#[test]
fn a_template_stays_where_its_field_may_take_one() {
    let at = folder("templates");
    let cases = r#"
        an approval's title | {"node_id":"x","type":"human_approval","title":"{{ $.org_name }}"} | {"title":"{{ $.space }}"} | |
        a contributed kind | {"node_id":"x","type":"ctx_shop_tell","text":["{{ $.org_name }} {{$.steps.a-b.output}}"]} | {"text":["{{ $.space }} {{$.steps.`a-b`.output}}"]} | template_kept /graph/nodes/0/text/0 |
        a named kind | {"node_id":"x","type":"agent_task","text":"{{ $.org_name }}"} | {"text":"{{ $.space }}"} | template_kept /graph/nodes/0/text |
        an emit's name | {"node_id":"x","type":"emit","emit":"{{ $.org_name }}"} | {"name":"{{ $.space }}"} | template_kept /graph/nodes/0/emit |
        a field that is left | {"node_id":"x","type":"wait","text":"{{ $.org_name }}"} | {"text":"{{ $.org_name }}"} | | field /graph/nodes/0/text
    "#;
    let named = json!({"kind": ["agent_task=shop.greet@1"]});
    hold(cases, &at, &named, of_node, |new| {
        new["nodes"][0]["with"].clone()
    });
}

/// A text whose `{{` opens no slot is left as it stood, whatever its field takes, and one with a `}}` alone is the text that it is.
///
/// Scenario: an approval's `title`, a `map`'s `over` and a field of a contributed kind, which take a template, an expression and what converting does not know, each hold in turn a name between braces, a name with a text before it, nothing between braces, a path that is none, braces that nothing closes, a slot inside braces that hold more, a slot inside a third brace, and a `}}` with nothing before it.
///
/// Expected behavior:
/// - each of the first seven stands in each of the three fields, and is left as a value;
/// - the last stands in each, and nothing is said of it.
#[test]
fn braces_that_open_no_slot_leave_the_text_in_every_field() {
    let at = folder("braces");
    let texts = [
        "{{ name }}",
        "Approve {{ input.data.name }}",
        "{{}}",
        "{{ $.input.data..id }}",
        "{{ $.input.data.id",
        "{{ by {{ $.input.data.id }} }}",
        "{{{ $.input.data.id }}}",
        "closed }}",
    ];
    for (kind, field) in [
        ("human_approval", "title"),
        ("map", "over"),
        ("ctx_shop_tell", "text"),
    ] {
        for text in texts {
            let left = if text.contains("{{") {
                format!("value /graph/nodes/0/{field}")
            } else {
                String::new()
            };
            let old = format!(r#"{{"node_id":"x","type":"{kind}","{field}":"{text}"}}"#);
            let case = format!(r#"{kind}: {text} | {old} | {{"{field}":"{text}"}} | | {left}"#);
            hold(&case, &at, &json!({}), of_node, |new| {
                new["nodes"][0]["with"].clone()
            });
        }
    }
}

/// A path is written as this format writes one: a key that is no plain name between backticks, an index between brackets, and each source under its name here.
///
/// Scenario: a read of a path with a hyphen in a key; of a node whose id is digits; of indexes after a point, from the start and from the end; of an index between brackets; of each of the old format's sources; and of the two keys that have no source here.
///
/// Expected behavior:
/// - each key and each index is written in this format's way, and an index that stood between brackets is said to read;
/// - the run's id, its document, its start and its depth, the organisation's name, and the time, are read from `run` and `space`;
/// - a path of a source that has no name here keeps it.
#[test]
fn a_path_is_written_as_this_format_writes_one() {
    let at = folder("paths");
    let within = |path: &str| {
        format!(
            r#"{{"agent_spec_version":4,"name":"refunds","graph":{{"nodes":[],"edges":[],"output":{{"v":{{"$path":{path}}}}}}}}}"#
        )
    };
    let cases = r#"
        a node's id | "$.steps.fetch-order.output" | "$.steps.`fetch-order`.output" | |
        a node's id of digits | "$.steps.2.output" | "$.steps.`2`.output" | |
        a key that opens with a digit | "$.input.data.2nd" | "$.input.data.`2nd`" | |
        an index | "$.input.data.rows.0.id" | "$.input.data.rows[0].id" | |
        an index from the end | "$.input.data.rows.-1" | "$.input.data.rows[-1]" | |
        an index between brackets | "$.input.data.rows[0].id" | "$.input.data.rows[0].id" | index_reads /graph/output/v/$path |
        the run's id | "$.workflow.id" | "$.run.id" | |
        its document | "$.workflow.spec_id" | "$.run.revision" | |
        its start | "$.workflow.started_at" | "$.run.started_at" | |
        its depth | "$.workflow.call_depth" | "$.run.depth" | |
        the organisation | "$.org_name" | "$.space" | |
        the time | "$.now" | "$.run.started_at" | |
        the time as a text | "$.now_iso" | "$.run.started_at" | |
        a secret | "$.secrets.shop" | "$.secrets.shop" | |
        the subject | "$.subject.id" | "$.subject.id" | |
    "#;
    hold(cases, &at, &json!({}), within, |new| {
        let Value::Object(value) = &new["output"]["v"] else {
            panic!("{new} holds no expression");
        };
        value["$expr"].clone()
    });
}
