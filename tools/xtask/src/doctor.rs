// SPDX-License-Identifier: Apache-2.0
//! Judges what a checkout needs beside its files, and puts it in place: the pinned tools, and git's use of the repository's own hooks.

use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;

use crate::UNJUDGED;
use crate::asked::Doctor;
use crate::finding::{Failure, Finding, Form, sentence};
use crate::members;
use crate::pins::{self, FILE, FOLDER, INSTALL, Tool};
use crate::tool::at_once;

/// The folder of the repository's hooks, as git's setting names it. Git looks for it in the checkout that is pushed from, and runs no hook where a branch has no such folder.
const HOOKS: &str = "tools/hooks";

/// The command that prints the SHA-256 of a file, which is not the same on macOS and on Linux.
const SUM: [&str; 3] = if cfg!(target_os = "macos") {
    ["shasum", "-a", "256"]
} else {
    ["sha256sum", "--binary", "--"]
};

/// Installs what is asked for, writes what is not as it should be, and returns the exit: 2 for an install that failed, 1 for any finding, else 0.
pub(crate) fn run(asked: Doctor, out: &mut impl Write, err: &mut impl Write) -> io::Result<u8> {
    let root = match members::root() {
        Ok(root) => root,
        Err(refused) => return writeln!(err, "xtask: {}", sentence(&refused)).map(|()| UNJUDGED),
    };
    let tools = pins::tools(&root);
    let installed = tools.and_then(|tools| match asked {
        Doctor::Judge => Ok(tools),
        Doctor::Install => install(&root, &tools).map(|()| tools),
    });
    let tools = match installed {
        Ok(tools) => tools,
        Err(failure) => return writeln!(err, "{}", failure.print(Form::Text)).map(|()| UNJUDGED),
    };
    let finding = |path: &str, rule: &str, message: &str, fix: &str| Finding {
        path: path.to_owned(),
        line: 1,
        rule: rule.to_owned(),
        message: sentence(message),
        fix: sentence(fix),
    };
    let absent = tools.iter().filter_map(|tool| tool.absence(&root));
    let mut found: Vec<Finding> = absent
        .map(|absence| finding(FILE, "tool", &absence, INSTALL))
        .collect();
    let here = hooks_here(&root);
    if here != HOOKS && root.join(".git").exists() {
        let other =
            format!("run `git config core.hooksPath {HOOKS}`, unless you mean to keep your own");
        let (runs, fix) = if here.is_empty() {
            ("no hook".to_owned(), INSTALL)
        } else {
            (format!("`{here}`"), other.as_str())
        };
        let what = format!("git runs {runs} here, and not the hooks of `{HOOKS}`");
        found.push(finding(HOOKS, "hooks", &what, fix));
    }
    for finding in &found {
        writeln!(out, "{}", finding.print(Form::Text)?)?;
    }
    let held = tools
        .iter()
        .map(|tool| format!("{} {}", tool.name, tool.version));
    let held = held.collect::<Vec<_>>().join(", ");
    writeln!(
        err,
        "doctor: {} out of place. The pinned tools: {held}",
        found.len()
    )?;
    Ok(u8::from(!found.is_empty()))
}

/// Installs each tool that is not held, all at once, and has git run the repository's hooks where it runs no others. Returns the first failure.
fn install(root: &Path, tools: &[Tool]) -> Result<(), Failure> {
    let put = |tool: &Tool| tool.absence(root).map_or(Ok(()), |_| put(root, tool));
    at_once(tools, put)
        .into_iter()
        .collect::<Result<(), Failure>>()?;
    if root.join(".git").exists() {
        let set = || {
            let mut git = Command::new("git");
            let git = git
                .args(["config", "--local", "core.hooksPath", HOOKS])
                .current_dir(root);
            said("git", git, "").is_ok()
        };
        // Another run, here or in another checkout, may hold the lock of the settings. What is not set in the end is a finding.
        let _ = (0..20).any(|_| !hooks_here(root).is_empty() || set());
    }
    Ok(())
}

/// Puts one tool in its place. It works in a folder of this run's own, and each thing that reads as installed comes to its place in one move: so a run that is cut off leaves nothing half done, and two at once do not meet.
fn put(root: &Path, tool: &Tool) -> Result<(), Failure> {
    let (name, folder, bin) = (&tool.name, root.join(FOLDER), pins::bin(root));
    let own = folder.join(format!("new-{name}-{}", std::process::id()));
    let (kept, files, link) = (
        folder.join(&tool.sha256),
        own.join("files"),
        own.join("link"),
    );
    let is_kept = || kept.join(&tool.program).is_file();
    let unwritten = |error: io::Error| {
        let fix = format!("delete `{FOLDER}`, and {INSTALL}");
        Failure::new(
            name,
            &format!("`{FOLDER}` cannot be written: {error}"),
            &fix,
        )
    };
    let steps = || {
        let made = fs::create_dir_all(&files).and_then(|()| fs::create_dir_all(&bin));
        made.map_err(unwritten)?;
        if !is_kept() {
            fetch(tool, &own.join("archive"), &files)?;
            let moved = fs::rename(&files, &kept);
            // Another run may have been first, with the same bytes.
            moved
                .or_else(|error| if is_kept() { Ok(()) } else { Err(error) })
                .map_err(unwritten)?;
        }
        let linked = symlink(tool.target(), &link);
        linked
            .and_then(|()| fs::rename(&link, bin.join(name)))
            .map_err(unwritten)
    };
    let ended = steps();
    // Nothing reads what is left of it.
    let _ = fs::remove_dir_all(&own);
    ended
}

/// Fetches a tool's archive, and unpacks it in `files` where its bytes are the pinned ones.
fn fetch(tool: &Tool, archive: &Path, files: &Path) -> Result<(), Failure> {
    let Tool {
        name,
        url,
        sha256,
        program,
        ..
    } = tool;
    let again = format!("see that `{url}` can be read, and {INSTALL} again");
    let mut curl = Command::new("curl");
    let curl = curl.args([
        "--fail",
        "--silent",
        "--show-error",
        "--location",
        "--proto-redir",
        "=https",
    ]);
    let curl = curl.args([
        "--retry",
        "3",
        "--connect-timeout",
        "20",
        "--max-time",
        "600",
        "--output",
    ]);
    said(name, curl.arg(archive).arg(url), &again)?;
    let [sum, words @ ..] = SUM;
    let sum = said(
        name,
        Command::new(sum).args(words).arg(archive),
        &format!("install `{sum}`"),
    )?;
    let sum = sum.split_whitespace().next().unwrap_or_default();
    if sum != sha256 {
        let what = format!("the SHA-256 of `{url}` is {sum}, and `{FILE}` pins {sha256}");
        let fix = "use nothing from that address before you know what changed there";
        return Err(Failure::new(name, &what, fix));
    }
    let mut tar = Command::new("tar");
    said(
        name,
        tar.arg("-xzf").arg(archive).arg("-C").arg(files),
        &again,
    )?;
    let is_there = files.join(program).is_file();
    let absent = || {
        Failure::new(
            name,
            &format!("its archive holds no `{program}`"),
            &format!("correct `{FILE}`"),
        )
    };
    is_there.then_some(()).ok_or_else(absent)
}

/// Returns what git runs here: the folder of hooks that any of its settings names, a person's own for the whole machine among them; or else a hook that stands in its own folder; or nothing.
fn hooks_here(root: &Path) -> String {
    let git = |words: &[&str]| {
        let mut git = Command::new("git");
        said("git", git.args(words).current_dir(root), "")
            .unwrap_or_default()
            .trim()
            .to_owned()
    };
    let set = git(&["config", "--get", "core.hooksPath"]);
    let own = git(&["rev-parse", "--git-path", "hooks"]);
    if !set.is_empty() || own.is_empty() {
        return set;
    }
    let files = fs::read_dir(root.join(own))
        .into_iter()
        .flatten()
        .flatten()
        .map(|file| file.path());
    let hook = files
        .filter(|file| file.extension().is_none_or(|kind| kind != "sample"))
        .min();
    let hook = hook.unwrap_or_default();
    hook.strip_prefix(root)
        .unwrap_or(&hook)
        .to_string_lossy()
        .into_owned()
}

/// Runs a command for the tool `name`, and returns what it printed, or its failure with the last line of its standard error.
fn said(name: &str, command: &mut Command, fix: &str) -> Result<String, Failure> {
    let program = command.get_program().to_string_lossy().into_owned();
    let fails = |what: &str| Failure::new(name, &format!("`{program}` {what}"), fix);
    let ended = command
        .output()
        .map_err(|error| fails(&format!("did not start: {error}")))?;
    let [says, why] =
        [&ended.stdout, &ended.stderr].map(|bytes| String::from_utf8_lossy(bytes).into_owned());
    let failed = || {
        fails(&format!(
            "ended with {}: {}",
            ended.status,
            why.lines().last().unwrap_or_default()
        ))
    };
    ended.status.success().then_some(says).ok_or_else(failed)
}
