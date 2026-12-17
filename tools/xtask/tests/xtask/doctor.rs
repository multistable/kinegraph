// SPDX-License-Identifier: Apache-2.0
//! The pinned tools and the hooks: what `doctor` says of them, what it installs, and which tool a check runs.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;

use crate::tree::Tree;

/// A member whose check runs the tool `pinned`, which names what it finds.
const MEMBERS: &str = "[member.one]\nholds = \"\"\n[member.one.check.its]\nrun = \"pinned\"\nreport = \"files\"\nfix = \"mend it\"\n";

/// Returns a repository of git's, whose `tools.toml` pins the tool `pinned` 1.2.3, from an archive beside it. Another `pinned`, of version 1.2.4, is the first on `PATH`.
fn pinned(name: &str) -> Tree {
    let tree = Tree::new(name, MEMBERS);
    tree.run("git init --quiet");
    let says = |version: &str| format!("#!/bin/sh\necho {{root}}/{version}\nexit 1\n");
    tree.write("pinned", &says("1.2.3"));
    tree.run("chmod +x pinned");
    tree.run("tar -czf pinned-1.2.3.tar.gz pinned");
    tree.write("pinned", &says("1.2.4"));
    let sum = if cfg!(target_os = "macos") {
        "shasum -a 256 pinned-1.2.3.tar.gz"
    } else {
        "sha256sum pinned-1.2.3.tar.gz"
    };
    let sum = tree.run(sum).out;
    pin(
        &tree,
        "file://{root}/pinned-1.2.3.tar.gz",
        sum.split_whitespace().next().unwrap(),
    );
    tree
}

/// Pins the tool to the archive at `url`.
fn pin(tree: &Tree, url: &str, sha256: &str) {
    let machine = format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH);
    let keys = format!("machine = \"{machine}\"\nurl = \"{url}\"\nsha256 = \"{sha256}\"");
    let tool =
        format!("[[tool]]\nname = \"pinned\"\nversion = \"1.2.3\"\nprogram = \"pinned\"\n{keys}\n");
    tree.write("tools/xtask/tools.toml", &tool);
}

/// The checks run the pinned tool from the checkout's own folder, whatever else is on `PATH`, and say so where it is not there.
///
/// Scenario: a new checkout is checked and judged; then two installs run at once, and one after them; then the checkout is checked and judged again.
///
/// Expected behavior:
/// - before, `verify` exits 2 and names the one command, and `doctor` exits 1 with the tool and the hooks, each at its place;
/// - each install exits 0, and nothing is left beside what they installed;
/// - after, the check runs version 1.2.3, and `doctor` exits 0.
#[test]
fn the_checks_run_the_pinned_tool() {
    let tree = pinned("pinned-tool");
    let absent = "`target/tools` does not hold `pinned` 1.2.3, which `tools/xtask/tools.toml` pins. — fix: Run `cargo xtask doctor --install`.\n";

    let [checked, judged] = ["verify", "doctor"].map(|line| tree.xtask(line));
    let two = std::thread::scope(|threads| {
        let run = || threads.spawn(|| tree.xtask("doctor --install"));
        [run(), run()].map(|one| one.join().unwrap())
    });
    let again = tree.xtask("doctor --install");
    let [checked_after, judged_after] = ["verify", "doctor"].map(|line| tree.xtask(line));

    assert_eq!(
        (checked.exit, checked.err),
        (Some(2), format!("tool `pinned` failed: {absent}"))
    );
    let hooks = "[hooks] tools/hooks:1: Git runs no hook here, and not the hooks of `tools/hooks`. — fix: Run `cargo xtask doctor --install`.\n";
    assert_eq!(
        (judged.exit, judged.out),
        (
            Some(1),
            format!("[tool] tools/xtask/tools.toml:1: {absent}{hooks}")
        )
    );
    for one in &two {
        assert_eq!(one.exit, Some(0), "{}", one.err);
    }
    assert_eq!(again.exit, Some(0), "{}", again.err);
    assert_eq!(tree.run("ls target/tools").out.lines().count(), 2);
    assert_eq!(
        (
            checked_after.exit,
            checked_after.out.contains("] 1.2.3:1: ")
        ),
        (Some(1), true)
    );
    assert_eq!(
        (judged_after.exit, judged_after.out),
        (Some(0), String::new())
    );
}

/// An archive that is not whole, or not the pinned one, is not unpacked, and the next install is not in its way.
///
/// Scenario: an install whose archive has another SHA-256; one whose server ends in the middle; one whose address holds nothing; then the right one.
///
/// Expected behavior:
/// - each of the first exits 2, says what failed, and leaves nothing that reads as installed;
/// - the last exits 0.
#[test]
fn an_archive_that_is_not_the_pinned_one_is_not_unpacked() {
    let tree = pinned("pinned-refused");
    let right = tree.read("tools/xtask/tools.toml");
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let cut = format!(
        "http://{}/pinned-1.2.3.tar.gz",
        server.local_addr().unwrap()
    );
    std::thread::spawn(move || {
        let (mut caller, _) = server.accept().unwrap();
        let mut lines = BufReader::new(&caller).lines().map(Result::unwrap);
        lines.find(String::is_empty).unwrap();
        caller
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 9999\r\n\r\nhalf")
            .unwrap();
    });
    let sum = "0".repeat(64);
    let refusals = [
        (
            "file://{root}/pinned-1.2.3.tar.gz",
            "and `tools/xtask/tools.toml` pins 0000",
        ),
        (cut.as_str(), "`curl` ended with exit status: 18: "),
        (
            "file://{root}/none-1.2.3.tar.gz",
            "`curl` ended with exit status: 37: ",
        ),
    ];
    for (url, why) in refusals {
        pin(&tree, url, &sum);
        let said = tree.xtask("doctor --install");

        assert_eq!((said.exit, said.out), (Some(2), String::new()));
        assert!(said.err.contains(why), "{}", said.err);
        assert_eq!(tree.run("find target/tools -type f -o -type l").out, "");
    }
    tree.write("tools/xtask/tools.toml", &right);
    assert_eq!(tree.xtask("doctor --install").exit, Some(0));
}

/// A person's own hooks stay, wherever git finds them.
///
/// Scenario: an install where a person's settings for the whole machine name a folder of hooks; one where a hook stands in git's own folder; and one where the repository's settings name another folder.
///
/// Expected behavior:
/// - each exits 1, and says what git runs;
/// - the repository's settings stay as they were.
#[test]
fn the_hooks_of_a_person_stay() {
    let tree = pinned("pinned-hooks");
    let stays = |runs: &str, set: &str| {
        let said = tree.xtask("doctor --install");
        assert_eq!(said.exit, Some(1), "{}", said.err);
        let what = format!("Git runs `{runs}` here, and not the hooks of `tools/hooks`.");
        assert!(said.out.contains(&what), "{}", said.out);
        assert_eq!(tree.run("git config --local core.hooksPath").out, set);
    };

    tree.write("global", "[core]\nhooksPath = theirs\n");
    stays("theirs", "");
    tree.write("global", "");
    tree.run("mkdir -p .git/hooks");
    tree.write(".git/hooks/commit-msg", "");
    stays(".git/hooks/commit-msg", "");
    tree.run("git config core.hooksPath mine");
    stays("mine", "mine\n");
}

/// A row whose address is of another version is refused.
///
/// Scenario: the version of the row changes, and its address does not.
///
/// Expected behavior:
/// - the run exits 2, and says which address it is.
#[test]
fn an_address_is_of_its_version() {
    let tree = pinned("pinned-version");
    let row = tree.read("tools/xtask/tools.toml");
    let newer = row.replace("version = \"1.2.3\"", "version = \"1.2.4\"");
    tree.write("tools/xtask/tools.toml", &newer);

    let refused = tree.xtask("doctor");

    assert_eq!(refused.exit, Some(2));
    assert!(
        refused
            .err
            .contains("1.2.3.tar.gz` is not of the version 1.2.4")
    );
}
