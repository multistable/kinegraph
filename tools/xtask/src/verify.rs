// SPDX-License-Identifier: Apache-2.0
//! Runs the members' checks, and says what they found.
//!
//! The members run at once, and the commands of a member one after another, in the order of `members.toml`. Findings go to standard output. Standard error holds what else a person wants to know: what each command came to, each tool that failed, and the sum.

use std::ffi::OsStr;
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};
use std::time::Instant;

use crate::UNJUDGED;
use crate::asked::Verify;
use crate::finding::{Failure, Finding, Form, sentence};
use crate::members::{self, Check, Kind, Member};
use crate::pins;
use crate::reports::Told;
use crate::tool::{self, Ran};

/// How many findings are printed in words.
const SHOWN: usize = 50;

/// The file that holds every finding of the last run, each as a JSON line, from the root.
const FINDINGS: &str = "target/xtask/findings.jsonl";

/// What one command came to.
struct Ended {
    /// Its member and its own name, such as `crates/clippy`.
    name: String,
    /// How many seconds it took.
    took: f64,
    /// What it found, or why it could not judge.
    judged: Result<Vec<Finding>, Failure>,
}

/// Runs the checks that are asked for, writes what they found, and returns the exit: 1 for any finding, else 2 for any tool that failed, else 0.
pub(crate) fn run(asked: &Verify, out: &mut impl Write, err: &mut impl Write) -> io::Result<u8> {
    let chosen = members::root().and_then(|root| {
        let members = members::chosen(&root, asked.member.as_deref())?;
        Ok((root, members))
    });
    let (root, members) = match chosen {
        Ok(chosen) => chosen,
        Err(refused) => return writeln!(err, "xtask: {}", sentence(&refused)).map(|()| UNJUDGED),
    };
    if !members
        .iter()
        .any(|(_, of)| owed(of, asked).next().is_some())
    {
        let why = "nothing was checked: `--fast` leaves out every check that was asked for";
        return writeln!(err, "xtask: {}", sentence(why)).map(|()| UNJUDGED);
    }
    let path = match pins::path(&root) {
        Ok(path) => path,
        Err(failure) => return writeln!(err, "{}", failure.print(asked.form)).map(|()| UNJUDGED),
    };
    // Read before any command runs. Rust's tests build the tool again, and Linux no longer says where a running program came from once another file stands in its place.
    let own = std::env::current_exe().unwrap_or_else(|_| "xtask".into());
    let (ended, took) = timed(|| ran((&root, &path, &own), &members, asked));
    let (mut findings, mut failures, commands) = (Vec::new(), Vec::new(), ended.len());
    for Ended { name, took, judged } in ended {
        let came_to = match &judged {
            Ok(found) => count(found.len(), "finding"),
            Err(_) => "a failed tool".to_owned(),
        };
        // A tool can name one fault, and stop at another that no reader knows.
        let more = match &judged {
            Ok(found) if !found.is_empty() => format!("; `{}` may hold more", tool::log(&name)),
            _ => String::new(),
        };
        writeln!(err, "note: {name}: {came_to}, {took:.1} s{more}")?;
        match judged {
            Ok(found) => findings.extend(found),
            Err(failure) => failures.push(failure),
        }
    }
    // Of the checks that meet one fault, the first in the file's order says what to do.
    findings.sort_by(|a, b| a.fault().cmp(&b.fault()));
    findings.dedup_by(|b, a| a.fault() == b.fault());
    let all = findings.len();
    // Every finding as a JSON line, written again each run, so that what a rule catches can be counted.
    let mut lines = String::new();
    for finding in &findings {
        lines += &(finding.print(Form::Json)? + "\n");
    }
    let written = std::fs::create_dir_all(root.join("target/xtask"));
    if let Err(error) = written.and_then(|()| std::fs::write(root.join(FINDINGS), lines)) {
        writeln!(err, "note: `{FINDINGS}` cannot be written: {error}")?;
    }
    if asked.form == Form::Text {
        findings.truncate(SHOWN);
    }
    for finding in &findings {
        writeln!(out, "{}", finding.print(asked.form)?)?;
    }
    if let more @ 1.. = all - findings.len() {
        writeln!(err, "note: {more} more; `--format json` prints every one")?;
    }
    for failure in &failures {
        writeln!(err, "{}", failure.print(asked.form))?;
    }
    let found = count(all, "finding");
    let failed = count(failures.len(), "failed tool");
    let commands = count(commands, "command");
    let of: Vec<&str> = members.iter().map(|(name, _)| name.as_str()).collect();
    let (of, kinds) = (of.join(", "), if asked.fast { "lints" } else { "checks" });
    writeln!(
        err,
        "verify: {found} and {failed} in {commands}, the {kinds} of {of}, {took:.1} s"
    )?;
    Ok(match (findings.is_empty(), failures.is_empty()) {
        (false, _) => 1,
        (true, false) => UNJUDGED,
        (true, true) => 0,
    })
}

/// Returns the checks of a member that are asked for.
fn owed<'a>(of: &'a Member, asked: &Verify) -> impl Iterator<Item = &'a (String, Check)> {
    let fast = asked.fast;
    let checks = of.check.iter();
    checks.filter(move |(_, check)| !fast || check.kind == Kind::Lint)
}

/// Makes each member's packages ready in turn, since two installs that stage one package in one store at once can each remove what the other wrote; then runs the checks of the members that are ready, at once. Returns what each command came to.
fn ran(place: (&Path, &OsStr, &Path), members: &[(String, Member)], asked: &Verify) -> Vec<Ended> {
    let prepared: Vec<Vec<Ended>> = members
        .iter()
        .map(|(name, of)| {
            commands(
                place,
                name,
                of.prepare
                    .iter()
                    .map(|run| ("prepare", run, None))
                    .collect(),
            )
        })
        .collect();
    let ready: Vec<&(String, Member)> = members
        .iter()
        .zip(&prepared)
        .filter(|(_, ended)| ended.iter().all(|one| one.judged.is_ok()))
        .map(|(member, _)| member)
        .collect();
    let run = |(name, of): &&(String, Member)| {
        let checks = owed(of, asked).map(|(own, check)| (own.as_str(), &check.run, Some(check)));
        commands(place, name, checks.collect())
    };
    let checked = tool::at_once(&ready, run);
    prepared.into_iter().chain(checked).flatten().collect()
}

/// Runs `listed`, the commands of one member, and returns what each came to. A `prepare` that fails stops the rest.
fn commands(
    place: (&Path, &OsStr, &Path),
    member: &str,
    listed: Vec<(&str, &String, Option<&Check>)>,
) -> Vec<Ended> {
    let mut all = Vec::new();
    for (own, run, check) in listed {
        let name = format!("{member}/{own}");
        let (judged, took) = timed(|| {
            let printed = match tool::run(place, &name, run, check.and_then(|check| check.limit))? {
                Ran::Content => return Ok(Vec::new()),
                Ran::Printed(printed) => printed,
                Ran::Stopped(limit, last) => {
                    return Ok(vec![stopped((member, own), run, check, (limit, &last))]);
                }
            };
            let found: Vec<Finding> = check.map_or_else(Vec::new, |check| {
                let told = check.report.read(&printed).into_iter();
                told.map(|told| finding(place.0, (member, own), check, told))
                    .collect()
            });
            if found.is_empty() {
                Err(printed.unread)
            } else {
                Ok(found)
            }
        });
        let unready = check.is_none() && judged.is_err();
        all.push(Ended { name, took, judged });
        if unready {
            break;
        }
    }
    all
}

/// Returns the finding of a check that ran for its `limit` and was stopped, with the `last` lines that it printed.
fn stopped(
    (member, name): (&str, &str),
    run: &str,
    check: Option<&Check>,
    (limit, last): (u64, &str),
) -> Finding {
    let log = tool::log(&format!("{member}/{name}"));
    Finding {
        path: check
            .and_then(|check| check.at.clone())
            .unwrap_or_else(|| member.to_owned()),
        line: 1,
        rule: "limit".to_owned(),
        message: format!(
            "`{run}` ran for its limit of {limit} s, and was stopped. The last lines that it printed: {last}."
        ),
        fix: format!(
            "Read `{log}` for what waits without end, and correct it; raise the check's `limit` in `members.toml` only where it needs more time."
        ),
    }
}

/// Returns the finding of what a tool said: its place from the root, and the member's folder and the check's fix where the tool names none.
fn finding(root: &Path, (member, name): (&str, &str), check: &Check, told: Told) -> Finding {
    let at = check.at.as_deref();
    let (path, line) = match told.place {
        Some((path, line)) => (placed(root, at.unwrap_or_default(), &path), line.max(1)),
        None => (at.unwrap_or(member).to_owned(), 1),
    };
    let rule = told.rule.unwrap_or_else(|| match check.kind {
        Kind::Lint => name.to_owned(),
        Kind::Test => "test".to_owned(),
    });
    let code = rule.split_once('/').map_or(&*rule, |(_, code)| code);
    let fix = sentence(
        &told
            .fix
            .unwrap_or_else(|| check.fix.replace("{code}", code)),
    );
    let message = sentence(&told.message);
    Finding {
        path,
        line,
        rule,
        message,
        fix,
    }
}

/// Returns the path that a tool printed as it stands from the root. The tool gives it whole, or from the folder `at`. A Python module that is a folder has its own file in it.
fn placed(root: &Path, at: &str, printed: &str) -> String {
    let mut whole = PathBuf::new();
    for part in root.join(at).join(printed).components() {
        if part == Component::ParentDir {
            whole.pop();
        } else {
            whole.push(part);
        }
    }
    let package = whole.with_extension("").join("__init__.py");
    if package.is_file() {
        whole = package;
    }
    let from_root = whole.strip_prefix(root).unwrap_or(&whole);
    from_root.to_string_lossy().replace('\\', "/")
}

/// Returns a number of things, in words.
fn count(number: usize, thing: &str) -> String {
    match number {
        0 => format!("no {thing}"),
        1 => format!("1 {thing}"),
        _ => format!("{number} {thing}s"),
    }
}

/// Does `work`, and returns how many seconds it took.
#[expect(
    clippy::disallowed_methods,
    reason = "the time is shown, and decides nothing"
)]
fn timed<T>(work: impl FnOnce() -> T) -> (T, f64) {
    let start = Instant::now();
    let done = work();
    (done, start.elapsed().as_secs_f64())
}
