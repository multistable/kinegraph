// SPDX-License-Identifier: Apache-2.0
//! What the built program answers from its tree and its names, each as one line on standard output with nothing on standard error: `describe`, `--help`, the listing, `--version`, and the refusals of its words (command line §1, §5, §7).

use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::process::{Command, Output};

use serde_json::{Value, json};

use crate::run;

/// The committed schema of the line.
const LINE: &str = include_str!("../../../../../contracts/schemas/line.v1.json");

/// The committed schema of the program's description, which the server answers at `GET /v1/describe`.
const PROGRAM: &str = include_str!("../../../../../contracts/schemas/describe.v1.json");

/// Returns whether `value` passes the committed schema `schema`.
fn passes(schema: &str, value: &Value) -> bool {
    let schema: Value = serde_json::from_str(schema).unwrap();
    jsonschema::validator_for(&schema).unwrap().is_valid(value)
}

/// Returns the one line that `ran` printed, read as JSON, and its exit, once its standard output is found to be one line that passes the line's schema and its standard error to be empty.
fn line_of(ran: &Output) -> (Value, Option<i32>) {
    let printed = String::from_utf8(ran.stdout.clone()).unwrap();
    assert_eq!(printed.matches('\n').count(), 1, "{printed}");
    assert!(printed.ends_with('\n'), "{printed}");
    assert_eq!(String::from_utf8(ran.stderr.clone()).unwrap(), "");
    let line: Value = serde_json::from_str(&printed).unwrap();
    assert!(passes(LINE, &line), "{printed}");
    (line, ran.status.code())
}

/// Returns the line that the program prints for `words`, and its exit.
fn line(words: &[&str]) -> (Value, Option<i32>) {
    line_of(&run(words).unwrap())
}

/// Returns the commands of the next actions of `line`.
fn commands(line: &Value) -> Vec<&str> {
    (line["next_actions"].as_array().unwrap().iter())
        .map(|action| action["command"].as_str().unwrap())
        .collect()
}

/// Each example of a leaf that asks a server names the server, the development one, beside its space, so that an example taken as it is written, in a description or as a next action, asks that server and no other.
///
/// Scenario: each example of each leaf of runs is read from its description; then `runs start refunds --event [1]` is run, which its words refuse.
///
/// Expected behavior:
/// - each of the eight examples holds `--server http://127.0.0.1:5463` and `--space`;
/// - the refusal's first next action is the leaf's first example, whose description says that it asks the server in development.
#[test]
fn each_example_of_a_leaf_that_asks_a_server_names_the_server() {
    let examples: Vec<String> = (cli_runs::Leaf::ALL.into_iter())
        .flat_map(|leaf| leaf.description().unwrap().leaf().examples.clone())
        .collect();
    let (refused, _) = line(&["runs", "start", "refunds", "--event", "[1]"]);

    assert_eq!(examples.len(), 8);
    for example in &examples {
        assert!(
            example.contains(" --server http://127.0.0.1:5463 "),
            "{example}"
        );
        assert!(example.contains(" --space "), "{example}");
    }
    let first = &refused["next_actions"][0];
    assert_eq!(first["command"], json!(examples[0]));
    assert_eq!(
        first["description"],
        "Run the first example of `runs start`, which asks the server in development."
    );
}

/// `describe` prints its line, whose result holds the program's name, its version, its licence and its contexts under `program`, as the server answers them.
///
/// Scenario: the program is run with the word `describe`.
///
/// Expected behavior:
/// - it prints one line that passes the line's schema, and nothing on standard error, and exits 0;
/// - its `command` is `kinegraph describe`, and its `args` `{}`;
/// - its `program` is exactly the four fields, in their order, and passes the committed schema of the description;
/// - its next actions describe `check`, `test`, `kinds lock`, `kinds list`, `kinds show`, `runs start`, `runs read`, `runs wait`, `releases plan`, `releases deploy`, `releases deployment`, `serve`, `migrate` and `describe`, in the order of the tree.
#[test]
fn describe_prints_its_line_with_the_programs_description() {
    let (line, exit) = line(&["describe"]);

    assert_eq!(exit, Some(0));
    assert_eq!(
        (&line["command"], &line["args"]),
        (&json!("kinegraph describe"), &json!({}))
    );
    let program = &line["result"]["program"];
    assert_eq!(
        serde_json::to_string(program).unwrap(),
        concat!(
            r#"{"name":"kinegraph","version":""#,
            env!("CARGO_PKG_VERSION"),
            r#"","licence":""#,
            env!("CARGO_PKG_LICENSE"),
            r#"","contexts":["intake","rehearsals","runs","releases","graphs","access"]}"#,
        )
    );
    assert!(passes(PROGRAM, program));
    assert_eq!(
        commands(&line),
        [
            "kinegraph describe check",
            "kinegraph describe test",
            "kinegraph describe kinds lock",
            "kinegraph describe kinds list",
            "kinegraph describe kinds show",
            "kinegraph describe runs start",
            "kinegraph describe runs read",
            "kinegraph describe runs wait",
            "kinegraph describe releases plan",
            "kinegraph describe releases deploy",
            "kinegraph describe releases deployment",
            "kinegraph describe serve",
            "kinegraph describe migrate",
            "kinegraph describe describe"
        ]
    );
}

/// What `describe` gives of each leaf of an author in a folder that judges, `check` and `test`: its path, how it lasts and what it gives, its examples and its reasons, in their order.
fn authoring() -> [(&'static str, Value, Value, Vec<&'static str>); 2] {
    [
        (
            "check",
            json!({"effect": "read", "server": false, "stays": false, "timeout_seconds": 60, "result": "results.v1.json#/$defs/Checked"}),
            json!([
                "kinegraph check",
                "kinegraph check refunds",
                "kinegraph check refunds/refunds.workflow.json"
            ]),
            vec![
                "unknown_option",
                "invalid_argument",
                "no_file",
                "read_refused",
                "file_unreadable",
                "document_refused",
            ],
        ),
        (
            "test",
            json!({"effect": "read", "server": false, "stays": false, "timeout_seconds": 60, "result": "results.v1.json#/$defs/Tested"}),
            json!([
                "kinegraph test",
                "kinegraph test refunds",
                "kinegraph test refunds/refunds.scenario.json"
            ]),
            vec![
                "unknown_option",
                "invalid_argument",
                "no_file",
                "read_refused",
                "file_unreadable",
                "scenario_refused",
                "not_passed",
            ],
        ),
    ]
}

/// What `describe` gives of each leaf of `kinds`, `kinds lock`, `kinds list` and `kinds show`, as `authoring` gives it of the leaves that judge.
fn kinds() -> [(&'static str, Value, Value, Vec<&'static str>); 3] {
    [
        (
            "kinds lock",
            json!({"effect": "write", "server": false, "stays": false, "timeout_seconds": 600, "result": "results.v1.json#/$defs/LockedKinds"}),
            json!([
                "kinegraph kinds lock",
                "kinegraph kinds lock refunds",
                "kinegraph kinds lock refunds --check"
            ]),
            vec![
                "unknown_option",
                "invalid_argument",
                "no_file",
                "read_refused",
                "file_unreadable",
                "project_refused",
                "manifests_not_given",
                "leaf_timed_out",
                "lock_stale",
                "write_refused",
            ],
        ),
        (
            "kinds list",
            json!({"effect": "read", "server": false, "stays": false, "timeout_seconds": 60, "result": "results.v1.json#/$defs/ListedKinds"}),
            json!([
                "kinegraph kinds list",
                "kinegraph kinds list refunds --limit 10",
                "kinegraph kinds list refunds --after shop.refund@1"
            ]),
            vec![
                "unknown_option",
                "invalid_argument",
                "no_file",
                "read_refused",
                "file_unreadable",
                "document_refused",
            ],
        ),
        (
            "kinds show",
            json!({"effect": "read", "server": false, "stays": false, "timeout_seconds": 60, "result": "results.v1.json#/$defs/ShownKind"}),
            json!([
                "kinegraph kinds show shop.refund@1",
                "kinegraph kinds show shop.refund@1 refunds",
                "kinegraph kinds show shop.refund@1 refunds --out manifest.json"
            ]),
            vec![
                "unknown_option",
                "invalid_argument",
                "no_file",
                "read_refused",
                "file_unreadable",
                "document_refused",
                "no_kind",
                "write_refused",
            ],
        ),
    ]
}

/// `describe <path>` and `<path> --help` print the description of the leaf, and `--help` alone the program's, each as `describe` prints it, with what each leaf does, how it lasts, its examples and the reasons that it may be refused for.
///
/// Scenario: the program is run with `describe check`, `check --help`, `describe test`, `test --help`, `describe` and `--help` of each leaf of `kinds`, `describe serve`, `serve --help`, `describe migrate`, `migrate --help`, `describe describe` and `describe --help`; then with `--help` alone.
///
/// Expected behavior:
/// - each line's `command` is `kinegraph describe`, its `args` the path as `name`, its result the leaf under `leaf`, the same for the two words of a leaf, and its next action describes the program; each exits 0;
/// - `check` reads, asks no server, finishes within 60 seconds, and states `results.v1.json#/$defs/Checked` as its result; `test` the same, with `results.v1.json#/$defs/Tested`; `kinds lock` writes, finishes within 600 seconds, and states `LockedKinds`; `kinds list` and `kinds show` read within 60, stating `ListedKinds` and `ShownKind`; `serve` writes, stays, and writes `ready`, `heartbeat` and `end`; `migrate` writes, and finishes within 300 seconds; `describe` reads, and finishes within 10;
/// - `check`'s examples are `kinegraph check`, of a folder and of a file, and `test`'s the same of `test`; each leaf of `kinds`' of the folder in which the program was started, of a folder, and with an option; `serve`'s are `kinegraph serve`, `migrate`'s one that names a settings file, and `describe`'s the program's description, a leaf's and a reason's senses;
/// - `check`'s reasons are those of its words, of its files and `document_refused`; `test`'s those of its words, of its files, `scenario_refused` and `not_passed`; `kinds lock`'s those of its words, of its files, `project_refused`, `manifests_not_given`, `leaf_timed_out`, `lock_stale` and `write_refused`; `kinds list`'s those of its words, of its files and `document_refused`; `kinds show`'s the same, then `no_kind` and `write_refused`; `serve`'s are those of its words, its settings, its store, its address and its runner; `migrate`'s the same but its address and its runner; `describe`'s those of its words and of a name of none of the six kinds; each in that order;
/// - `--help` alone prints the line that `describe` prints.
#[test]
fn a_leafs_path_is_described_and_help_is_answered_as_describe_is() {
    const STARTING: [&str; 8] = [
        "unknown_option",
        "invalid_argument",
        "settings_refused",
        "no_file",
        "read_refused",
        "file_unreadable",
        "store_refused",
        "store_unreachable",
    ];
    let serving: Vec<&str> = (STARTING.into_iter())
        .chain(["listen_refused", "runner_refused"])
        .collect();
    for (path, lasting, examples, errors) in authoring().into_iter().chain(kinds()).chain([
        (
            "serve",
            json!({"effect": "write", "stays": true, "events": ["ready", "heartbeat", "end"]}),
            json!(["kinegraph serve"]),
            serving,
        ),
        (
            "migrate",
            json!({"effect": "write", "stays": false, "timeout_seconds": 300}),
            json!(["kinegraph migrate --config settings.toml"]),
            STARTING.to_vec(),
        ),
        (
            "describe",
            json!({"effect": "read", "stays": false, "timeout_seconds": 10}),
            json!([
                "kinegraph describe",
                "kinegraph describe serve",
                "kinegraph describe not_found"
            ]),
            vec!["unknown_option", "invalid_argument", "unknown_leaf"],
        ),
    ]) {
        let (described, exit) = line(&["describe", path]);
        let words: Vec<&str> = path.split(' ').chain(["--help"]).collect();
        let (helped, helped_exit) = line(&words);

        assert_eq!((exit, helped_exit), (Some(0), Some(0)), "{path}");
        assert_eq!(described, helped, "{path}");
        assert_eq!(described["command"], "kinegraph describe", "{path}");
        assert_eq!(described["args"], json!({"name": path}), "{path}");
        let leaf = &described["result"]["leaf"];
        assert_eq!(leaf["path"], path);
        for (field, value) in lasting.as_object().unwrap() {
            assert_eq!(&leaf[field], value, "{path} {field}");
        }
        assert_eq!(leaf["examples"], examples, "{path}");
        let reasons: Vec<&str> = (leaf["errors"].as_array().unwrap().iter())
            .map(|error| error["reason"].as_str().unwrap())
            .collect();
        assert_eq!(reasons, errors, "{path}");
        assert_eq!(commands(&described), ["kinegraph describe"], "{path}");
    }
    assert_eq!(line(&["--help"]), line(&["describe"]));
}

/// A name of another kind than a leaf's is answered with its senses alone, read from the program's own lists and from the pages of the specification that it holds, and a name of none of the six kinds is refused.
///
/// Scenario: the program is run with `describe not_found`, a reason of the API's; with `describe result`, a word of three rows of contexts §3 and one of the runs page; with `describe space`, a word of the access page; and with `describe usage`, which is an exit's class and a name of none of the six kinds.
///
/// Expected behavior:
/// - each of the first three exits 0, its `command` is `kinegraph describe`, its `args` the name, its result `senses` alone, and its next action describes the program;
/// - `not_found`'s one sense is a reason's, with its `status`, 404;
/// - `result`'s four senses are each a word's, those of contexts §3 first, in the order of the page, each with its part, then the runs page's, with none;
/// - `space`'s one sense is the access page's word;
/// - `usage` is refused as `describe`'s `unknown_leaf` of the name, whose fix says that the next actions name the nearest, of any kind, and exits 2.
#[test]
fn a_name_of_another_kind_is_answered_with_its_senses() {
    let senses = |name: &str| {
        let (line, exit) = line(&["describe", name]);
        assert_eq!(exit, Some(0), "{name}");
        assert_eq!(
            (&line["command"], &line["args"]),
            (&json!("kinegraph describe"), &json!({"name": name})),
        );
        let result = line["result"].as_object().unwrap();
        assert_eq!(result.keys().collect::<Vec<_>>(), ["senses"], "{name}");
        assert_eq!(commands(&line), ["kinegraph describe"], "{name}");
        result["senses"].as_array().unwrap().clone()
    };

    let reason = senses("not_found");
    assert_eq!(reason.len(), 1);
    assert_eq!(reason[0]["reason"]["reason"], "not_found");
    assert_eq!(reason[0]["reason"]["status"], 404);
    let result = senses("result");
    let pages: Vec<(&str, bool)> = (result.iter())
        .map(|sense| {
            let word = &sense["word"];
            (word["page"].as_str().unwrap(), word.get("part").is_some())
        })
        .collect();
    assert_eq!(
        pages,
        [
            ("contexts.md", true),
            ("contexts.md", true),
            ("contexts.md", true),
            ("runs.md", false)
        ]
    );
    let space = senses("space");
    assert_eq!(space.len(), 1);
    assert_eq!(space[0]["word"]["page"], "access.md");
    let (refused, exit) = line(&["describe", "usage"]);
    assert_eq!(exit, Some(2));
    assert_eq!(refused["error"]["reason"], "unknown_leaf");
    assert_eq!(refused["args"], json!({"name": "usage"}));
    assert_eq!(
        refused["fix"],
        "Name a leaf of the tree, or give describe a name that a line can hold: the next actions name the nearest and list every leaf."
    );
}

/// The bare program lists its first words, in the groups of command line §8, each with its leaf's description, and so it does given `--verbose` alone.
///
/// Scenario: the program is run with no word, then with `--verbose` alone.
///
/// Expected behavior:
/// - each line's `command` is `kinegraph`, its `args` `{}`, and it exits 0;
/// - its result holds four groups: `check`, `test` and `kinds`, of an author in a folder, `kinds` with the description of its first word; `runs` and `releases`, of whoever asks a server, each with the description of its first word; `serve` and `migrate`, of whoever runs a server; then `describe`; each leaf with the description that `describe <path>` gives it;
/// - its next actions describe `check`, the first item, then the program;
/// - the two lines are the same.
#[test]
fn the_bare_program_lists_its_first_words_in_their_groups() {
    let (listed, exit) = line(&[]);

    assert_eq!(exit, Some(0));
    assert_eq!(
        (&listed["command"], &listed["args"]),
        (&json!("kinegraph"), &json!({}))
    );
    let word = |path: &str| {
        let (described, _) = line(&["describe", path]);
        json!({"word": path, "description": described["result"]["leaf"]["description"]})
    };
    assert_eq!(
        listed["result"],
        json!({"groups": [
            {"first_words": [
                word("check"),
                word("test"),
                {"word": "kinds", "description": "Write a project's lock file, and read the manifests that a folder's documents are checked against."}
            ]},
            {"first_words": [
                {"word": "runs", "description": "Start the runs of a space, and read their records."},
                {"word": "releases", "description": "Plan, make and read the deployments of a space."},
            ]},
            {"first_words": [word("serve"), word("migrate")]},
            {"first_words": [word("describe")]},
        ]})
    );
    assert_eq!(
        commands(&listed),
        ["kinegraph describe check", "kinegraph describe"]
    );
    assert_eq!(line(&["--verbose"]), (listed, exit));
}

/// `--version` prints the program's version, with the next action that describes the program.
///
/// Scenario: the program is run with `--version`.
///
/// Expected behavior:
/// - its line's `command` is `kinegraph`, its `args` `{}`, its result the program's version, and its next action describes the program; it exits 0.
#[test]
fn the_version_is_printed_as_its_line() {
    let (line, exit) = line(&["--version"]);

    assert_eq!(exit, Some(0));
    assert_eq!(
        (&line["command"], &line["args"]),
        (&json!("kinegraph"), &json!({}))
    );
    assert_eq!(
        line["result"],
        json!({"version": env!("CARGO_PKG_VERSION")})
    );
    assert_eq!(commands(&line), ["kinegraph describe"]);
}

/// Words that name no leaf, an option that a leaf lacks, a value that is missing or given twice, and a word that is not text are each refused in a line, and exit 2.
///
/// Scenario: the program is run with `explain`; with `describe workflow.json`; with `serve --port 80`; with `describe --foo`; with `serve --listen` and no value; with `--listen` given twice; with `serve --config` followed by a word that opens with `--`; and with a word whose one byte is not UTF-8.
///
/// Expected behavior:
/// - each prints one line that passes the line's schema, with nothing on standard error, and exits 2, `usage`;
/// - `explain` is `unknown_leaf` of the word, led by the nearest path; `describe workflow.json` is `describe`'s `unknown_leaf` of the name, which its `args` hold;
/// - `--port` is `unknown_option`, with the three options of `serve` nearest to it, and opens with `serve`'s first example;
/// - `--foo` is `describe`'s `unknown_option`, whose next actions give `kinegraph describe`, its first example and the description of the program, once and first, then `kinegraph describe describe`;
/// - the missing value and the second `--listen` are `invalid_argument` of `--listen`, and `--config` before a word that opens with `--` is `invalid_argument` of `--config`, since such a word is no option's value;
/// - the word that is not text is `invalid_word` of the first word.
#[test]
fn words_that_the_tree_does_not_take_are_refused_in_a_line() {
    let refused = |words: &[&str]| {
        let (line, exit) = line(words);
        assert_eq!(exit, Some(2), "{words:?}");
        assert_eq!(line["ok"], false, "{words:?}");
        line
    };

    let explain = refused(&["explain"]);
    assert_eq!(explain["error"]["reason"], "unknown_leaf");
    assert_eq!(explain["error"]["details"], json!({"words": "explain"}));
    assert_eq!(commands(&explain).last(), Some(&"kinegraph describe"));
    let named = refused(&["describe", "workflow.json"]);
    assert_eq!(
        (&named["command"], &named["args"]),
        (
            &json!("kinegraph describe"),
            &json!({"name": "workflow.json"})
        )
    );
    assert_eq!(named["error"]["details"], json!({"words": "workflow.json"}));
    let port = refused(&["serve", "--port", "80"]);
    assert_eq!(port["error"]["reason"], "unknown_option");
    assert_eq!(port["error"]["details"]["option"], "--port");
    assert_eq!(
        port["error"]["details"]["closest"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert_eq!(commands(&port)[0], "kinegraph serve");
    let foo = refused(&["describe", "--foo"]);
    assert_eq!(foo["error"]["reason"], "unknown_option");
    assert_eq!(
        commands(&foo),
        ["kinegraph describe", "kinegraph describe describe"]
    );
    for (words, argument) in [
        (&["serve", "--listen"][..], "--listen"),
        (
            &["serve", "--listen", "[::1]:1", "--listen=[::1]:2"],
            "--listen",
        ),
        (&["serve", "--config", "--listen=[::1]:1"], "--config"),
    ] {
        let refusal = refused(words);
        assert_eq!(refusal["error"]["reason"], "invalid_argument", "{words:?}");
        assert_eq!(
            refusal["error"]["details"]["argument"], argument,
            "{words:?}"
        );
    }
    let ran = Command::new(env!("CARGO_BIN_EXE_kinegraph"))
        .arg(OsString::from_vec(vec![0xff]))
        .env_clear()
        .output()
        .unwrap();
    let (word, exit) = line_of(&ran);
    assert_eq!(exit, Some(2));
    assert_eq!(word["error"]["reason"], "invalid_word");
    assert_eq!(word["error"]["details"], json!({"index": 1}));
}
