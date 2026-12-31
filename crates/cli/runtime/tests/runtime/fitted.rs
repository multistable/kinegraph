// SPDX-License-Identifier: Apache-2.0
//! What fits a line of a leaf that works on a project: the lists of `lock_stale` and the lines of `manifests_not_given` (project §7), a page of a list, a result that may be past its line (command line §10), and the longest start of a text that keeps an event within its bound.

use kinegraph_cli_runtime::{fitting_start, kept_line, page_line, parted_line, refusal_line};
use output::{
    KindFrom, LeafDescription, Line, ListedKind, ListedKinds, LockStale, ManifestsNotGiven,
    Migrated, NextAction, NotGivenWhy, ProgramRefusal, Version, WrittenProject,
};
use serde_json::{Map, Value, json};

use crate::planted::TREE;

/// Returns the planted leaf of `path`.
fn planted(path: &str) -> &'static LeafDescription {
    TREE.leaf(path).unwrap()
}

/// Returns the details of the refusal that `line` says.
fn details(line: &Line) -> Value {
    let said: Value = serde_json::from_str(&line.text().unwrap()).unwrap();
    said["error"]["details"].clone()
}

/// Returns the kinds, each with its version, named `prefix` and a number from 0 to `count`, each of 120 characters.
fn kinds(prefix: &str, count: usize) -> Vec<String> {
    (0..count)
        .map(|number| format!("{prefix}.{}{number:03}@1", "k".repeat(112)))
        .collect()
}

/// A `lock_stale` past a refusal's bound holds the first kinds of its three lists that fit, the room taken in their order, beside the counts of them all.
///
/// Scenario: the planted `check` is refused as `lock_stale`, with 30 kinds added, 30 changed and 30 removed, each of 120 characters; then with 2 of each.
///
/// Expected behavior:
/// - the first line is no longer than 4,096 bytes, and one more kind added would make it longer;
/// - `added` holds the first of its kinds, in their order, and `changed` and `removed` none, since `added` takes the room first;
/// - its counts are 30, 30 and 30;
/// - the second holds every kind of its three lists, and the counts 2, 2 and 2.
#[test]
fn a_stale_lock_holds_the_first_kinds_that_fit_in_the_order_of_its_lists() {
    let refused = |count: usize| {
        let refusal = ProgramRefusal::LockStale(Box::new(LockStale {
            path: "/srv/refunds/kinds.lock.json".to_owned(),
            added: kinds("added", count),
            changed: kinds("changed", count),
            removed: kinds("removed", count),
            added_count: u32::try_from(count).unwrap(),
            changed_count: u32::try_from(count).unwrap(),
            removed_count: u32::try_from(count).unwrap(),
        }));
        refusal_line(planted("check"), &Map::new(), &refusal).unwrap()
    };

    let (all, few) = (refused(30), refused(2));

    let (text, held) = (all.text().unwrap(), details(&all));
    let kept = held["added"].as_array().unwrap();
    let next = serde_json::to_string(&kinds("added", 30)[kept.len()]).unwrap();
    assert!(text.len() <= 4096, "{}", text.len());
    assert!(text.len() + 1 + next.len() > 4096, "{}", text.len());
    assert_eq!(Value::from(kept.clone()), json!(kinds("added", kept.len())));
    assert_eq!(
        (held["changed"].clone(), held["removed"].clone()),
        (json!([]), json!([]))
    );
    let counts = [
        &held["added_count"],
        &held["changed_count"],
        &held["removed_count"],
    ];
    assert_eq!(counts, [30, 30, 30]);
    let held = details(&few);
    assert_eq!(
        [&held["added"], &held["changed"], &held["removed"]],
        [
            &json!(kinds("added", 2)),
            &json!(kinds("changed", 2)),
            &json!(kinds("removed", 2))
        ]
    );
    assert_eq!(held["added_count"], 2);
}

/// A `manifests_not_given` past a refusal's bound holds the last lines that its program wrote, as many as fit, beside the count of them all; one that holds no lines leaves both out.
///
/// Scenario: the planted `check` is refused as `manifests_not_given` of a program that ended with status 2, having written 60 lines of 120 characters, each numbered; then of one that wrote a lock file of another digest, and no line.
///
/// Expected behavior:
/// - the first line is no longer than 4,096 bytes, and one more line would make it longer;
/// - `said` holds the last of the 60 lines, in their order, and `said_count` is 60;
/// - `command`, `why` and `status` are as given;
/// - the second holds `command`, `why` as `differs` and `kind`, and neither `said` nor `said_count`.
#[test]
fn a_program_that_gave_no_lock_file_is_said_with_its_last_lines() {
    let lines: Vec<String> = (0..60)
        .map(|number| format!("{number:03}{}", "e".repeat(117)))
        .collect();
    let command = vec!["./worker".to_owned(), "--manifests".to_owned()];
    let ended = ProgramRefusal::ManifestsNotGiven(Box::new(ManifestsNotGiven {
        command: command.clone(),
        why: NotGivenWhy::Ended { status: Some(2) },
        said: Some(lines.clone()),
        said_count: Some(60),
    }));
    let differs = ProgramRefusal::ManifestsNotGiven(Box::new(ManifestsNotGiven {
        command,
        why: NotGivenWhy::Differs {
            kind: graphs::KindAndVersion::written("shop.refund@1").unwrap(),
        },
        said: None,
        said_count: None,
    }));

    let line = refusal_line(planted("check"), &Map::new(), &ended).unwrap();
    let other = refusal_line(planted("check"), &Map::new(), &differs).unwrap();

    let (text, held) = (line.text().unwrap(), details(&line));
    let kept = held["said"].as_array().unwrap();
    let before = serde_json::to_string(&lines[60 - kept.len() - 1]).unwrap();
    assert!(text.len() <= 4096, "{}", text.len());
    assert!(text.len() + 1 + before.len() > 4096, "{}", text.len());
    assert_eq!(Value::from(kept.clone()), json!(lines[60 - kept.len()..]));
    assert_eq!(held["said_count"], 60);
    assert_eq!(
        (
            held["command"].clone(),
            held["why"].clone(),
            held["status"].clone()
        ),
        (json!(["./worker", "--manifests"]), json!("ended"), json!(2))
    );
    assert_eq!(
        details(&other),
        json!({"command": ["./worker", "--manifests"], "why": "differs", "kind": "shop.refund@1"})
    );
}

/// A page of a list holds all of its items where they fit, and otherwise the most that fit, with the next actions that the leaf gives for that page.
///
/// Scenario: a page of the planted `check` gives one manifest for each of up to 100 versions, each with a description of 129 characters, carried cut, and a next action that names how many it holds; it is asked for its first 3, then for all 100.
///
/// Expected behavior:
/// - the page of 3 holds all three, and its next action names 3;
/// - the page of 100 is no longer than 8,192 bytes, holds fewer than 100, and one more would make it longer; its next action names how many it holds.
#[test]
fn a_page_holds_the_most_items_that_fit_with_the_leaf_s_next_actions() {
    let item = |number: usize| ListedKind {
        kind: graphs::KindName("shop.refund".to_owned()),
        version: graphs::KindVersion(number.to_string()),
        shape: "effect".to_owned(),
        description: Some(kinegraph_cli_runtime::cut(&"d".repeat(129))),
        digest: format!("sha256:{}", "a".repeat(64)).parse().unwrap(),
        from: KindFrom::Lock,
    };
    let page = |kept: usize| {
        let next = NextAction {
            command: format!("kinegraph check --kept {kept}"),
            description: "Ask for the rest.".to_owned(),
        };
        let kinds = (0..kept).map(item).collect();
        (ListedKinds { kinds, next: None }, vec![next])
    };
    let said = |line: &Line| -> Value { serde_json::from_str(&line.text().unwrap()).unwrap() };

    let (few, all) = (
        page_line(planted("check"), &Map::new(), 3, page).unwrap(),
        page_line(planted("check"), &Map::new(), 100, page).unwrap(),
    );

    assert_eq!(said(&few)["result"]["kinds"].as_array().unwrap().len(), 3);
    assert_eq!(
        said(&few)["next_actions"][0]["command"],
        "kinegraph check --kept 3"
    );
    let text = all.text().unwrap();
    let held = said(&all)["result"]["kinds"].as_array().unwrap().len();
    assert!(held < 100 && text.len() <= 8192, "{held} {}", text.len());
    let more = serde_json::to_string(&item(held)).unwrap();
    assert!(text.len() + 1 + more.len() > 8192, "{}", text.len());
    assert_eq!(
        said(&all)["next_actions"][0]["command"],
        format!("kinegraph check --kept {held}")
    );
}

/// A result within its line is held whole with no next action; one past it stands as its cut, with `result_cut`, followed by the description of the leaf and the program's.
///
/// Scenario: the planted `check` gives a version of 20 characters, cut to `migrate`'s result where it does not fit; then one of 9,000 characters.
///
/// Expected behavior:
/// - the first line holds the version whole, no `result_cut` and no next action;
/// - the second holds the cut, `result_cut` true, and the next actions `kinegraph describe check`, then `kinegraph describe`.
#[test]
fn a_result_past_its_line_stands_as_its_cut() {
    let line = |text: &str| {
        let whole = Version {
            version: text.to_owned(),
        };
        let cut = || Migrated {
            left: 1,
            found: None,
        };
        let line = kept_line(planted("check"), &Map::new(), &whole, cut).unwrap();
        serde_json::from_str::<Value>(&line.text().unwrap()).unwrap()
    };

    let (within, past) = (line(&"v".repeat(20)), line(&"v".repeat(9000)));

    assert_eq!(within["result"], json!({"version": "v".repeat(20)}));
    assert_eq!(
        (within.get("result_cut"), within["next_actions"].clone()),
        (None, json!([]))
    );
    assert_eq!(
        (past["result"].clone(), past["result_cut"].clone()),
        (json!({"left": 1}), json!(true))
    );
    let commands: Vec<&Value> = (past["next_actions"].as_array().unwrap().iter())
        .map(|action| &action["command"])
        .collect();
    assert_eq!(
        commands,
        [
            &json!("kinegraph describe check"),
            &json!("kinegraph describe")
        ]
    );
}

/// A result that is given in part holds as many of its first items as fit, with `result_cut`, and is followed by the leaf's own next actions, whole or in part.
///
/// Scenario: the planted `check` gives files, each of 100 characters, 3 of them and then 200, with a next action of its own.
///
/// Expected behavior:
/// - the line of 3 holds all three, and no `result_cut`;
/// - the line of 200 is no longer than 8,192 bytes, holds the first of them, and one more would make it longer, with `result_cut` true;
/// - each is followed by that next action, and by no other.
#[test]
fn a_result_given_in_part_holds_the_most_items_that_fit() {
    let file = |number: usize| format!("{number:03}{}", "f".repeat(97));
    let part = |kept: usize| WrittenProject {
        folder: "/work/refunds".to_owned(),
        files: (0..kept).map(file).collect(),
    };
    let next = NextAction {
        command: "kinegraph check /work/refunds".to_owned(),
        description: "Check the new files.".to_owned(),
    };
    let line = |count: usize| {
        let next = std::slice::from_ref(&next);
        parted_line(planted("check"), &Map::new(), count, part, next).unwrap()
    };
    let said = |line: &Line| -> Value { serde_json::from_str(&line.text().unwrap()).unwrap() };

    let (few, many) = (line(3), line(200));

    assert_eq!(said(&few)["result"], json!(part(3)));
    assert_eq!(said(&few).get("result_cut"), None);
    let text = many.text().unwrap();
    let kept = said(&many)["result"]["files"].as_array().unwrap().len();
    assert!(kept < 200 && text.len() <= 8192, "{kept} {}", text.len());
    let more = serde_json::to_string(&file(kept)).unwrap();
    assert!(text.len() + 1 + more.len() > 8192, "{}", text.len());
    assert_eq!(said(&many)["result"], json!(part(kept)));
    assert_eq!(said(&many)["result_cut"], true);
    for line in [&few, &many] {
        assert_eq!(said(line)["next_actions"], json!([&next]));
    }
}

/// A text whose whole fits is kept whole.
///
/// Scenario: `fitting_start` cuts `abcé`, of 5 bytes, to what fits in 5 bytes.
///
/// Expected behavior:
/// - the whole, `abcé`, is kept.
#[test]
fn a_text_at_the_bound_is_kept_whole() {
    let kept = fitting_start("abcé", |start| start.len() <= 5);

    assert_eq!(kept, "abcé");
}

/// A text one byte past the bound keeps its longest start that fits, cut between two characters.
///
/// Scenario: `fitting_start` cuts `abcé`, of 5 bytes, to what fits in 4 bytes, where `é` takes 2.
///
/// Expected behavior:
/// - `abc` is kept, and no byte of `é`.
#[test]
fn a_text_one_byte_past_the_bound_keeps_its_longest_start_that_fits() {
    let kept = fitting_start("abcé", |start| start.len() <= 4);

    assert_eq!(kept, "abc");
}
