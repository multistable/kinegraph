// SPDX-License-Identifier: Apache-2.0
//! `cargo xtask land <n>`: merges a pull request by squash at the exact commit it checked, or refuses with what to do. `--check` runs the same checks and merges nothing.
//!
//! The checks, in order; the first that fails is the refusal:
//!
//! 1. the checkout is `main`'s commit, as GitHub has it, so that the owners it reads are `main`'s: the code that runs is the checkout's own, so run it from a clean checkout of `main`;
//! 2. the pull request is open, and against `main`;
//! 3. a code owner opened it, by `.github/CODEOWNERS` at that commit, and no bot; or Dependabot did, GitHub's app, as `gh` names it: a bot whose login is `app/dependabot`, and no account that only bears its name;
//! 4. it is no draft;
//! 5. its head holds `main`'s commit: GitHub merges no branch that is behind, and a read of a head that merged an older `main` is judged once the branch is updated;
//! 6. the newest record of a read, in a code owner's comment, names its head, or a commit that gives the head's tree once merged with `main` and nothing else.
//!
//! The rule on `main` holds the rest: `ci-ok` passed on the head, and no thread is open. Every fact of the pull request is read from GitHub by `gh`, in [`gh`], and never from the checkout. A `gh` or git that fails is a tool's failure, and nothing merges.
//!
//! Its order and the merge at the exact head are from <https://github.com/multistable/munus> at 671a23c3ec720c92c389a290ec361e584e57cd76, by The munus Authors.

use std::io::{self, Write};
use std::process::Command;

use serde_json::Value;

use crate::UNJUDGED;
use crate::finding::{Failure, Finding, Form};

/// The login that `gh` gives Dependabot, GitHub's own app, from <https://github.com/multistable/munus> at 671a23c3ec720c92c389a290ec361e584e57cd76.
const DEPENDABOT: &str = "app/dependabot";

/// The file that names the code owners.
const OWNERS: &str = ".github/CODEOWNERS";

/// The page that says what a record is.
const REVIEW: &str = "REVIEW.md";

/// The page that says who merges, and how a change reaches `main`.
const GOVERNANCE: &str = "GOVERNANCE.md";

/// The trailer that the squash's message keeps of every commit.
const TRAILER: &str = "co-authored-by:";

/// What the words after `land` ask for.
pub(crate) struct Land {
    /// The pull request's number.
    pub(crate) number: u64,
    /// Whether to check alone, and merge nothing.
    pub(crate) check: bool,
}

/// Why a landing stopped.
enum Stop {
    /// A check refused: what is wrong, and what to do.
    Refused(Finding),
    /// A tool could not do its work, so nothing is known.
    Failed(Failure),
}

impl From<Failure> for Stop {
    fn from(failure: Failure) -> Self {
        Self::Failed(failure)
    }
}

/// What the checks found of a pull request that may land.
struct Checked {
    /// The head, which the merge must be at.
    head: String,
    /// The squash's subject.
    subject: String,
    /// The squash's body: each commit's trailer, once.
    body: String,
}

/// Lands the pull request that `asked` names, or says why not, and returns the exit: 1 for a refusal, 2 where a tool failed.
pub(crate) fn run(asked: &Land, out: &mut impl Write, err: &mut impl Write) -> io::Result<u8> {
    let landed = checked(asked.number).and_then(|checked| {
        if asked.check {
            return Ok((vec![format!("would-merge={}", checked.head)], Vec::new()));
        }
        merged(asked.number, &checked)
    });
    match landed {
        Ok((lines, notes)) => {
            for line in lines {
                writeln!(out, "{line}")?;
            }
            for note in notes {
                writeln!(err, "{note}")?;
            }
            Ok(0)
        }
        Err(Stop::Refused(finding)) => writeln!(out, "{}", finding.print(Form::Text)?).map(|()| 1),
        Err(Stop::Failed(failure)) => {
            writeln!(err, "{}", failure.print(Form::Text)).map(|()| UNJUDGED)
        }
    }
}

/// Runs the checks, in order, for `--check` and for the merge alike.
fn checked(number: u64) -> Result<Checked, Stop> {
    let main = gh(&["api", "repos/{owner}/{repo}/commits/main", "--jq", ".sha"])?;
    if git(&["rev-parse", "HEAD"])? != main {
        let fix = "Run `land` from a checkout of `main` as GitHub has it: `git switch main && git pull --ff-only`";
        return refused(GOVERNANCE, "The checkout is not `main`'s commit", fix);
    }
    let fields = "state,baseRefName,author,isDraft,headRefOid,title,comments,commits";
    let said = gh(&["pr", "view", &number.to_string(), "--json", fields])?;
    let pull: Value = serde_json::from_str(&said).map_err(|why| {
        let what = format!("`gh pr view` gave no pull request: {why}");
        Failure::new("gh", &what, "Run it by hand, and see what it says")
    })?;
    let (state, base) = (text(&pull, "/state"), text(&pull, "/baseRefName"));
    if state != "OPEN" || base != "main" {
        let what = format!("The pull request is `{state}`, against `{base}`");
        return refused(
            GOVERNANCE,
            &what,
            "Land an open pull request against `main`",
        );
    }
    let codeowners = git(&["show", &format!("HEAD:{OWNERS}")])?;
    let owners = owners(&codeowners);
    let author = text(&pull, "/author/login");
    let bot = pull.pointer("/author/is_bot") == Some(&Value::Bool(true));
    let owner = !bot && owners.contains(&author);
    let dependabot = bot && author == DEPENDABOT;
    if !owner && !dependabot {
        let what = format!(
            "`{author}` opened it, and is neither a code owner of `{OWNERS}` who is no bot nor Dependabot, GitHub's app"
        );
        let fix = "A code owner, who is no bot, or Dependabot, GitHub's app, opens the pull request that lands";
        return refused(OWNERS, &what, fix);
    }
    if pull.get("isDraft") != Some(&Value::Bool(false)) {
        let fix = "Mark it ready once its read is recorded: `gh pr ready <n>`";
        return refused(GOVERNANCE, "It is a draft", fix);
    }
    let head = text(&pull, "/headRefOid").to_owned();
    git(&[
        "fetch",
        "--quiet",
        "origin",
        &format!("refs/pull/{number}/head"),
    ])?;
    if git(&["rev-list", "--count", &format!("{head}..{main}")])? != "0" {
        let what = format!(
            "The head `{head}` does not hold `main`'s commit `{main}`: the branch is behind"
        );
        let fix = format!(
            "Update the branch: `gh pr update-branch {number}`, wait for `ci-ok` on its new head, then land it"
        );
        return refused(GOVERNANCE, &what, &fix);
    }
    let Some(read) = newest_read(&pull, &owners) else {
        let fix = "Read the head, and leave its record line as `REVIEW.md` says";
        return refused(
            REVIEW,
            "No code owner's comment holds the record of a read",
            fix,
        );
    };
    let read = git(&[
        "rev-parse",
        "--verify",
        "--quiet",
        &format!("{read}^{{commit}}"),
    ])
    .unwrap_or(read);
    if read != head && !merged_alone(&read, &main, &head) {
        let what = format!("The newest read is of `{read}`, and the head is `{head}`");
        let fix = "Read the head and record it. A read of a commit holds only where `main` was merged into it since and nothing else changed: where the merge needed a resolution by hand, the trees differ, and the head needs its own read";
        return refused(REVIEW, &what, fix);
    }
    let subject = format!("{} (#{number})", text(&pull, "/title"));
    Ok(Checked {
        head,
        subject,
        body: trailers(&pull),
    })
}

/// Returns the commit that the newest record names, of those in a code owner's comment.
fn newest_read(pull: &Value, owners: &[&str]) -> Option<String> {
    let by_owners =
        items(pull, "comments").filter(|comment| owners.contains(&text(comment, "/author/login")));
    let records = by_owners.flat_map(|comment| text(comment, "/body").lines().filter_map(recorded));
    records.last()
}

/// Returns each commit's `Co-Authored-By` lines, each once, as the squash's body.
fn trailers(pull: &Value) -> String {
    let mut trailers: Vec<&str> = Vec::new();
    for line in items(pull, "commits").flat_map(|commit| text(commit, "/messageBody").lines()) {
        let seen = trailers.iter().any(|kept| kept.eq_ignore_ascii_case(line));
        if line.to_lowercase().starts_with(TRAILER) && !seen {
            trailers.push(line);
        }
    }
    trailers.join("\n")
}

/// Returns the text at `pointer` in `value`, or nothing.
fn text<'a>(value: &'a Value, pointer: &str) -> &'a str {
    value
        .pointer(pointer)
        .and_then(Value::as_str)
        .unwrap_or_default()
}

/// Returns the items of the list `key` of `value`.
fn items<'a>(value: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    value
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

/// Merges at the checked head, and returns the lines to print, and those for stderr: the merge's commit and `main`'s newest run. Once the merge is done, a lookup that fails is a line on stderr, and the landing holds.
fn merged(number: u64, checked: &Checked) -> Result<(Vec<String>, Vec<String>), Stop> {
    let number = number.to_string();
    let merge = [
        "pr",
        "merge",
        &number,
        "--squash",
        "--match-head-commit",
        &checked.head,
    ];
    gh(&[
        &merge[..],
        &["--subject", &checked.subject, "--body", &checked.body],
    ]
    .concat())?;
    let commit = gh(&[
        "pr",
        "view",
        &number,
        "--json",
        "mergeCommit",
        "--jq",
        ".mergeCommit.oid",
    ]);
    let run = gh(&["run", "list", "--branch", "main", "--limit", "1"]);
    let mut lines = vec![match &commit {
        Ok(commit) => format!("merged={commit}"),
        Err(_) => format!("merged-head={}", checked.head),
    }];
    let mut notes = Vec::new();
    for (what, read) in [("its merge commit", &commit), ("main's newest run", &run)] {
        match read {
            Ok(said) if what.starts_with("main") => lines.push(format!("{what}: {said}")),
            Ok(_) => {}
            Err(failure) => notes.push(format!(
                "It merged at `{}`; {what} could not be read: {}",
                checked.head,
                failure.print(Form::Text)
            )),
        }
    }
    Ok((lines, notes))
}

/// Returns whether `head`'s tree is that of `read` merged with `main` and nothing else.
fn merged_alone(read: &str, main: &str, head: &str) -> bool {
    let tree = git(&["merge-tree", "--write-tree", main, read]);
    tree.is_ok_and(|tree| {
        git(&["rev-parse", &format!("{head}^{{tree}}")]).is_ok_and(|head| head == tree)
    })
}

/// Returns the commit that `line` records a read of, where it is a record as `REVIEW.md` writes it.
fn recorded(line: &str) -> Option<String> {
    let parts: Vec<&str> = line.strip_prefix("- ")?.split(" · ").collect();
    let read = ["first", "second", "follow-up"].contains(parts.first()?);
    let head = parts.get(3)?.strip_prefix("head ")?;
    (read && parts.len() >= 6 && !head.is_empty() && head.chars().all(|c| c.is_ascii_hexdigit()))
        .then(|| head.to_owned())
}

/// Returns the names that `codeowners` gives owners, without their `@`.
fn owners(codeowners: &str) -> Vec<&str> {
    let lines = codeowners.lines().filter_map(|line| line.split('#').next());
    lines
        .flat_map(str::split_whitespace)
        .filter_map(|word| word.strip_prefix('@'))
        .collect()
}

/// Returns the refusal of what `page` states.
fn refused<T>(page: &str, what: &str, fix: &str) -> Result<T, Stop> {
    let (message, fix) = (
        crate::finding::sentence(what),
        crate::finding::sentence(fix),
    );
    let finding = Finding {
        path: page.to_owned(),
        line: 1,
        rule: "land".to_owned(),
        message,
        fix,
    };
    Err(Stop::Refused(finding))
}

/// Runs `gh` with `words`, and returns what it printed. Every call to GitHub is this one.
fn gh(words: &[&str]) -> Result<String, Failure> {
    ran("gh", words)
}

/// Runs git with `words`, and returns what it printed.
fn git(words: &[&str]) -> Result<String, Failure> {
    ran("git", words)
}

/// Runs `program` with `words`, and returns its output trimmed, or its failure with what it said.
fn ran(program: &str, words: &[&str]) -> Result<String, Failure> {
    let said = Command::new(program).args(words).output();
    let said = said.map_err(|why| {
        Failure::new(
            program,
            &format!("`{program}` cannot start: {why}"),
            "Install it, and run again",
        )
    })?;
    if !said.status.success() {
        let error = String::from_utf8_lossy(&said.stderr);
        let what = format!(
            "`{program} {}` ended with {}: {}",
            words.join(" "),
            said.status,
            error.trim()
        );
        return Err(Failure::new(
            program,
            &what,
            "Read what it said, and run again once that is mended",
        ));
    }
    Ok(String::from_utf8_lossy(&said.stdout).trim().to_owned())
}
