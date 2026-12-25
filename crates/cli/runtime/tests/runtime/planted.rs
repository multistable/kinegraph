// SPDX-License-Identifier: Apache-2.0
//! A tree planted for the tests, the names planted over it, and how the tests read words against it.
//!
//! It holds a leaf of each form that the reader tells apart, in four groups: `serve`, whose options take one value each, and `migrate`, a second leaf of one word; `describe`, whose one positional argument takes every word left; under the first word `runs`, which is no leaf's path and has a sentence of its own, `runs start`, which needs a positional argument and takes a switch and a list, and `runs find`; and `check`, whose template writes a switch before its positional argument.
//!
//! Its names are its paths, the events that `serve` writes, `ready` and `end`, and the four lists of [`lists`]: the reasons `unknown_leaf`, of the program's own, and `not_found`, of the API's; the rule `not_json`; the settings `mode` and `listen`, which the planted settings page describes, and `held`, which it does not; and the words of the planted pages, which [`PAGES`] gives out of the order of their file names.

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::num::NonZeroU32;
use std::sync::LazyLock;

use graphs::Rule;
use kinegraph_cli_runtime::{Asked, Invocation, Lists, Misread, Names, Tree, read};
use output::{
    Asks, Effect, EventName, Lasting, Leaf, LeafDescription, ProgramReason, ProgramReasonItem,
    Reason, ReasonItem, ReasonSense, ResultSchema, RuleItem, Version,
};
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

/// A page of words: a Words table whose rows name `check` with what follows its comma, `type` and `fit` in one cell, `unknown` in code marks, `command line` in two words, `not_jsoa`, `ready`, an event's name too, and `store's version`, whose apostrophe a shell reads; and a `Not said` table, which gives none.
const WORDS: &str = "# B\n\n## 4. Words\n\n| Word | Meaning |\n|---|---|\n| **check**, of `doctor` | one thing that `doctor` looks at |\n| **type**, **fit** | what a value is, and whether it is one |\n| **`unknown`** | a word that no list holds |\n| **command line** | the program |\n| **not_jsoa** | a word one letter from a rule |\n| **ready** | able to take a call |\n| **store's version** | the version that a store is at |\n\n| Not said | Said |\n|---|---|\n| **check**, of a document | judge |\n";

/// A context page's Language: a `Defined on` table, whose rows point and give none, and a row that defines `check` there.
const LANGUAGE: &str = "# A\n\n## Language\n\n| Word | Defined on |\n|---|---|\n| **answer** | [runs](runs.md) |\n\n| Word | Meaning |\n|---|---|\n| **check** | what turns a document into a checked graph |\n\n## 1. Else\n\n| Word | Meaning |\n|---|---|\n| **elsewhere** | a row of no table of words |\n";

/// Contexts §3: `answer` of runs, which gives a sense, and of runs again, whose meaning opens *not said*; `check` of the tools' hub alone, which gives none, and of the repository's hub and a page, which gives its sense.
const CONTEXTS: &str = "# Contexts\n\n## 3. Where a word changes its meaning\n\n| Word | Part | What it means there |\n|---|---|---|\n| answer | runs | what a person gives an approval |\n| answer | runs | not said of what an attempt gives back |\n| check | the tools, in [`tools/AGENTS.md`](../../tools/AGENTS.md) | a command that a change owes |\n| check | the repository, in [`AGENTS.md`](../../AGENTS.md), and the [command line](cli.md) page | the plain sense |\n";

/// Settings §2, which describes `mode`, whose `Default` cell is empty, and `listen`, and its Words, whose one table says what is not said.
const SETTINGS: &str = "# Settings\n\n## 2. The settings\n\n| Setting | Takes | Default | What it says |\n|---|---|---|---|\n| `mode` | a mode | | How the server runs |\n| `listen` | an address | `[::1]:1` | Where the server listens |\n\n## 3. Words\n\n| Not said | Said |\n|---|---|\n| **config** | settings |\n";

/// The planted pages, out of the order of their file names.
pub(crate) const PAGES: [(&str, &str); 4] = [
    ("b.md", WORDS),
    ("a.md", LANGUAGE),
    ("contexts.md", CONTEXTS),
    ("settings.md", SETTINGS),
];

/// Returns the planted lists, over `pages`.
pub(crate) fn lists<'p>(pages: &'p [(&'p str, &'p str)]) -> Lists<'p> {
    Lists {
        reasons: vec![
            (
                ProgramReason::UnknownLeaf.name(),
                ReasonSense::Program(ProgramReasonItem::from(ProgramReason::UnknownLeaf)),
            ),
            (
                Reason::NotFound.name(),
                ReasonSense::Server(ReasonItem::from(Reason::NotFound)),
            ),
        ],
        rules: vec![(Rule::NotJson.name(), RuleItem::from(Rule::NotJson))],
        settings: vec!["mode", "listen", "held"],
        pages,
    }
}

/// The names planted over the planted tree, made once.
pub(crate) static NAMES: LazyLock<Names<'static>> =
    LazyLock::new(|| Names::new(&TREE, lists(&PAGES)));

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
