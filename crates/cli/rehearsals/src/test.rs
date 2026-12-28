// SPDX-License-Identifier: Apache-2.0
//! `test [<path>...]`: each scenario that the leaf is given, rehearsed where it is, against the document that it names (command line §8, scenario §1, §6).
//!
//! It reads first, and judges after (command line §8): each path in the order given, and of each the scenarios that it gives, by the rule of the runtime that `check` shares; the first that is refused, in that order, refuses the invocation, as `no_file`, `read_refused` or `file_unreadable` (command line §5). Then, scenario by scenario in the order taken, each is read (scenario §6 item 1); its document, its `document` joined to the scenario's own folder, the folder of its path as the system resolves it, is read, and where it gives no text the scenario's refusal says `document_unreadable`; the lock file of the document's own folder, the folder of the document's path as the system resolves it, is read once for each such folder, a folder that holds none having none; and the scenario is held to its document beside that lock file (items 2 to 5). A lock file that stands there and gives no text refuses the invocation where it is met, before any scenario is said not to fit. Every scenario that does not fit stands in `scenario_refused`, by its file, with its name where one was read; then each that fits is rehearsed, and every one that does not pass stands in `not_passed`, by its file, without its record. Each file is its path as the system resolves it, carried as a line carries a path.
//!
//! Where every scenario passed, and the leaf worked on one folder, the one path that it was given where that path names a folder, or, given no path, the folder in which the program was started, and that folder holds the project file (project §1), its next action is `kinegraph dev` of that folder, as the system resolves it, as one shell word, as `init` writes it; it is left out where the folder's path is no UTF-8 text, since a next action runs as it is written. A file, or more than one path, gives no next action (command line §8).
//!
//! What this build does not carry out, and a fault of the program's own, are final where they are met, in the order of the scenarios: each is a [`NotTested`] that names the scenario's file and a place in the document as they are, and a fault's case in fixed words, with the node that it names, never a text that another part of the program or a library wrote. The program says it in its log, whose escaping keeps the line whole whatever a path or a place holds (security §4).

use std::fmt;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};

use cli_project::PROJECT_FILE;
use cli_runtime::{
    Expected, NotText, cut_path, file_text, path_judged, read_in_folder, read_taken, resolved,
    same_file, shell_word,
};
use output::{
    Asks, Effect, Lasting, Leaf as Fields, LeafError, NextAction, NotPassed, NotPassedScenario,
    PROGRAM, ProgramReason, ProgramRefusal, RefusedScenario, ResultSchema, ScenarioRefused, Tested,
};
use rehearsal::{Beside, Fault, Fitted, NotRead, NotRehearsed, Uncarried, fit, read, rehearse};
use rehearsals::{Rehearsed, ScenarioName, ScenarioRefusal};
use serde_json::{Map, Value, json};

/// The leaf's path.
pub(crate) const PATH: &str = "test";

/// How a scenario's name ends, by which the leaf takes it from a folder (project §1).
const ENDING: &str = ".scenario.json";

/// The name of the lock file in a document's own folder (manifest §5).
const LOCK_FILE: &str = "kinds.lock.json";

/// How long the leaf may take, in whole seconds: it reads its files and rehearses them, and asks nothing.
const TIMEOUT: NonZeroU32 = match NonZeroU32::new(60) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// Why `test` gives no result: its refusal, or what no reason names, which the program says on standard error and exits 1 by.
#[derive(Clone, Debug, PartialEq)]
pub enum NotTested {
    /// The leaf's refusal, of its own.
    Refused(ProgramRefusal),
    /// The scenario of `file`, or its graph, holds what this build does not carry out, each thing in the order that the rehearsal names them.
    NotCarriedOut {
        /// The scenario's file, as the system resolves it.
        file: PathBuf,
        /// What it holds that this build does not carry out.
        things: Vec<Uncarried>,
    },
    /// The program met a fault of its own as it read or rehearsed the scenario of `file`.
    Fault {
        /// The scenario's file, as the system resolves it.
        file: PathBuf,
        /// The fault.
        fault: Fault,
    },
}

impl fmt::Display for NotTested {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(refusal) => write!(
                formatter,
                "the leaf is refused as `{}`",
                refusal.reason().name()
            ),
            Self::NotCarriedOut { file, things } => {
                write!(
                    formatter,
                    "the scenario `{}` is not rehearsed, since it holds what this build does not carry out: ",
                    file.display()
                )?;
                for (index, thing) in things.iter().enumerate() {
                    if index > 0 {
                        formatter.write_str("; ")?;
                    }
                    match thing {
                        Uncarried::Graph(thing) => write!(formatter, "{thing}")?,
                        Uncarried::Arrival { at } => write!(formatter, "the arrival at `{at}`")?,
                    }
                }
                formatter.write_str(".")
            }
            Self::Fault { file, fault } => write!(
                formatter,
                "the program met a fault of its own as it read or rehearsed the scenario `{}`: {}",
                file.display(),
                Said(fault)
            ),
        }
    }
}

/// What the log says of a fault of the program's own: its case in fixed words, with the node that it names, and never a text that another part of the program or a library wrote (security §4).
struct Said<'f>(&'f Fault);

impl fmt::Display for Said<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Fault::SchemaUnread(_) => formatter.write_str("the scenario's schema was not read"),
            Fault::NotReadByItsType(_) => {
                formatter.write_str("a scenario that passes its schema was not read by its type")
            }
            Fault::NotMade(_) => formatter.write_str("an error that the engine makes was not made"),
            Fault::NotItsRevision => {
                formatter.write_str("the revision did not take its document's graph")
            }
            Fault::LeftOut => formatter.write_str("a word for a field left out was not read"),
            Fault::NotApplied(_) => formatter.write_str("the machine did not apply an occurrence"),
            Fault::NoAnswer { node } => {
                write!(
                    formatter,
                    "the stand-in of the node `{}` holds no answer",
                    node.0
                )
            }
            Fault::NothingDue => formatter.write_str("the run is live and nothing more is due"),
        }
    }
}

impl std::error::Error for NotTested {}

/// What `test` gave where every scenario passed: its result, and its next actions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Passed {
    /// The result: how many scenarios it rehearsed, each of which passed.
    pub result: Tested,
    /// The next actions: `kinegraph dev` of the one folder that the leaf worked on, where that folder is a project; or none.
    pub next_actions: Vec<NextAction>,
}

/// Returns what the leaf's description is made from.
pub(crate) fn described() -> Fields {
    let parameters = json!({
        "type": "object",
        "properties": {
            "path": {
                "type": "array",
                "items": {"type": "string", "minLength": 1},
                "description": "The paths to rehearse, one for each path given, none empty: a file is a scenario whatever its name, and of a folder its files whose names end in `.scenario.json`. Given none, the folder in which the program was started.",
            },
        },
        "additionalProperties": false,
    });
    let errors = [
        ProgramReason::UnknownOption,
        ProgramReason::InvalidVariable,
        ProgramReason::InvalidArgument,
        ProgramReason::NoFile,
        ProgramReason::ReadRefused,
        ProgramReason::FileUnreadable,
        ProgramReason::ScenarioRefused,
        ProgramReason::NotPassed,
    ];
    Fields {
        path: PATH.to_owned(),
        description:
            "Rehearse each scenario that it is given, where it is, against the document that it names."
                .to_owned(),
        template: format!("{PROGRAM} {PATH} [<path>...]"),
        parameters: parameters.as_object().cloned().unwrap_or_default(),
        examples: vec![
            format!("{PROGRAM} {PATH}"),
            format!("{PROGRAM} {PATH} refunds"),
            format!("{PROGRAM} {PATH} refunds/refunds.scenario.json"),
        ],
        effect: Effect::Read,
        untrusted: false,
        asks: Asks::NoServer,
        lasting: Lasting::Finishes {
            result: ResultSchema::of::<Tested>(),
            timeout_seconds: TIMEOUT,
        },
        errors: errors.into_iter().map(LeafError::Program).collect(),
    }
}

/// Returns the value of the leaf's argument of `member` that `value` gives, as the reader judges it: a path as it is written, where it is not empty, by the rule that `check` shares.
///
/// # Errors
///
/// What a path is to be, where `value` is empty.
pub(crate) fn form(member: &str, value: &str) -> Result<Value, Expected> {
    if member == "path" {
        return path_judged(value);
    }
    Ok(Value::String(value.to_owned()))
}

/// A scenario's file, read.
struct Taken {
    /// Its path as the system resolves it.
    file: PathBuf,
    /// Its text.
    text: String,
}

/// The lock file of a document's own folder, read once.
struct Lock {
    /// The folder, as the system resolves it.
    folder: PathBuf,
    /// Its text, or none where the folder holds no lock file.
    text: Option<String>,
}

/// A scenario that fits its document, by its file.
struct Fits {
    /// The scenario's file, as the system resolves it.
    file: PathBuf,
    /// The scenario, fitted to its document.
    fitted: Fitted,
}

/// Returns what the leaf gives when it runs with `args`, a relative path read from the folder that `folder` gives: how many scenarios it rehearsed, each of which passed, with `kinegraph dev` of the one folder that it worked on as its next action, where that folder is a project.
///
/// # Errors
///
/// [`NotTested::Refused`] with what it met as it read, of the first path or scenario that is refused; with a lock file that gives no text; with `scenario_refused`, of every scenario that does not fit; or with `not_passed`. [`NotTested::NotCarriedOut`] and [`NotTested::Fault`] of the first scenario that meets one.
pub(crate) fn ran(
    args: &Map<String, Value>,
    folder: &dyn Fn() -> Option<PathBuf>,
) -> Result<Passed, NotTested> {
    let paths: Vec<PathBuf> =
        (args.get("path").and_then(Value::as_array)).map_or_default(|paths| {
            paths
                .iter()
                .filter_map(Value::as_str)
                .map(PathBuf::from)
                .collect()
        });
    let mut taken = Vec::new();
    read_taken(&paths, ENDING, folder, &mut |given| take(given, &mut taken))
        .map_err(|not_text| NotTested::Refused(not_text.refusal()))?;
    let result = rehearsed(fitted(taken)?)?;
    let next_actions = worked_on(&paths, folder)
        .and_then(|worked_on| dev(&worked_on))
        .into_iter()
        .collect();
    Ok(Passed {
        result,
        next_actions,
    })
}

/// Returns the one folder that the leaf worked on, as the system resolves it, where it is a project (project §1): the one path of `paths` where it names a folder, or, of no path, the folder that `folder` gives, the one in which the program was started; none of more than one path, or of a path that holds no project file beneath it, as a file holds none.
fn worked_on(paths: &[PathBuf], folder: &dyn Fn() -> Option<PathBuf>) -> Option<PathBuf> {
    let worked_on = match paths {
        [] => folder()?,
        [one] => resolved(one, folder)?,
        [_, _, ..] => return None,
    };
    let worked_on = same_file(&worked_on);
    worked_on.join(PROJECT_FILE).is_file().then_some(worked_on)
}

/// Returns the next action of the project in `folder`, as the system resolves it: `kinegraph dev` of it, which serves it, in the words of `init`'s own; or none where `folder` is no UTF-8 text, since a next action runs as it is written, and one that cannot be written is left out (command line §2).
fn dev(folder: &Path) -> Option<NextAction> {
    let folder = shell_word(folder.to_str()?);
    Some(NextAction {
        command: format!("{PROGRAM} dev {folder}"),
        description: "Serve the project's folder on this machine while its author works on it."
            .to_owned(),
    })
}

/// Returns what `test` of `folder`, a folder as the system resolves it, gives, but that a folder that holds no scenario is not refused, and gives that it rehearsed none: how many scenarios it rehearsed, each of which passed (command line §8, of `releases plan` and `releases deploy`).
///
/// # Errors
///
/// What `test` of the folder would meet, but `no_file` of a folder that holds no scenario.
pub fn folder_tested(folder: &Path) -> Result<Tested, NotTested> {
    let mut taken = Vec::new();
    read_in_folder(folder, ENDING, &mut |given| take(given, &mut taken))
        .map_err(|not_text| NotTested::Refused(not_text.refusal()))?;
    rehearsed(fitted(taken)?)
}

/// Reads the scenario's file at `given`, at its path as the system resolves it, into `taken`.
///
/// # Errors
///
/// What the file's text met, where it gives none.
fn take(given: &Path, taken: &mut Vec<Taken>) -> Result<(), NotText> {
    let file = same_file(given);
    let text = file_text(&file)?;
    taken.push(Taken { file, text });
    Ok(())
}

/// Returns each of `taken` held to its document, in their order.
///
/// # Errors
///
/// [`NotTested::Refused`] with the refusal of a lock file that gives no text, the first met, or with `scenario_refused`, of every scenario that does not fit; and [`NotTested::Fault`] of the first scenario that meets one.
fn fitted(taken: Vec<Taken>) -> Result<Vec<Fits>, NotTested> {
    let mut locks: Vec<Lock> = Vec::new();
    let mut fits = Vec::new();
    let mut unfit = Vec::new();
    for Taken { file, text } in taken {
        let scenario = match read(&text) {
            Ok(scenario) => scenario,
            Err(NotRead::Refused(refusal)) => {
                unfit.push(refused(&file, None, refusal));
                continue;
            }
            Err(NotRead::Fault(fault)) => return Err(NotTested::Fault { file, fault }),
        };
        let name = scenario.name.clone();
        let document = own_folder(&file).join(&scenario.document);
        let document_text = file_text(&document).ok();
        let lock = match document_text {
            Some(_) => Some(lock_beside(&document, &mut locks).map_err(NotTested::Refused)?),
            None => None,
        };
        let beside = Beside {
            document: document_text.as_deref(),
            lock_file: (lock.and_then(|place| locks.get(place)))
                .and_then(|lock| lock.text.as_deref()),
        };
        match fit(scenario, beside) {
            Ok(fitted) => fits.push(Fits { file, fitted }),
            Err(NotRead::Refused(refusal)) => unfit.push(refused(&file, Some(name), refusal)),
            Err(NotRead::Fault(fault)) => return Err(NotTested::Fault { file, fault }),
        }
    }
    if unfit.is_empty() {
        return Ok(fits);
    }
    Err(NotTested::Refused(ProgramRefusal::ScenarioRefused(
        ScenarioRefused {
            count: counted(unfit.len()),
            scenarios: unfit,
        },
    )))
}

/// Returns how many of `fits` passed, once each is rehearsed, in their order.
///
/// # Errors
///
/// [`NotTested::Refused`] with `not_passed`, of every scenario that does not pass; and [`NotTested::NotCarriedOut`] or [`NotTested::Fault`] of the first scenario that meets one.
fn rehearsed(fits: Vec<Fits>) -> Result<Tested, NotTested> {
    let mut passed = 0;
    let mut not_passed = Vec::new();
    for Fits { file, fitted } in fits {
        match rehearse(&fitted) {
            Ok(rehearsed) if passes(&rehearsed) => passed += 1,
            Ok(rehearsed) => not_passed.push(NotPassedScenario::of(cut_path(&file), rehearsed)),
            Err(NotRehearsed::NotCarriedOut(things)) => {
                return Err(NotTested::NotCarriedOut { file, things });
            }
            Err(NotRehearsed::Fault(fault)) => return Err(NotTested::Fault { file, fault }),
        }
    }
    if not_passed.is_empty() {
        return Ok(Tested {
            passed: counted(passed),
        });
    }
    Err(NotTested::Refused(ProgramRefusal::NotPassed(NotPassed {
        passed: counted(passed),
        not_passed: counted(not_passed.len()),
        scenarios: not_passed,
    })))
}

/// Returns whether a scenario whose rehearsal gave `rehearsed` passes: its rehearsal stopped as `ended`, or as `waiting`, which this build does not write, and found no difference (scenario §6).
fn passes(rehearsed: &Rehearsed) -> bool {
    match rehearsed {
        Rehearsed::Ended {
            scenario: _,
            record: _,
            differences,
        } => differences.is_empty(),
        Rehearsed::Unanswered {
            scenario: _,
            node: _,
            record: _,
            differences: _,
        }
        | Rehearsed::Refused {
            scenario: _,
            refusal: _,
            differences: _,
        } => false,
    }
}

/// Returns the folder of `file`, a path as the system resolves it: its own folder.
fn own_folder(file: &Path) -> &Path {
    file.parent().unwrap_or(file)
}

/// Returns the place, among `locks`, of the lock file of `document`'s own folder, the folder of its path as the system resolves it, read where no document before it is of that folder.
///
/// # Errors
///
/// `read_refused` or `file_unreadable` of a lock file that stands there and is not read as text.
fn lock_beside(document: &Path, locks: &mut Vec<Lock>) -> Result<usize, ProgramRefusal> {
    let resolved = same_file(document);
    let folder = own_folder(&resolved).to_owned();
    if let Some(place) = locks.iter().position(|lock| lock.folder == folder) {
        return Ok(place);
    }
    let text = match file_text(&folder.join(LOCK_FILE)) {
        Ok(text) => Some(text),
        Err(NotText::NoFile(_)) => None,
        Err(not_text @ (NotText::ReadRefused(_) | NotText::Unreadable(_))) => {
            return Err(not_text.refusal());
        }
    };
    locks.push(Lock { folder, text });
    Ok(locks.len().saturating_sub(1))
}

/// Returns the entry of `scenario_refused` of the scenario of `file`, named `name` where one was read, refused for `refusal`'s reasons.
fn refused(file: &Path, name: Option<ScenarioName>, refusal: ScenarioRefusal) -> RefusedScenario {
    RefusedScenario {
        file: cut_path(file),
        name,
        reasons: refusal.reasons,
    }
}

/// Returns `count` as a published count, the most that 32 bits hold where it is more.
fn counted(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}
