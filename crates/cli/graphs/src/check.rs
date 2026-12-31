// SPDX-License-Identifier: Apache-2.0
//! `check [<path>...]`: each document that the leaf is given, checked where it is, beside the lock file of its own folder (command line §8, document §7, manifest §5).
//!
//! It reads first, and judges after (command line §8): each path in the order given, and of each the documents that it gives, each followed, where it is the first of its folder, by that folder's lock file, before the next path is taken: two paths give one document where the system resolves both to one path, through a symbolic link or `..` too, and a document is read at its path so resolved, whichever path gave it, and its own folder is the folder of that path, by which its lock file is read once and at which it stands; the first that is refused, in that order, refuses the invocation, as `no_file`, `read_refused` or `file_unreadable`, with its path as the system resolves it (command line §5). A folder that holds no lock file has none, and its documents are checked beside none. Then the check parses each lock file once, and each document, and checks each document that it parsed beside its folder's lock file where the check took that lock file. Every finding, of a document or of a lock file, stands in `document_refused`, file by file in the order of the files' paths as text, and in one file in the check's order (types §3); each finding's `file` is its file's path as the system resolves it, carried as `no_file` carries a path.

use std::num::NonZeroU32;
use std::path::{Path, PathBuf};

use check::{Graph, LockFile, Manifest, Parsed, Shape, check, check_lock_file, parse};
use cli_project::{DOCUMENT_ENDING, Lock, lock_beside};
use cli_runtime::{Expected, NotText, cut_path, file_text, path_judged, read_taken, same_file};
use graphs::Finding;
use output::{
    Asks, Checked, DocumentRefused, Effect, Lasting, Leaf as Fields, LeafError, NoFile, PROGRAM,
    ProgramReason, ProgramRefusal, ResultSchema,
};
use serde_json::{Map, Value, json};

use crate::kinds::held;

/// The leaf's path.
pub(crate) const PATH: &str = "check";

/// The kind of the trigger that takes a start by name (starts §1).
const ON_START: &str = "on_start";

/// How long the leaf may take, in whole seconds: it reads its files and checks them, and asks nothing.
const TIMEOUT: NonZeroU32 = match NonZeroU32::new(60) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// Returns what the leaf's description is made from.
pub(crate) fn described() -> Fields {
    let parameters = json!({
        "type": "object",
        "properties": {
            "path": {
                "type": "array",
                "items": {"type": "string", "minLength": 1},
                "description": "The paths to check, one for each path given, none empty: a file is a document whatever its name, and of a folder its files whose names end in `.workflow.json`. Given none, the folder in which the program was started.",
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
        ProgramReason::DocumentRefused,
    ];
    Fields {
        path: PATH.to_owned(),
        description: "Check each document that it is given, where it is.".to_owned(),
        template: format!("{PROGRAM} {PATH} [<path>...]"),
        parameters: parameters.as_object().cloned().unwrap_or_default(),
        examples: vec![
            format!("{PROGRAM} {PATH}"),
            format!("{PROGRAM} {PATH} refunds"),
            format!("{PROGRAM} {PATH} refunds/refunds.workflow.json"),
        ],
        effect: Effect::Read,
        untrusted: false,
        asks: Asks::NoServer,
        lasting: Lasting::Finishes {
            result: ResultSchema::of::<Checked>(),
            timeout_seconds: TIMEOUT,
        },
        errors: errors.into_iter().map(LeafError::Program).collect(),
    }
}

/// Returns the value of the leaf's argument of `member` that `value` gives, as the reader judges it: a path as it is written, where it is not empty, by the rule that `test` shares.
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

/// A document, read.
struct Document {
    /// Its path as the system resolves it.
    path: PathBuf,
    /// Its text.
    text: String,
    /// The place, among the lock files read, of its folder's.
    lock_file: usize,
}

/// What `check` of one folder gives a leaf that deploys the folder: each of its documents as the check read it, in the order of the files' names, and the manifests of the kinds that those documents name, each once, as the folder's lock file holds it (command line §8).
#[derive(Clone, Debug, PartialEq)]
pub struct CheckedFolder {
    /// Each document, as the check read it.
    pub documents: Vec<Map<String, Value>>,
    /// The manifests of the kinds that the documents name and that are not kinegraph's own, each once, as the folder's own lock file writes it, in the order in which the documents name them, and of one document by kind and then by version; a kind that the folder's lock file does not hold has none.
    pub manifests: Vec<Map<String, Value>>,
    /// The name of the workflow of the first document, in the order of the files' names, that has exactly one trigger that takes a start by name, `on_start` (starts §1); none where no document's has.
    pub started: Option<String>,
}

/// What a scenario says of a node of a document that the check passes, by the node's kind (scenario §2): what a run that starts from it takes for its input, where it is a trigger, or whose stand-in it takes, where it takes one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeWork {
    /// A trigger, from which a run starts.
    Trigger {
        /// Whether it makes the run's input from its event by an `input_mapping`; where it does not, the event is the input (document §5).
        maps: bool,
    },
    /// An effect, whose stand-in is an answer for its attempts.
    Effect,
    /// A process, whose stand-in is what its firing emits. This build's check takes a mounted process, and no kind of one that takes turns.
    Process,
    /// A call, whose stand-in is what the called run emits. This build's check takes no `call`, and so gives this of no node.
    Call,
    /// Work that the machine does itself, or, of a receive, none: such a node takes no stand-in.
    Own,
}

/// What the check of some paths made, none of which it refused.
struct Checks {
    /// Each document as the check parsed it, with its graph, in the order read.
    graphs: Vec<(Parsed, Graph)>,
    /// Each lock file that the check read and took, with its folder as the system resolves it.
    locks: Vec<(PathBuf, LockFile)>,
}

/// Returns what the leaf gives when it runs with `args`, a relative path read from the folder that `folder` gives: how many documents it checked, none of which the check refused.
///
/// # Errors
///
/// What it met as it read, of the first path, document or lock file that is refused; then `document_refused`, with every finding of the documents and their lock files.
pub(crate) fn ran(
    args: &Map<String, Value>,
    folder: &dyn Fn() -> Option<PathBuf>,
) -> Result<Checked, ProgramRefusal> {
    let paths: Vec<PathBuf> =
        (args.get("path").and_then(Value::as_array)).map_or_default(|paths| {
            paths
                .iter()
                .filter_map(Value::as_str)
                .map(PathBuf::from)
                .collect()
        });
    let checked = checked(&paths, folder)?;
    // `read_taken` refuses as `no_file` a path of which it takes no file, so the check has one document at least: none is that refusal, of the first path, which no input is known to reach.
    let documents = NonZeroU32::new(counted(checked.graphs.len())).ok_or_else(|| {
        let first = paths.first().map_or(Path::new("."), PathBuf::as_path);
        ProgramRefusal::NoFile(NoFile {
            path: cut_path(first),
        })
    })?;
    Ok(Checked { documents })
}

/// Returns what `check` of `folder`, a folder as the system resolves it, gives: as `check` given that folder alone reads and judges it, each document as the check read it, beside its own folder's lock file, and the manifests of the kinds that the documents name, each once, as the lock file of `folder` itself holds it, which is read once, with the check's, where a document of the folder stands in it.
///
/// # Errors
///
/// What `check` of the folder would be refused as: what it met as it read, then `document_refused`; and the folder's own lock file, where no document of the check read it, refused as the check refuses one.
pub fn checked_folder(folder: &Path) -> Result<CheckedFolder, ProgramRefusal> {
    let Checks { graphs, locks } = checked(&[folder.to_owned()], &|| None)?;
    let own = same_file(folder);
    let lock_file = match locks.into_iter().find(|(at, _)| *at == own) {
        Some((_, lock_file)) => lock_file,
        None => held(&own)?,
    };
    let mut named: Vec<&Manifest> = Vec::new();
    for (_, graph) in &graphs {
        for manifest in graph.manifests() {
            let held = lock_file.manifest(manifest.kind(), manifest.version());
            let held = held.filter(|held| {
                !named
                    .iter()
                    .any(|one| one.kind_and_version() == held.kind_and_version())
            });
            named.extend(held);
        }
    }
    Ok(CheckedFolder {
        documents: (graphs.iter())
            .filter_map(|(parsed, _)| parsed.value().as_object().cloned())
            .collect(),
        manifests: (named.into_iter())
            .map(|manifest| manifest.written().clone())
            .collect(),
        started: (graphs.iter())
            .map(|(_, graph)| graph)
            .find(|graph| {
                graph
                    .triggers()
                    .filter(|node| node.kind().0 == ON_START)
                    .count()
                    == 1
            })
            .map(|graph| graph.name().as_str().to_owned()),
    })
}

/// Returns the nodes of the document at `path`, a file, in the document's order, each by its id with what a scenario says of it, as `check` given that file alone reads and judges it, beside its own folder's lock file.
///
/// # Errors
///
/// What `check` of the file would be refused as: what it met as it read, then `document_refused`, with every finding of the document and of the lock file beside it.
pub fn checked_nodes(path: &Path) -> Result<Vec<(String, NodeWork)>, ProgramRefusal> {
    let Checks { graphs, locks: _ } = checked(&[path.to_owned()], &|| None)?;
    let nodes = graphs.iter().flat_map(|(_, graph)| graph.nodes());
    let nodes = nodes.map(|node| {
        let work = match node.shape() {
            Shape::Trigger(trigger) => NodeWork::Trigger {
                maps: trigger.input_mapping().is_some(),
            },
            Shape::Effect(_) => NodeWork::Effect,
            Shape::Mounted(_) => NodeWork::Process,
            Shape::Transform(_) | Shape::Choice(_) | Shape::Wait(_) | Shape::Receive(_) => {
                NodeWork::Own
            }
        };
        (node.id().0.clone(), work)
    });
    Ok(nodes.collect())
}

/// Returns each document of `paths`, a relative path read from the folder that `folder` gives, as the check parsed it, with its graph, in the order read, none of which the check refused; and each lock file that the check read and took, with its folder as the system resolves it.
///
/// # Errors
///
/// What it met as it read, of the first path, document or lock file that is refused; then `document_refused`, with every finding of the documents and their lock files.
fn checked(
    paths: &[PathBuf],
    folder: &dyn Fn() -> Option<PathBuf>,
) -> Result<Checks, ProgramRefusal> {
    let mut locks: Vec<Lock> = Vec::new();
    let mut documents = Vec::new();
    read_taken(paths, DOCUMENT_ENDING, folder, &mut |given| {
        let file = same_file(given);
        let text = file_text(&file)?;
        let lock_file = lock_beside(&file, &mut locks)?;
        documents.push(Document {
            path: file,
            text,
            lock_file,
        });
        Ok(())
    })
    .map_err(NotText::refusal)?;
    let (graphs, taken) = judged(&documents, &locks).map_err(|findings| {
        ProgramRefusal::DocumentRefused(DocumentRefused {
            count: counted(findings.len()),
            findings,
        })
    })?;
    let read = (locks.into_iter().zip(taken))
        .filter_map(|(lock, lock_file)| Some((lock.folder, lock_file?)))
        .collect();
    Ok(Checks {
        graphs,
        locks: read,
    })
}

/// Returns each of `documents`, parsed, with the graph that the check made of it beside its folder's lock file, in their order, and each of `locks` as the check took it, in theirs, where the check refused none of them.
///
/// # Errors
///
/// Every finding of `documents` and of their `locks`: of parsing each lock file once, and each document, then of checking each document beside its folder's lock file where the check took it; file by file, in the order of their paths as the system resolves them, as text, and in one file in the check's order. Each finding's `file` is its file's path, carried as a line carries a path.
#[expect(
    clippy::type_complexity,
    reason = "the two lists that the check makes, each named where it is read"
)]
fn judged(
    documents: &[Document],
    locks: &[Lock],
) -> Result<(Vec<(Parsed, Graph)>, Vec<Option<LockFile>>), Vec<Finding>> {
    let mut files: Vec<(&Path, Vec<Finding>)> = Vec::new();
    let mut graphs = Vec::new();
    let taken: Vec<Option<LockFile>> = (locks.iter())
        .map(|lock| {
            let Some(text) = &lock.text else {
                return Some(LockFile::empty());
            };
            let file = cut_path(&lock.path);
            match parse(text, Some(&file)).and_then(|parsed| check_lock_file(&parsed)) {
                Ok(lock_file) => Some(lock_file),
                Err(found) => {
                    files.push((&lock.path, found));
                    None
                }
            }
        })
        .collect();
    for document in documents {
        let lock_file = taken.get(document.lock_file).and_then(Option::as_ref);
        let file = cut_path(&document.path);
        let found = match (parse(&document.text, Some(&file)), lock_file) {
            (Ok(parsed), Some(lock_file)) => match check(&parsed, lock_file) {
                Ok(graph) => {
                    graphs.push((parsed, graph));
                    Vec::new()
                }
                Err(found) => found,
            },
            (Ok(_), None) => Vec::new(),
            (Err(found), _) => found,
        };
        files.push((&document.path, found));
    }
    files.sort_by(|(one, _), (other, _)| {
        one.as_os_str()
            .as_encoded_bytes()
            .cmp(other.as_os_str().as_encoded_bytes())
    });
    let findings: Vec<Finding> = files.into_iter().flat_map(|(_, found)| found).collect();
    if findings.is_empty() {
        Ok((graphs, taken))
    } else {
        Err(findings)
    }
}

/// Returns `count` as a published count, the most that 32 bits hold where it is more.
fn counted(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}
