// SPDX-License-Identifier: Apache-2.0
//! The repository's `pre-push` hook, run by real pushes to a bare repository of the test's own.

use crate::tree::Tree;

/// Returns a repository with one commit on `work`, which is pushed, and the hooks of this repository.
fn pushed(name: &str) -> Tree {
    let tree = Tree::new(name, "");
    let hooks = concat!(env!("CARGO_MANIFEST_DIR"), "/../hooks");
    for line in [
        "git init --quiet --bare far.git",
        "git init --quiet --initial-branch work",
        "git remote add origin far.git",
        "git commit --quiet --allow-empty --message one",
        &format!("git config core.hooksPath {hooks}"),
        "git push --quiet origin work",
    ] {
        let said = tree.run(line);
        assert_eq!(said.exit, Some(0), "{line}: {}", said.err);
    }
    tree
}

/// Commits with the message `text`.
fn commit(tree: &Tree, text: &str) {
    tree.write("message", text);
    tree.run("git commit --quiet --allow-empty --file message");
}

/// A push that a public repository cannot take back is refused, with what to do, and nothing of it arrives.
///
/// Scenario: from a branch that is pushed, real pushes to a bare repository: to `main`, by name and by deleting it; of a history that was written again, with each way to say force; of a tag that was moved; and of two new commits, the first with a trailer of another name.
///
/// Expected behavior:
/// - each push fails, says why, and leaves the other repository as it was.
#[test]
fn a_push_that_cannot_be_taken_back_is_refused() {
    let tree = pushed("push-refused");
    tree.run("git push --quiet --no-verify origin work:main");
    tree.run("git tag v1");
    tree.run("git push --quiet origin v1");
    let there = tree.run("git ls-remote origin").out;
    let refused = |line: &str, why: &str| {
        let said = tree.run(line);
        assert_ne!(said.exit, Some(0), "{line}");
        assert!(said.err.contains(why), "{line}: {}", said.err);
        assert_eq!(tree.run("git ls-remote origin").out, there, "{line}");
    };

    commit(&tree, "two\n\nSigned-off-by: a <a@example.com>\n");
    refused(
        "git push origin work:main",
        "refused: This pushes to `main`. — fix: Push a branch",
    );
    refused("git push origin :main", "refused: This pushes to `main`.");
    tree.run("git tag --force v1");
    refused(
        "git push --force origin v1",
        "takes away what `refs/tags/v1` is at",
    );
    commit(
        &tree,
        "three\n\nCo-Authored-By: b <b@example.com>\nOther-Thing: 1\n",
    );
    commit(&tree, "four");
    refused(
        "git push origin work",
        "ends with the trailer `Other-Thing`, and `CONTRIBUTING.md` names",
    );
    tree.run("git checkout --quiet --orphan again");
    commit(&tree, "one, again");
    refused(
        "git push --force origin again:work",
        "takes away what `work` is at, by force. — fix: Merge",
    );
    refused(
        "git push origin +again:work",
        "takes away what `work` is at, by force.",
    );
    refused(
        "git push --force-with-lease origin again:work",
        "takes away what `work` is at, by force.",
    );
}

/// Every other push goes through.
///
/// Scenario: a commit with each trailer that `CONTRIBUTING.md` names, in capitals and not; a new branch; a commit of another name that the other repository has already, merged; and a branch that is deleted.
///
/// Expected behavior:
/// - each push arrives.
#[test]
fn every_other_push_goes_through() {
    let tree = pushed("push-taken");
    commit(
        &tree,
        "two\n\nCo-authored-by: b <b@example.com>\nSigned-off-by: a <a@example.com>\nASSISTED-BY: a tool\n",
    );
    let goes = |line: &str| {
        let said = tree.run(line);
        assert_eq!(said.exit, Some(0), "{line}: {}", said.err);
    };

    goes("git push origin work");
    goes("git checkout --quiet -b other");
    commit(&tree, "three\n\nOther-Thing: 1\n");
    goes("git push --no-verify origin other");
    goes("git checkout --quiet work");
    goes("git merge --quiet --no-ff --no-edit other");
    goes("git push origin work work:new");
    goes("git push origin :new");
}

/// A name of the private list is refused in a new commit's message or added lines, and never said.
///
/// Scenario: with no list, a commit that names a company is pushed. Then git's setting names a list of one name after a blank line, with Windows' line ends, and new commits name it: in a message in other capitals, in a file, in a message's bullet, as the author, in a binary file, and in a line that the commit takes away. Last the setting names a file that is not there.
///
/// Expected behavior:
/// - with no list, and for the line taken away, the push arrives;
/// - each other push fails, names its commit and the setting, and never the name;
/// - a list that cannot be read refuses the push, with its path and what to do.
#[test]
fn a_name_of_the_private_list_is_refused_and_never_said() {
    let tree = pushed("push-names");
    let push = || tree.run("git push origin work");
    tree.write("said.txt", "made for Zyxwares\n");
    tree.run("git add said.txt");
    commit(&tree, "two");
    assert_eq!(push().exit, Some(0));
    tree.write("names", "\r\nzyxwares\r\n");
    tree.run("git config kinegraph.privateNames names");
    let refused = || {
        let said = push();
        assert_ne!(said.exit, Some(0));
        assert!(
            said.err
                .contains("holds a name of the list that `kinegraph.privateNames` names"),
            "{}",
            said.err
        );
        assert!(
            !said.err.to_lowercase().contains("zyxwares"),
            "{}",
            said.err
        );
    };

    commit(&tree, "three for ZYXWARES");
    refused();
    tree.run("git reset --quiet --hard HEAD~1");
    tree.write("more.txt", "and Zyxwares again\n");
    tree.run("git add more.txt");
    commit(&tree, "three");
    refused();
    tree.run("git reset --quiet --hard HEAD~1");
    commit(&tree, "three\n\n- done for Zyxwares\n");
    refused();
    tree.run("git reset --quiet --hard HEAD~1");
    tree.write(
        "as.sh",
        "GIT_AUTHOR_NAME=Zyxwares git commit --quiet --allow-empty --message three\n",
    );
    tree.run("sh as.sh");
    refused();
    tree.run("git reset --quiet --hard HEAD~1");
    tree.write("data.bin", "\0made for zyxwares\n");
    tree.run("git add data.bin");
    commit(&tree, "three");
    refused();
    tree.run("git reset --quiet --hard HEAD~1");
    tree.run("git config kinegraph.privateNames missing");
    let said = push();
    assert_ne!(said.exit, Some(0));
    assert!(said.err.contains("`kinegraph.privateNames` names `missing`, which cannot be read. — fix: Point it at the list"), "{}", said.err);
    tree.run("git config kinegraph.privateNames names");
    tree.run("git rm --quiet said.txt");
    commit(&tree, "three");
    assert_eq!(push().exit, Some(0), "{}", push().err);
}

/// A clone's own check is run first, from each worktree of the clone, with what git gives the hook, and its refusal is the push's.
///
/// Scenario: a new commit is pushed beside a `pre-push.local` in the clone's hooks folder that keeps what it was given and refuses: from the clone, and from a worktree of it; then nothing is pushed; then the commit is pushed beside one that cannot be run, and beside a link to none; then with none there.
///
/// Expected behavior:
/// - each push of the commit beside a check fails, says so, and leaves the other repository as it was, and the check was given the remote and the ref's line;
/// - a push of nothing gives the check the remote and no line;
/// - the last is pushed.
#[test]
fn a_clone_s_own_check_is_run_first() {
    let tree = pushed("push-own-check");
    commit(&tree, "two\n");
    // A worktree reads the other repository by a path that holds from anywhere.
    let far = concat!(env!("CARGO_TARGET_TMPDIR"), "/push-own-check/far.git");
    tree.run(&format!("git remote set-url origin {far}"));
    tree.run("git worktree add --quiet linked");
    let own = ".git/hooks/pre-push.local";
    tree.write(
        own,
        "#!/bin/sh\necho \"$1\" > given\ncat >> given\nexit 3\n",
    );
    tree.run(&format!("chmod u+x {own}"));
    let there = tree.run("git ls-remote origin").out;
    let refused = |line: &str, why: &str| {
        let said = tree.run(line);
        assert_ne!(said.exit, Some(0), "{line}");
        let says = format!("{own}`, refused the push, or cannot be run.");
        assert!(
            said.err.contains(&says) && said.err.contains(why),
            "{line}: {}",
            said.err
        );
        assert_eq!(tree.run("git ls-remote origin").out, there, "{line}");
    };
    for (line, given, branch) in [
        ("git push origin work", "given", "work"),
        ("git -C linked push origin linked", "linked/given", "linked"),
    ] {
        refused(line, "");
        let given = tree.read(given);
        let line = format!("origin\nrefs/heads/{branch} ");
        assert!(given.starts_with(&line), "{given}");
    }

    // A push of nothing gives the check no line.
    tree.run("git push origin refs/heads/none*:refs/heads/none*");
    assert_eq!(tree.read("given"), "origin\n");

    tree.run(&format!("chmod u-x {own}"));
    refused("git push origin work", "Permission denied");
    tree.run(&format!("rm {own}"));
    tree.run(&format!("ln -s missing {own}"));
    refused("git push origin work", "");

    tree.run(&format!("rm {own}"));
    let said = tree.run("git push --quiet origin work");
    assert_eq!(said.exit, Some(0), "{}", said.err);
    assert_ne!(tree.run("git ls-remote origin").out, there);
}
