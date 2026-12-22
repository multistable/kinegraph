// SPDX-License-Identifier: Apache-2.0
//! The keys that the machine makes, against machine §4: each the canonical form of the list of its parts, a key or a tag among the parts standing as the list of its own.

use std::num::NonZeroU32;

use graphs::Name;
use kinegraph_machine::{attempt_key, finish_key, job_key, root_tag, timer_key, token_id};
use runs::{RunId, Tag, TimerName};

/// Returns the run's id `id`.
fn run(id: &str) -> RunId {
    RunId(id.to_owned())
}

/// Returns the node's id `id`.
fn node(id: &str) -> Name {
    Name(id.to_owned())
}

/// Each key is written as the list of its parts, as machine §4's table gives them, each part that is a key or a tag as the list of its own parts.
///
/// Scenario: in the run `r1`, the keys are made of the root tag, of the job of the node `restock` under the root tag and under a tag that is not the root's, of that job's second attempt, and of the run's end; and the ids of the tokens that `restock` emits on `main` under each of the two tags.
///
/// Expected behavior:
/// - the root tag is `[]`;
/// - the job under the root tag is `["r1",["restock",[]]]`: the page's own example is the key of a called run, and a job's key of the same parts is the same text;
/// - the job under the other tag is `["r1",["restock",["fan","each",3]]]`, the tag standing as its list;
/// - the second attempt is `[["r1",["restock",[]]],2]`, the job's key standing as its list;
/// - the run's end is `["r1","finish"]`;
/// - the token under the root tag is `[["restock",[]],"main"]`, its firing's key standing as its list, and the one under the other tag `[["restock",["fan","each",3]],"main"]`.
#[test]
fn each_key_is_written_as_the_list_of_its_parts() {
    let job = job_key(&run("r1"), &node("restock"), &root_tag());
    let other = Tag(r#"["fan","each",3]"#.to_owned());
    let second = NonZeroU32::new(2).map(|number| attempt_key(&job, number));
    assert_eq!(root_tag().0, "[]");
    assert_eq!(job.0, r#"["r1",["restock",[]]]"#);
    assert_eq!(
        job_key(&run("r1"), &node("restock"), &other).0,
        r#"["r1",["restock",["fan","each",3]]]"#
    );
    assert_eq!(
        second.map(|key| key.0),
        Some(r#"[["r1",["restock",[]]],2]"#.to_owned())
    );
    assert_eq!(finish_key(&run("r1")).0, r#"["r1","finish"]"#);
    assert_eq!(
        token_id(&node("restock"), &root_tag(), &node("main")).0,
        r#"[["restock",[]],"main"]"#
    );
    assert_eq!(
        token_id(&node("restock"), &other, &node("main")).0,
        r#"[["restock",["fan","each",3]],"main"]"#
    );
}

/// A run's id of any characters is written in its canonical form wherever it stands in a key.
///
/// Scenario: the run's id is `a"b\c`, then U+0001, then U+1F600, and the keys of the job of `restock` under the root tag, of its first attempt, and of the run's end are made.
///
/// Expected behavior:
/// - the quote and the backslash are escaped, U+0001 is written `\u0001`, and U+1F600 as it is, in each of the three keys.
#[test]
fn a_run_s_id_of_any_characters_is_written_in_its_canonical_form() {
    let id = run("a\"b\\c\u{1}\u{1f600}");
    let written = "\"a\\\"b\\\\c\\u0001\u{1f600}\"";
    let job = job_key(&id, &node("restock"), &root_tag());
    let first = NonZeroU32::new(1).map(|number| attempt_key(&job, number).0);
    assert_eq!(job.0, format!(r#"[{written},["restock",[]]]"#));
    assert_eq!(first, Some(format!(r#"[[{written},["restock",[]]],1]"#)));
    assert_eq!(finish_key(&id).0, format!(r#"[{written},"finish"]"#));
}

/// A timer's key is the run's id, the firing, the timer's name and its number, in that order, the firing standing as the list of its node and its tag; the name is the one that a state writes.
///
/// Scenario: in the run `r1`, the keys of the first and of the second wait timer of the firing of `hold` under the root tag are made, and of the first under a tag that is not the root's; and the name `wait` is written as a state writes it.
///
/// Expected behavior:
/// - the first is `["r1",["hold",[]],"wait",1]`, the second ends in `2`, and the third holds the tag as the list of its parts;
/// - the name in the key is the text that a state writes for the timer's name.
#[test]
fn a_timer_s_key_is_the_canonical_form_of_its_parts() {
    let first = timer_key(
        &run("r1"),
        &node("hold"),
        &root_tag(),
        TimerName::Wait,
        NonZeroU32::MIN,
    );
    assert_eq!(first.0, r#"["r1",["hold",[]],"wait",1]"#);
    let second = timer_key(
        &run("r1"),
        &node("hold"),
        &root_tag(),
        TimerName::Wait,
        NonZeroU32::new(2).unwrap(),
    );
    assert_eq!(second.0, r#"["r1",["hold",[]],"wait",2]"#);
    let tag = Tag(r#"["m","items",3]"#.to_owned());
    let under = timer_key(
        &run("r1"),
        &node("hold"),
        &tag,
        TimerName::Wait,
        NonZeroU32::MIN,
    );
    assert_eq!(under.0, r#"["r1",["hold",["m","items",3]],"wait",1]"#);
    assert_eq!(
        serde_json::to_value(TimerName::Wait).unwrap(),
        serde_json::json!("wait")
    );
}
