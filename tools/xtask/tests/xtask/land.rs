// SPDX-License-Identifier: Apache-2.0
//! `cargo xtask land`, run in a repository of the test's own against a `gh` that answers from files and keeps each call in `gh.log`, so that nothing reaches GitHub and nothing merges.

use serde_json::{Value, json};

use crate::tree::{Said, Tree};

/// A `gh` that answers what `land` asks from the files beside it, and keeps each call. A merge exits as `merge.exit` says; the lookup of its commit fails where `view.exit` is.
const GH: &str = r#"#!/bin/sh
echo "$*" >> gh.log
case "$1 $2" in
  "api "*) cat main.sha ;;
  "pr view") if [ "$5" = mergeCommit ]; then [ -f view.exit ] && exit 1; echo merged-commit; else cat pr.json; fi ;;
  "pr merge") cat merge.err >&2 2>/dev/null; exit "$(cat merge.exit 2>/dev/null || echo 0)" ;;
  "run list") echo "a-run" ;;
  *) exit 9 ;;
esac
"#;

/// The trailer of each commit of the change.
const TRAILER: &str = "Co-Authored-By: A <a@example.com>";

/// Returns a repository on `main`, whose `origin` holds it, with `owner` its code owner and the fake `gh`.
fn repository(name: &str) -> Tree {
    let tree = Tree::new(name, "");
    tree.write(
        ".github/CODEOWNERS",
        "# Who owns it.\n* @owner # was @stranger\n",
    );
    tree.write(
        ".gitignore",
        "/gh*\n/*.json\n/*.sha\n/merge.*\n/view.*\n/far.git/\n",
    );
    tree.write("gh", GH);
    let far = format!("{}/{name}/far.git", env!("CARGO_TARGET_TMPDIR"));
    for line in [
        "chmod u+x gh",
        "git init --quiet --initial-branch main",
        "git add .",
        "git commit --quiet --message base",
        "git init --quiet --bare far.git",
        &format!("git remote add origin {far}"),
        "git push --quiet origin main",
    ] {
        let said = tree.run(line);
        assert_eq!(said.exit, Some(0), "{line}: {}", said.err);
    }
    tree
}

/// Returns the commit that `rev` names.
fn commit(tree: &Tree, rev: &str) -> String {
    tree.run(&format!("git rev-parse {rev}"))
        .out
        .trim()
        .to_owned()
}

/// Commits the file `name` on the branch checked out, with the trailer.
fn change(tree: &Tree, name: &str) -> String {
    tree.write(name, name);
    tree.write("message", &format!("{name}\n\n{TRAILER}\n"));
    tree.run(&format!("git add {name}"));
    tree.run("git commit --quiet --file message");
    commit(tree, "HEAD")
}

/// Puts `head` on GitHub as the head of the pull request 7, checks out `main`, and writes what GitHub says of both: the pull request with a code owner's record of `read`.
fn pull(tree: &Tree, head: &str, read: &str) -> Value {
    tree.run(&format!(
        "git push --quiet --force origin {head}:refs/pull/7/head"
    ));
    tree.run("git switch --quiet main");
    tree.write("main.sha", &commit(tree, "main"));
    let record = format!(
        "- first · high · 3 lines · head {} · 1 min · 0 findings",
        read.get(..7).unwrap()
    );
    json!({
        "state": "OPEN", "baseRefName": "main", "author": {"is_bot": false, "login": "owner"}, "isDraft": false,
        "headRefOid": head, "title": "the change",
        "comments": [{"author": {"login": "owner"}, "body": format!("Read.\n{record}")}],
        "commits": [
            {"messageBody": TRAILER},
            {"messageBody": TRAILER},
            {"messageBody": TRAILER.replace("Co-Authored-By", "Co-authored-by")},
            {"messageBody": "Co-authored-by: G <g@example.com>"},
        ],
    })
}

/// Writes `said` as GitHub's pull request, runs `land` with `words`, and returns what it said.
fn landed(tree: &Tree, said: &Value, words: &str) -> Said {
    tree.write("pr.json", &said.to_string());
    tree.write("gh.log", "");
    tree.xtask(&format!("land {words}"))
}

/// A pull request that holds is checked, then merged by squash at its head, with each trailer once.
///
/// Scenario: a change of three commits, each with the same trailer, the third in GitHub's spelling `Co-authored-by`, and a fourth whose only trailer, in that spelling, names another, read at its head by a code owner; `land --check`, then `land`.
///
/// Expected behavior:
/// - the check says the head that it would merge, and asks GitHub to merge nothing;
/// - `land` asks for a squash at that exact head, with the title and number as subject and a body that holds the trailer once, and says the merge's commit and `main`'s newest run.
#[test]
fn a_change_that_holds_is_landed() {
    let tree = repository("land-holds");
    tree.run("git switch --quiet --create work");
    change(&tree, "a");
    let head = change(&tree, "b");
    let said = pull(&tree, &head, &head);

    let checked = landed(&tree, &said, "7 --check");
    assert_eq!(
        (checked.exit, checked.out.clone()),
        (Some(0), format!("would-merge={head}\n")),
        "{}",
        checked.err
    );
    assert!(!tree.read("gh.log").contains("pr merge"));

    let merged = landed(&tree, &said, "7");
    assert_eq!(merged.exit, Some(0), "{}", merged.err);
    assert_eq!(
        merged.out,
        "merged=merged-commit\nmain's newest run: a-run\n"
    );
    let asked = format!(
        "pr merge 7 --squash --match-head-commit {head} --subject the change (#7) --body {TRAILER}\nCo-authored-by: G <g@example.com>\npr view 7 --json mergeCommit"
    );
    assert!(
        tree.read("gh.log").contains(&asked),
        "{}",
        tree.read("gh.log")
    );
}

/// Only a code owner who is no bot, or Dependabot, GitHub's app, opens a change that lands.
///
/// Scenario: a change that holds, opened in turn by an account named as Dependabot that is no bot, by another bot, and by a code owner flagged as a bot.
///
/// Expected behavior:
/// - each `land` exits 1, names the one who opened it as neither a code owner nor Dependabot, and the log holds no merge.
#[test]
fn only_a_code_owner_or_dependabot_opens_what_lands() {
    let tree = repository("land-opener");
    tree.run("git switch --quiet --create work");
    let head = change(&tree, "a");
    let holds = pull(&tree, &head, &head);
    for (login, bot) in [
        ("app/dependabot", false),
        ("app/renovate", true),
        ("owner", true),
    ] {
        let mut said = holds.clone();
        said["author"] = json!({"login": login, "is_bot": bot});
        let refused = landed(&tree, &said, "7");
        assert_eq!(refused.exit, Some(1), "{login}: {}", refused.err);
        let why = format!("`{login}` opened it, and is neither a code owner");
        assert!(refused.out.contains(&why), "{login}: {}", refused.out);
        assert!(!tree.read("gh.log").contains("pr merge"), "{login}");
    }
}

/// A pull request that Dependabot opened lands as one that a code owner opened, with no trailer of Dependabot's in its body.
///
/// Scenario: a change opened by Dependabot, GitHub's app, whose one commit carries Dependabot's `Signed-off-by` line and no `Co-Authored-By`, read at its head by a code owner; `land`.
///
/// Expected behavior:
/// - `land` exits 0 and says the merge's commit;
/// - it asks for a squash at the head with an empty body, which holds no `Signed-off-by` line.
#[test]
fn a_change_that_dependabot_opened_is_landed() {
    let tree = repository("land-dependabot");
    tree.run("git switch --quiet --create work");
    let head = change(&tree, "a");
    let mut said = pull(&tree, &head, &head);
    said["author"] = json!({"login": "app/dependabot", "is_bot": true});
    said["commits"] =
        json!([{"messageBody": "Signed-off-by: dependabot[bot] <support@github.com>"}]);

    let merged = landed(&tree, &said, "7");
    assert_eq!(merged.exit, Some(0), "{}", merged.err);
    assert!(
        merged.out.starts_with("merged=merged-commit\n"),
        "{}",
        merged.out
    );
    let asked = format!(
        "pr merge 7 --squash --match-head-commit {head} --subject the change (#7) --body \npr view 7"
    );
    let log = tree.read("gh.log");
    assert!(log.contains(&asked), "{log}");
    assert!(!log.contains("Signed-off-by"), "{log}");
}

/// A read of a commit holds for the head that merged `main` into it and changed nothing else, and not for one that changed more.
///
/// Scenario: a change read at its commit, then `main` moves on and is merged into it; then a commit more after the merge.
///
/// Expected behavior:
/// - the merge of `main` alone passes the check;
/// - the commit more is refused, with what its head needs.
#[test]
fn a_record_of_the_head_before_main_was_merged_holds() {
    let tree = repository("land-merged");
    tree.run("git switch --quiet --create work");
    let read = change(&tree, "a");
    tree.run("git switch --quiet main");
    change(&tree, "b");
    tree.run("git push --quiet origin main");
    tree.run("git switch --quiet work");
    tree.run("git merge --quiet --no-edit main");
    let head = commit(&tree, "HEAD");
    let checked = landed(&tree, &pull(&tree, &head, &read), "7 --check");
    assert_eq!(
        (checked.exit, checked.out),
        (Some(0), format!("would-merge={head}\n")),
        "{}",
        checked.err
    );

    tree.run("git switch --quiet work");
    let more = change(&tree, "c");
    let checked = landed(&tree, &pull(&tree, &more, &read), "7 --check");
    assert_eq!(checked.exit, Some(1), "{}", checked.err);
    assert!(
        checked.out.contains("The newest read is of") && checked.out.contains("needs its own read"),
        "{}",
        checked.out
    );
}

/// A branch whose head does not hold `main`'s commit is refused, with and without `--check`, and lands once it is updated.
///
/// Scenario: a change read at its commit, into which `main` is merged once; then `main` moves on again, and `land --check` and `land` run; then `main` is merged in again, as `gh pr update-branch` does, and `land --check` runs.
///
/// Expected behavior:
/// - each run on the branch that is behind exits 1, says that the head does not hold `main`'s commit, and says to update the branch with the pull request's number, wait for `ci-ok` and land it, and the log holds no merge;
/// - once updated, the check says the new head that it would merge, the read of the first commit holding for it.
#[test]
fn a_branch_behind_main_is_refused_until_it_is_updated() {
    let tree = repository("land-behind");
    tree.run("git switch --quiet --create work");
    let read = change(&tree, "a");
    for name in ["b", "c"] {
        tree.run("git switch --quiet main");
        change(&tree, name);
        tree.run("git push --quiet origin main");
        tree.run("git switch --quiet work");
        if name == "b" {
            tree.run("git merge --quiet --no-edit main");
        }
    }
    let behind = commit(&tree, "work");
    let said = pull(&tree, &behind, &read);
    let main = commit(&tree, "main");
    let why = format!(
        "[land] GOVERNANCE.md:1: The head `{behind}` does not hold `main`'s commit `{main}`: the branch is behind. — fix: Update the branch: `gh pr update-branch 7`, wait for `ci-ok` on its new head, then land it.\n"
    );
    for words in ["7 --check", "7"] {
        let refused = landed(&tree, &said, words);
        assert_eq!(
            (refused.exit, refused.out.as_str()),
            (Some(1), why.as_str()),
            "{words}: {}",
            refused.err
        );
        assert!(!tree.read("gh.log").contains("pr merge"), "{words}");
    }

    tree.run("git switch --quiet work");
    tree.run("git merge --quiet --no-edit main");
    let updated = commit(&tree, "HEAD");
    let checked = landed(&tree, &pull(&tree, &updated, &read), "7 --check");
    assert_eq!(
        (checked.exit, checked.out),
        (Some(0), format!("would-merge={updated}\n")),
        "{}",
        checked.err
    );
}

/// Each check refuses alone, says what to do, and asks GitHub to merge nothing.
///
/// Scenario: a change that holds, then broken one way at a time: a checkout that is not `main`, a pull request that is closed, against another branch, opened by no code owner, a draft, without a record, with the record of a code owner in a stranger's comment alone, with lines shaped like a record that are none (no read's name, too few parts, an empty head), a stale comment in `CODEOWNERS` that names the author, an older record of the head before a newer record of another commit, with the record of a commit before its head, and an owner added to `CODEOWNERS` in the working tree alone.
///
/// Expected behavior:
/// - each `land` exits 1 with its own refusal, and the log holds no merge.
#[test]
fn each_refusal_names_its_fix() {
    let tree = repository("land-refused");
    tree.run("git switch --quiet --create work");
    let before = change(&tree, "a");
    let head = change(&tree, "b");
    let holds = pull(&tree, &head, &head);
    let refused = |said: &Value, why: &str| {
        let said_ = landed(&tree, said, "7");
        assert_eq!(said_.exit, Some(1), "{why}: {}", said_.err);
        assert!(
            said_.out.starts_with("[land] ") && said_.out.contains(why),
            "{why}: {}",
            said_.out
        );
        assert!(!tree.read("gh.log").contains("pr merge"), "{why}");
    };
    let broken = |key: &str, value: Value| {
        let mut said = holds.clone();
        said[key] = value;
        said
    };

    tree.write("main.sha", &before);
    tree.write("pr.json", "");
    let said = landed(&tree, &holds, "7");
    assert!(
        said.out.contains("The checkout is not `main`'s commit"),
        "{}",
        said.out
    );
    tree.write("main.sha", &commit(&tree, "main"));

    refused(
        &broken("state", json!("CLOSED")),
        "The pull request is `CLOSED`",
    );
    refused(&broken("baseRefName", json!("next")), "against `next`");
    refused(
        &broken("author", json!({"login": "stranger"})),
        "`stranger` opened it",
    );
    refused(&broken("isDraft", json!(true)), "It is a draft");
    refused(
        &broken("comments", json!([])),
        "No code owner's comment holds the record",
    );
    let mut stranger = holds["comments"].clone();
    stranger[0]["author"]["login"] = json!("stranger");
    refused(
        &broken("comments", stranger),
        "No code owner's comment holds the record",
    );
    let shaped = format!("- a list item · not a read · of · head {head}");
    let shaped = json!([{"author": {"login": "owner"}, "body": shaped}]);
    refused(
        &broken("comments", shaped),
        "No code owner's comment holds the record",
    );
    let short = format!("- first · high · 3 lines · head {head}");
    let empty = "- first · high · 3 lines · head  · 1 min · 0 findings";
    for line in [short.as_str(), empty] {
        let comment = json!([{"author": {"login": "owner"}, "body": line}]);
        refused(
            &broken("comments", comment),
            "No code owner's comment holds the record",
        );
    }
    let mut newer = holds["comments"].clone();
    let older = pull(&tree, &head, &before);
    newer
        .as_array_mut()
        .unwrap()
        .push(older["comments"][0].clone());
    refused(&broken("comments", newer), "The newest read is of");
    refused(&pull(&tree, &head, &before), "The newest read is of");
    tree.write(".github/CODEOWNERS", "* @owner @stranger\n");
    refused(
        &broken("author", json!({"login": "stranger"})),
        "`stranger` opened it",
    );
}

/// A merge that GitHub refuses is said in GitHub's words, and nothing is said to have merged.
///
/// Scenario: a change that holds, and a `gh pr merge` that fails, as it does when the head moved.
///
/// Expected behavior:
/// - `land` exits 2, says what GitHub said, and prints no merge.
#[test]
fn a_refusal_of_github_is_said() {
    let tree = repository("land-github");
    tree.run("git switch --quiet --create work");
    let head = change(&tree, "a");
    let said = pull(&tree, &head, &head);
    tree.write("merge.exit", "1\n");
    tree.write("merge.err", "Head branch was modified\n");
    let merged = landed(&tree, &said, "7");
    assert_eq!((merged.exit, merged.out.as_str()), (Some(2), ""));
    assert!(
        merged.err.contains("Head branch was modified"),
        "{}",
        merged.err
    );
}

/// A merge that GitHub made is said to have merged, even where what follows it cannot be read.
///
/// Scenario: a change that holds, a `gh pr merge` that succeeds, and a `gh pr view` of its merge commit that fails.
///
/// Expected behavior:
/// - `land` exits 0, says `merged-head=` with the head, and says on stderr that it merged and what could not be read.
#[test]
fn a_merge_whose_lookup_fails_is_said_merged() {
    let tree = repository("land-lookup");
    tree.run("git switch --quiet --create work");
    let head = change(&tree, "a");
    let said = pull(&tree, &head, &head);
    tree.write("view.exit", "1\n");
    let merged = landed(&tree, &said, "7");
    assert_eq!(merged.exit, Some(0), "{}", merged.err);
    assert!(
        merged.out.starts_with(&format!("merged-head={head}\n")),
        "{}",
        merged.out
    );
    assert!(
        merged.err.contains("It merged at")
            && merged.err.contains("its merge commit could not be read"),
        "{}",
        merged.err
    );
}
