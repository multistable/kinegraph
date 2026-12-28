// SPDX-License-Identifier: Apache-2.0
//! What a leaf that asks a server says: the line of a result that it passed through from the server, or of the file that `--out` wrote in its place, and the line of what it met, each naming where it asked (command line §2, §5, §10).

use kinegraph_cli_runtime::{Place, out_line, passed_line, refused_line};
use output::{
    Named, NextAction, Out, ProblemRead, ProgramRefusal, Reason, Refused, ServerAsked, Source,
    SpaceAsked,
};
use serde_json::{Map, Value, json};

use crate::planted::TREE;

/// Returns where the planted leaves ask: the development server, by its default, about `shop`, by its option.
fn place() -> Place {
    Place {
        server: Some(ServerAsked {
            value: "http://127.0.0.1:5463".to_owned(),
            source: Source::Default,
        }),
        space: Some(SpaceAsked {
            value: "shop".parse().unwrap(),
            source: Named::Option,
        }),
    }
}

/// Returns the line that `line` writes, read back.
fn said(line: &output::Line) -> Value {
    serde_json::from_str(&line.text().unwrap()).unwrap()
}

/// Returns the commands of the next actions of `said`.
fn commands(said: &Value) -> Vec<&str> {
    (said["next_actions"].as_array().unwrap().iter())
        .map(|action| action["command"].as_str().unwrap())
        .collect()
}

/// A result passed through is its line whole, where it fits, and, past the bound of a line or nested deeper than anything read, its cut, with `result_cut`, the leaf's own next actions and then the descriptions of the leaf and of the program.
///
/// Scenario: `runs start` passes through a result of a few bytes, with a next action of its own; then one that holds a text of 10,000 characters, whose cut is its `run` alone, with the same next action; then one that nests 256 deep, as deep as anything read, so that its line would nest one deeper.
///
/// Expected behavior:
/// - the first line holds the result as it came, the server and the space that the leaf asked, and the leaf's own next action;
/// - the second holds the cut, `result_cut`, and next actions the leaf's own first, then `kinegraph describe runs start` and `kinegraph describe`;
/// - the third is made, and holds the cut and `result_cut` too.
#[test]
fn a_passed_result_is_whole_where_it_fits_and_cut_past_the_bound() {
    let start = TREE.leaf("runs start").unwrap();
    let read = NextAction {
        command: "kinegraph runs read r1".to_owned(),
        description: "Read the run's record.".to_owned(),
    };
    let small = json!({"verdict": "started", "run": "r1", "later": true});
    let big = json!({"run": "r1", "note": "n".repeat(10_000)});
    let deep = (0..254).fold(json!([]), |inner, _| json!([inner]));
    let deep = json!({"run": "r1", "input": deep});
    let cut = |result: &Value| json!({"run": result["run"]});
    let passed = |result: &Value, next_actions| {
        said(&passed_line(
            start,
            &Map::new(),
            &place(),
            result,
            cut,
            next_actions,
        ))
    };

    let whole = passed(&small, vec![read.clone()]);
    let past = passed(&big, vec![read]);
    let deepest = passed(&deep, vec![]);

    assert_eq!(whole["result"], small);
    assert_eq!(
        (&whole["server"], &whole["space"]),
        (
            &json!({"value": "http://127.0.0.1:5463", "source": "default"}),
            &json!({"value": "shop", "source": "option"})
        )
    );
    assert_eq!(commands(&whole), ["kinegraph runs read r1"]);
    assert_eq!(whole.get("result_cut"), None);
    for cut in [&past, &deepest] {
        assert_eq!(
            (&cut["result"], &cut["result_cut"]),
            (&json!({"run": "r1"}), &json!(true))
        );
    }
    assert_eq!(
        commands(&past),
        [
            "kinegraph runs read r1",
            "kinegraph describe runs start",
            "kinegraph describe"
        ]
    );
}

/// The file that `--out` wrote stands in place of the result, with where the leaf asked.
///
/// Scenario: `runs start` gives the file `record.json` of 27 bytes and their SHA-256.
///
/// Expected behavior:
/// - the line's result is the file, its bytes and their SHA-256, and it names the server and the space.
#[test]
fn a_file_out_stands_in_place_of_the_result() {
    let start = TREE.leaf("runs start").unwrap();
    let out = Out {
        out: "/work/record.json".to_owned(),
        bytes: 27,
        sha256: format!("sha256:{}", "0".repeat(64)),
    };

    let line = said(&out_line(start, &Map::new(), &place(), &out, vec![]).unwrap());

    assert_eq!(
        line["result"],
        json!({"out": "/work/record.json", "bytes": 27, "sha256": format!("sha256:{}", "0".repeat(64))})
    );
    assert_eq!(line["space"]["value"], "shop");
}

/// A refusal is followed by the descriptions of the leaf and of the program, and, where it refuses the leaf's words, by its first example before them; a server's details past the bound are cut to the first that fit.
///
/// Scenario: `runs start` meets `invalid_argument`, then `no_space`, then a server's `unavailable` whose details hold a short member, then one of 10,000 characters, then another short one.
///
/// Expected behavior:
/// - `invalid_argument`'s next actions are the leaf's first example, then `kinegraph describe runs start` and `kinegraph describe`;
/// - `no_space`'s are the two descriptions alone, and its line names the server;
/// - the problem keeps its first member alone, with `details_cut`.
#[test]
fn a_refusal_is_followed_by_the_descriptions_and_an_example_where_it_refuses_words() {
    let start = TREE.leaf("runs start").unwrap();
    let words = ProgramRefusal::InvalidArgument(output::InvalidArgument {
        argument: "--wait".to_owned(),
        expected: "nothing".to_owned(),
        valid: None,
    });
    let problem: ProblemRead = serde_json::from_value(json!({
        "type": Reason::Unavailable.address(),
        "status": 503,
        "code": "transient",
        "reason": "unavailable",
        "title": "The server cannot serve the call now.",
        "details": {"first": "kept", "second": "s".repeat(10_000), "third": "dropped"},
        "fix": "Give the same invocation again.",
    }))
    .unwrap();
    let refused = |refused: Refused, place: &Place| {
        said(&refused_line(start, Some(&Map::new()), place, refused).unwrap())
    };

    let of_words = refused(Refused::from(&words), &Place::default());
    let spaceless = refused(
        Refused::from(&ProgramRefusal::NoSpace),
        &Place {
            space: None,
            ..place()
        },
    );
    let cut = refused(Refused::from(&problem), &place());

    let described = ["kinegraph describe runs start", "kinegraph describe"];
    assert_eq!(
        commands(&of_words),
        [&["kinegraph runs start refunds --wait"][..], &described].concat()
    );
    assert_eq!(commands(&spaceless), described);
    assert_eq!(spaceless["server"]["value"], "http://127.0.0.1:5463");
    assert_eq!(
        (&cut["error"]["details"], &cut["error"]["details_cut"]),
        (&json!({"first": "kept"}), &json!(true))
    );
}

/// Returns a server's `deployment_refused` whose `details` are `stage`, then `reasons`, then `after`.
fn deployment_refused(reasons: &[Value]) -> Refused {
    let problem: ProblemRead = serde_json::from_value(json!({
        "type": Reason::DeploymentRefused.address(),
        "status": 422,
        "code": "refused",
        "reason": "deployment_refused",
        "title": "The deployment is refused.",
        "details": {"stage": "check", "reasons": reasons, "after": "dropped"},
        "fix": "Mend what the reasons say, then deploy again.",
    }))
    .unwrap();
    Refused::from(&problem)
}

/// A server's problem whose list is past the line keeps the first items of that list, as many as fit, after the members that fit whole, and nothing after it; a list whose first item alone does not fit is left out.
///
/// Scenario: `runs start` meets a server's `deployment_refused` whose `reasons` are 300 reasons of about 60 bytes each, after `stage` and before `after`; then one whose `reasons` are a text of 10,000 characters and a short reason.
///
/// Expected behavior:
/// - the first line is no longer than 4,096 bytes, and the next reason with its comma would make it longer;
/// - it holds `stage`, the first reasons of the 300 in their order, at least one and not all, no `after`, and `details_cut`;
/// - the second holds `stage` alone, with `details_cut`.
#[test]
fn a_problem_whose_list_is_past_the_line_keeps_the_list_s_first_items() {
    let start = TREE.leaf("runs start").unwrap();
    let reasons: Vec<Value> = (0..300)
        .map(|number| json!({"reason": "kind_not_given", "workflows": [format!("refunds{number:03}")]}))
        .collect();
    let line =
        |refused: Refused| refused_line(start, Some(&Map::new()), &place(), refused).unwrap();

    let many = line(deployment_refused(&reasons));
    let first_too_long = said(&line(deployment_refused(&[
        json!("s".repeat(10_000)),
        json!({"reason": "kind_not_given", "workflows": []}),
    ])));

    let (text, held) = (many.text().unwrap(), said(&many));
    let kept = held["error"]["details"]["reasons"].as_array().unwrap();
    let next = serde_json::to_string(&reasons[kept.len()]).unwrap();
    assert!(text.len() <= 4096, "{}", text.len());
    assert!(text.len() + 1 + next.len() > 4096, "{}", text.len());
    assert_ne!(kept.len(), 0);
    assert_eq!(kept[..], reasons[..kept.len()]);
    assert_eq!(held["error"]["details"]["stage"], "check");
    assert_eq!(held["error"]["details"].get("after"), None);
    assert_eq!(held["error"]["details_cut"], true);
    assert_eq!(
        (
            &first_too_long["error"]["details"],
            &first_too_long["error"]["details_cut"]
        ),
        (&json!({"stage": "check"}), &json!(true))
    );
}
