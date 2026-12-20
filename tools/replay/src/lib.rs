// SPDX-License-Identifier: Apache-2.0
//! The referee: it reads the recorded answers of the engine that kinegraph replaces, which a folder holds under `vectors/`, asks this engine each recorded question through the slot of its set and call, and judges the folder and its lists.
//!
//! A case whose slot is not filled is open. A case that this engine answers as recorded stands in `passed.txt`, which only grows; one that it answers otherwise is named, with the reason, in `differences.toml`.

mod case;
mod compare;
mod finding;
mod folder;
mod git;
mod json;
mod line;
mod lists;
mod settle;
mod slots;

use std::io::{self, Write};
use std::path::Path;

pub use case::Type;
pub use json::Json;
pub use slots::{Answer, Returned, Slot, Slots, engine};

use compare::Verdict;
use lists::{differences, passed};

/// What the program does, as its words ask for it.
const USAGE: &str = "replay check <folder>  # judges the folder: its vectors and its lists
replay write <folder>  # adds to `passed.txt` each case that is answered as recorded";

/// The exit of a run that found a fault.
const FOUND: u8 = 1;

/// The exit of a run that could not judge.
const UNJUDGED: u8 = 2;

/// Does what `words` ask for, asking each case of the folder through `slots`: writes each finding to `out`, and to `err` what it read. Returns the exit: 0 where it found nothing, 1 where it found a fault, and 2 where it could not judge, or could not write `passed.txt`, which it says on `err`.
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
    let read = match folder::read(root) {
        Ok(read) => read,
        Err(unjudged) => {
            writeln!(err, "replay: {unjudged}")?;
            return Ok(UNJUDGED);
        }
    };
    let judged: Vec<_> = read
        .cases
        .into_iter()
        .map(|recorded| {
            let verdict = compare::verdict(&recorded.case, slots);
            (recorded, verdict)
        })
        .collect();
    if verb == "write" {
        let (held, new) = match passed::write(root, &judged) {
            Ok(written) => written,
            Err(unjudged) => {
                writeln!(err, "replay: {unjudged}")?;
                return Ok(UNJUDGED);
            }
        };
        writeln!(
            err,
            "replay: `{}` holds {held} ids, {new} of them new",
            passed::NAME
        )?;
        return Ok(0);
    }
    let base = match git::at_base(root, passed::NAME) {
        Ok(base) => base,
        Err(unjudged) => {
            writeln!(err, "replay: {unjudged}")?;
            return Ok(UNJUDGED);
        }
    };
    let mut findings = read.findings;
    let (wrong, left) = passed::check(root, &judged, &base);
    findings.extend(wrong);
    findings.extend(differences::check(root, &judged));
    for finding in &findings {
        writeln!(out, "{finding}")?;
    }
    for id in &left {
        writeln!(err, "replay: {id}")?;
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
