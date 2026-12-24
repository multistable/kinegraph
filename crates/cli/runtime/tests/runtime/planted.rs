// SPDX-License-Identifier: Apache-2.0
//! A tree planted for the tests, and how they read words against it.
//!
//! It holds a leaf of each form that the reader tells apart, in four groups: `serve`, whose options take one value each, and `migrate`, a second leaf of one word; `describe`, whose one positional argument takes every word left; under the first word `runs`, which is no leaf's path and has a sentence of its own, `runs start`, which needs a positional argument and takes a switch and a list, and `runs find`; and `check`, whose template writes a switch before its positional argument.

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::num::NonZeroU32;
use std::sync::LazyLock;

use kinegraph_cli_runtime::{Asked, Invocation, Misread, Tree, read};
use output::{Asks, Effect, EventName, Lasting, Leaf, LeafDescription, ResultSchema, Version};
use serde_json::{Map, Value, json};

/// Returns the leaf of `path`, with `template`, `parameters` and `examples`, that finishes.
pub(crate) fn leaf(
    path: &str,
    template: &str,
    parameters: &Value,
    examples: &[&str],
) -> LeafDescription {
    let parameters: Map<String, Value> = parameters.as_object().cloned().unwrap();
    LeafDescription::new(Leaf {
        path: path.to_owned(),
        description: format!("Do what `{path}` does."),
        template: template.to_owned(),
        parameters,
        examples: examples
            .iter()
            .map(|example| (*example).to_owned())
            .collect(),
        effect: Effect::Read,
        untrusted: false,
        asks: Asks::NoServer,
        lasting: Lasting::Finishes {
            result: ResultSchema::of::<Version>(),
            timeout_seconds: NonZeroU32::new(10).unwrap(),
        },
        errors: Vec::new(),
    })
    .unwrap()
}

/// Returns the planted tree.
fn tree() -> Tree {
    let strings = |names: &[&str]| {
        let members: Map<String, Value> = (names.iter())
            .map(|name| ((*name).to_owned(), json!({"type": "string"})))
            .collect();
        json!({"type": "object", "properties": members})
    };
    let mut serve = leaf(
        "serve",
        "kinegraph serve [--config <file>] [--listen <listen>]",
        &strings(&["config", "listen"]),
        &["kinegraph serve --listen 127.0.0.1:5463"],
    )
    .leaf()
    .clone();
    serve.lasting = Lasting::Stays {
        events: BTreeSet::from([EventName::Ready, EventName::End]),
    };
    let start = json!({"type": "object", "required": ["workflow"], "properties": {
        "workflow": {"type": "string"},
        "label": {"type": "array", "items": {"type": "string"}},
        "wait": {"type": "boolean"},
        "started_from": {"type": "string"},
    }});
    let serving = vec![
        LeafDescription::new(serve).unwrap(),
        leaf(
            "migrate",
            "kinegraph migrate [--config <file>]",
            &strings(&["config"]),
            &[],
        ),
    ];
    let describing = vec![leaf(
        "describe",
        "kinegraph describe [<name>...]",
        &strings(&["name"]),
        &["kinegraph describe serve"],
    )];
    let running = vec![
        leaf(
            "runs start",
            "kinegraph runs start <workflow> [--label <label>] [--wait] [--started-from <instant>]",
            &start,
            &["kinegraph runs start refunds --wait"],
        ),
        leaf(
            "runs find",
            "kinegraph runs find [--workflow <workflow>]",
            &strings(&["workflow"]),
            &[],
        ),
    ];
    let checking = vec![leaf(
        "check",
        "kinegraph check [--strict] <document>",
        &json!({"type": "object", "required": ["document"], "properties": {
            "strict": {"type": "boolean"},
            "document": {"type": "string"},
        }}),
        &[],
    )];
    Tree::new(
        vec![serving, describing, running, checking],
        &[(RUNS.0, RUNS.1)],
    )
    .unwrap()
}

/// The first word `runs`, which is no leaf's path, and its sentence in the tree.
pub(crate) const RUNS: (&str, &str) = ("runs", "Start runs, and find them.");

/// The planted tree, made once.
pub(crate) static TREE: LazyLock<Tree> = LazyLock::new(tree);

/// Returns what the words of `line`, parted by spaces, ask of the planted tree.
pub(crate) fn words(line: &str) -> Result<Invocation<'static>, Misread> {
    let words: Vec<OsString> = line.split_whitespace().map(OsString::from).collect();
    read_os(&words)
}

/// Returns what `words` ask of the planted tree.
pub(crate) fn read_os(words: &[OsString]) -> Result<Invocation<'static>, Misread> {
    read(&TREE, words)
}

/// Returns why the words of `line` are refused, as its reason's name and its details.
pub(crate) fn refused(line: &str) -> (String, Value) {
    let misread = words(line).expect_err(line);
    let refusal = misread.refusal();
    (
        refusal.reason().name().to_owned(),
        Value::Object(refusal.details()),
    )
}

/// Returns the refusal that the words of `line` are held for until `--help` is answered: that of a leaf's arguments, or of words that name no leaf.
pub(crate) fn held(line: &str) -> Misread {
    let invocation = words(line).unwrap();
    let (Asked::Run {
        leaf: _,
        args: Err(misread),
    }
    | Asked::Refused(misread)) = invocation.asked()
    else {
        panic!("{line} is held for no refusal: {:?}", invocation.asked());
    };
    misread.clone()
}

/// Returns the commands of the next actions of the refusal of `line`.
pub(crate) fn next(line: &str) -> Vec<String> {
    let misread = words(line).expect_err(line);
    (misread.next_actions().iter())
        .map(|action| action.command.clone())
        .collect()
}
