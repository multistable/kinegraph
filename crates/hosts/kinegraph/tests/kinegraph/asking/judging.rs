// SPDX-License-Identifier: Apache-2.0
//! The order in which a leaf that asks a server is judged, through the built program, which asks no server here: what it is told, its variables before `--help` and before words that do not fit, a space's name and a revision's workflow by their forms, and its words in their order.

use serde_json::json;

use super::ran;
use crate::shared::folder;

/// What a leaf is told is judged in the command line's order: its variables before `--help`, none whose option is given, then its words, then its space.
///
/// Scenario: with `KINEGRAPH_SERVER` holding no address, `runs start --help` is run, and `runs read r1 extra`, whose last word fits no argument; then `runs start --help` with `--server` given; then, with no variable, `runs read r1 --after 0`, and `runs read r1` with no space.
///
/// Expected behavior:
/// - the first and the second are `invalid_variable` of `KINEGRAPH_SERVER`, and exit 2;
/// - the third describes `runs start`, and exits 0;
/// - the fourth is `invalid_argument` of `--after`, though no space is given;
/// - the fifth is `no_space`, its line naming the development server, from `default`.
#[test]
fn what_a_leaf_is_told_is_judged_in_its_order() {
    let at = folder("asking-order");
    let bad = [("KINEGRAPH_SERVER", "no-address")];

    let (variable, variable_exit) = ran(&at, &["runs", "start", "--help"], &bad);
    let (misfit, misfit_exit) = ran(&at, &["runs", "read", "r1", "extra"], &bad);
    let (help, help_exit) = ran(
        &at,
        &["runs", "start", "--help", "--server", "http://127.0.0.1:1"],
        &bad,
    );
    let (argument, _) = ran(&at, &["runs", "read", "r1", "--after", "0"], &[]);
    let (spaceless, _) = ran(&at, &["runs", "read", "r1"], &[]);

    assert_eq!(
        (
            &variable["error"]["reason"],
            &variable["error"]["details"]["variable"],
            variable_exit
        ),
        (
            &json!("invalid_variable"),
            &json!("KINEGRAPH_SERVER"),
            Some(2)
        )
    );
    assert_eq!(
        (
            &misfit["error"]["reason"],
            &misfit["error"]["details"]["variable"],
            misfit_exit
        ),
        (
            &json!("invalid_variable"),
            &json!("KINEGRAPH_SERVER"),
            Some(2)
        )
    );
    assert_eq!(
        (&help["result"]["leaf"]["path"], help_exit),
        (&json!("runs start"), Some(0))
    );
    assert_eq!(
        (
            &argument["error"]["reason"],
            &argument["error"]["details"]["argument"]
        ),
        (&json!("invalid_argument"), &json!("--after"))
    );
    assert_eq!(
        (&spaceless["error"]["reason"], &spaceless["server"]),
        (
            &json!("no_space"),
            &json!({"value": "http://127.0.0.1:5463", "source": "default"})
        )
    );
}

/// A space's name is judged by its form, principals §1's, as it is told: by `--space` as its word is read, and by `KINEGRAPH_SPACE` before `--help`; the leaf's parameters state the form.
///
/// Scenario: with no variable, `runs read r1 --space Shop's` is run; then `runs read r1` with `KINEGRAPH_SPACE` holding `Shop's`; then `describe runs read`.
///
/// Expected behavior:
/// - the first is `invalid_argument` of `--space`, and the second `invalid_variable` of `KINEGRAPH_SPACE`, each exiting 2, its `expected` saying a space's name;
/// - the parameters' `space` states the pattern and the length of `access::Space`.
#[test]
fn a_spaces_name_is_judged_by_its_form() {
    let at = folder("asking-space");
    let form = "a space's name: groups of lower-case letters and digits, joined by single hyphens or underscores, 63 characters at most";

    let (option, option_exit) = ran(&at, &["runs", "read", "r1", "--space", "Shop's"], &[]);
    let (variable, variable_exit) = ran(
        &at,
        &["runs", "read", "r1"],
        &[("KINEGRAPH_SPACE", "Shop's")],
    );
    let (described, _) = ran(&at, &["describe", "runs", "read"], &[]);

    assert_eq!(
        (&option["error"]["details"], option_exit),
        (&json!({"argument": "--space", "expected": form}), Some(2))
    );
    assert_eq!(
        (&variable["error"]["details"], variable_exit),
        (
            &json!({"variable": "KINEGRAPH_SPACE", "expected": form}),
            Some(2)
        )
    );
    let space = &described["result"]["leaf"]["parameters"]["properties"]["space"];
    assert_eq!(
        (&space["pattern"], &space["maxLength"]),
        (&json!("^[a-z0-9]+([-_][a-z0-9]+)*$"), &json!(63))
    );
}

/// A revision is judged by its form as its word is read, a workflow's name before its first `@`, and the leaf's parameters state the same form, but for the name's length, which their pattern cannot say and their description does: of the words that the case plants, the pattern takes exactly those whose first half `WorkflowName::written` takes, with some text after the `@`.
///
/// Scenario: with no variable, `releases deploy --revision Refunds@x` is run, which asks no server; then `describe releases deploy`, whose parameters' schema of `revision` is asked of planted words, each alone in a list.
///
/// Expected behavior:
/// - the first is `invalid_argument` of `--revision`, and exits 2;
/// - the schema refuses `Refunds@x`;
/// - of each planted word, the schema takes it exactly where the text before its first `@` is a workflow's name and some text follows it;
/// - the description of `revision` says that the name is 63 characters at most.
#[test]
fn a_revisions_workflow_is_judged_by_its_form() {
    let at = folder("asking-revision");
    let planted = [
        "a@sha256:1",
        "refund-2@x@y",
        "Refunds@x",
        "a--b@x",
        "-a@x",
        "a-@x",
        "a b@x",
        "@x",
        "a@",
        "a",
        "\u{e9}@x",
    ];

    let (refused, exit) = ran(&at, &["releases", "deploy", "--revision", "Refunds@x"], &[]);
    let (described, _) = ran(&at, &["describe", "releases", "deploy"], &[]);

    assert_eq!(
        (
            &refused["error"]["reason"],
            &refused["error"]["details"]["argument"],
            exit
        ),
        (&json!("invalid_argument"), &json!("--revision"), Some(2)),
        "{refused}"
    );
    let schema = &described["result"]["leaf"]["parameters"]["properties"]["revision"];
    let validator = jsonschema::validator_for(schema).unwrap();
    assert!(!validator.is_valid(&json!(["Refunds@x"])));
    for word in planted {
        let written = word.split_once('@').is_some_and(|(workflow, digest)| {
            graphs::WorkflowName::written(workflow).is_some() && !digest.is_empty()
        });
        assert_eq!(validator.is_valid(&json!([word])), written, "{word}");
    }
    let said = schema["description"].as_str().unwrap();
    assert!(said.contains("name is 63 characters at most"), "{said}");
}

/// A leaf's words are judged in their order, each value by its form as its word is read, and the refusal names the first that does not fit; where every word fits, the first argument that the leaf needs.
///
/// Scenario: with no variable, the leaves are run with words of which more than one does not fit, or one does not fit and an argument that the leaf needs is not given.
///
/// Expected behavior:
/// - `runs read r1 --after 0 --wait-seconds` is refused as `invalid_argument` of `--after`, and `runs read r1 --wait-seconds --after 0` of `--wait-seconds`;
/// - `runs start wf --event [1] --key` of `--event`, and `runs start wf --key --event [1]` of `--key`;
/// - `runs read --after x --space s` of `--after`, not of `run`; `runs read r1 --after x extra --space s` of `--after`, not of `extra`; and `runs start --server nope --space s` of `--server`, not of `workflow`;
/// - `runs start wf --event @- --labels @- --key` of `--labels`, which names standard input a second time;
/// - `runs read r1 --space Shop --after x` of `--space`, whose name is not of its form, before the later misfit.
#[test]
fn a_leafs_words_are_judged_in_their_order() {
    let at = folder("asking-words");
    let refused = [
        "runs read r1 --after 0 --wait-seconds",
        "runs read r1 --wait-seconds --after 0",
        "runs start wf --event [1] --key",
        "runs start wf --key --event [1]",
        "runs read --after x --space s",
        "runs read r1 --after x extra --space s",
        "runs start --server nope --space s",
        "runs start wf --event @- --labels @- --key",
        "runs read r1 --space Shop --after x",
    ]
    .map(|words| {
        let words: Vec<&str> = words.split(' ').collect();
        let (line, exit) = ran(&at, &words, &[]);
        assert_eq!(
            (&line["error"]["reason"], exit),
            (&json!("invalid_argument"), Some(2)),
            "{line}"
        );
        line["error"]["details"]["argument"]
            .as_str()
            .unwrap()
            .to_owned()
    });

    assert_eq!(
        refused,
        [
            "--after",
            "--wait-seconds",
            "--event",
            "--key",
            "--after",
            "--after",
            "--server",
            "--labels",
            "--space"
        ]
    );
}
