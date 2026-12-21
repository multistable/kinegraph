// SPDX-License-Identifier: Apache-2.0
//! The referee: it reads the recorded answers of the engine that kinegraph replaces, which a folder holds under `vectors/`, asks this engine each recorded question through the slot of its set and call, and judges the folder and its lists.
//!
//! A case whose slot is not filled is open. A case that this engine answers as recorded stands in `passed.txt`, which only grows; one that it answers otherwise is named, with the reason, in `differences.toml`. A row of the recorded lists under `lists/` is open until `closed.toml` names what holds it, and `write` makes a table of each list that says which rows are closed.

mod case;
mod compare;
mod finding;
mod folder;
mod git;
mod json;
mod line;
mod lists;
mod rows;
mod settle;
mod slots;

use std::io::{self, Write};
use std::path::Path;

pub use case::Type;
pub use json::Json;
pub use slots::{Answer, Returned, Slot, Slots, engine};

use compare::Verdict;
use finding::Finding;
use folder::{Recorded, Unjudged};
use lists::closed::{self, Entry};
use lists::{differences, passed};
use rows::{Listed, tables};

/// What the program does, as its words ask for it.
const USAGE: &str = "replay check <folder>  # judges the folder: its vectors, its lists and its tables
replay write <folder>  # adds to `passed.txt` each case that is answered as recorded, and writes the tables";

/// The exit of a run that found a fault.
const FOUND: u8 = 1;

/// The exit of a run that could not judge.
const UNJUDGED: u8 = 2;

/// Does what `words` ask for, asking each case of the folder through `slots`: writes each finding to `out`, and to `err` what it read. Returns the exit: for `check`, 0 where it found nothing and 1 where it found a fault. `write` judges only what it writes from, the recorded lists and `closed.toml`: where one of them is out of its form it writes nothing, prints each finding of what it read, and returns 1; otherwise 0 once it has written, whatever else `check` refuses. Either returns 2 where it could not judge, or could not write a file of the folder, which it says on `err`.
///
/// # Errors
///
/// Where `out` or `err` cannot be written; never for a file of the folder.
pub fn run(
    words: &[String],
    slots: Slots<'_>,
    out: &mut impl Write,
    err: &mut impl Write,
) -> io::Result<u8> {
    let [verb, root] = words else {
        writeln!(
            err,
            "replay: the words ask for nothing that it does. It does:\n{USAGE}"
        )?;
        return Ok(UNJUDGED);
    };
    if verb != "check" && verb != "write" {
        writeln!(
            err,
            "replay: `{verb}` is no command of it. It does:\n{USAGE}"
        )?;
        return Ok(UNJUDGED);
    }
    let root = Path::new(root);
    let (cases, held) = match read(root) {
        Ok(read) => read,
        Err(unjudged) => {
            writeln!(err, "replay: {unjudged}")?;
            return Ok(UNJUDGED);
        }
    };
    let judged: Vec<_> = cases
        .into_iter()
        .map(|recorded| {
            let verdict = compare::verdict(&recorded.case, slots);
            (recorded, verdict)
        })
        .collect();
    if verb == "write" {
        write(root, &held, &judged, out, err)
    } else {
        check(root, held, &judged, out, err)
    }
}

/// What the folder holds beside its cases, read, with what is wrong with all that it holds.
struct Held {
    /// The rows of the recorded lists.
    listed: Vec<Listed>,
    /// The entries of `closed.toml` whose form holds.
    entries: Vec<Entry>,
    /// What is wrong with the vectors, the lists and the rows.
    findings: Vec<Finding>,
    /// Whether the rows and `closed.toml` were read whole, so that the tables can be made of them.
    whole: bool,
}

/// Returns the cases of the folder `root`, and what it holds beside them.
fn read(root: &Path) -> Result<(Vec<Recorded>, Held), Unjudged> {
    let read = folder::read(root)?;
    let (listed, rows) = rows::read(root)?;
    let (entries, closed) = closed::read(root)?;
    let whole = rows.is_empty() && closed.is_empty();
    let mut findings = read.findings;
    findings.extend(rows);
    findings.extend(closed);
    let held = Held {
        listed,
        entries,
        findings,
        whole,
    };
    Ok((read.cases, held))
}

/// Writes `passed.txt` and the tables, where the rows and `closed.toml` were read whole; else prints what is wrong with them.
fn write(
    root: &Path,
    held: &Held,
    judged: &[(Recorded, Verdict)],
    out: &mut impl Write,
    err: &mut impl Write,
) -> io::Result<u8> {
    if !held.whole {
        for finding in &held.findings {
            writeln!(out, "{finding}")?;
        }
        writeln!(
            err,
            "replay: nothing is written, since the recorded lists or `{}` are not of their form",
            closed::NAME
        )?;
        return Ok(FOUND);
    }
    let written = passed::write(root, judged).and_then(|(ids, new)| {
        let made = tables::write(root, &held.listed, &closed::held(&held.entries))?;
        Ok((ids, new, made))
    });
    let (ids, new, made) = match written {
        Ok(written) => written,
        Err(unjudged) => {
            writeln!(err, "replay: {unjudged}")?;
            return Ok(UNJUDGED);
        }
    };
    let also = if made == 0 {
        ""
    } else {
        "; the table of each recorded list is written"
    };
    writeln!(
        err,
        "replay: `{}` holds {ids} ids, {new} of them new{also}",
        passed::NAME
    )?;
    Ok(0)
}

/// Judges the folder `root`, against what git says of its base and its repository.
fn check(
    root: &Path,
    held: Held,
    judged: &[(Recorded, Verdict)],
    out: &mut impl Write,
    err: &mut impl Write,
) -> io::Result<u8> {
    let known = git::at_base(root, passed::NAME).and_then(|base| {
        let repository = git::repository(root)?;
        Ok((base, repository))
    });
    let (base, repository) = match known {
        Ok(known) => known,
        Err(unjudged) => {
            writeln!(err, "replay: {unjudged}")?;
            return Ok(UNJUDGED);
        }
    };
    let mut findings = held.findings;
    let (wrong, left) = passed::check(root, judged, &base);
    findings.extend(wrong);
    findings.extend(differences::check(root, judged));
    findings.extend(closed::check(
        root,
        &held.entries,
        &held.listed,
        &repository,
    ));
    let closed = closed::held(&held.entries);
    if held.whole {
        findings.extend(tables::check(root, &held.listed, &closed));
    }
    for finding in &findings {
        writeln!(out, "{finding}")?;
    }
    for id in &left {
        writeln!(err, "replay: {id}")?;
    }
    let rows: Vec<_> = held.listed.iter().flat_map(|listed| &listed.rows).collect();
    if !rows.is_empty() {
        let closed = rows
            .iter()
            .filter(|row| closed.contains_key(&(row.kind.as_str(), row.id.as_str())))
            .count();
        writeln!(
            err,
            "replay: {} rows: {closed} closed, {} open",
            rows.len(),
            rows.len() - closed
        )?;
    }
    let count =
        |wanted: fn(&Verdict) -> bool| judged.iter().filter(|(_, verdict)| wanted(verdict)).count();
    writeln!(
        err,
        "replay: {} cases: {} equal, {} unequal, {} open",
        judged.len(),
        count(|verdict| matches!(verdict, Verdict::Equal)),
        count(|verdict| matches!(verdict, Verdict::Unequal(_))),
        count(|verdict| matches!(verdict, Verdict::Open)),
    )?;
    Ok(if findings.is_empty() { 0 } else { FOUND })
}
