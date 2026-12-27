// SPDX-License-Identifier: Apache-2.0
//! `check [<path>...]`: each document that the leaf is given, checked where it is, beside the lock file of its own folder (command line §8, document §7, manifest §5).
//!
//! It reads first, and judges after (command line §8): each path in the order given, and of each the documents that it gives, each followed, where it is the first of its folder, by that folder's lock file, before the next path is taken: two paths give one document where the system resolves both to one path, through a symbolic link or `..` too, and a document is read at its path so resolved, whichever path gave it, and its own folder is the folder of that path, by which its lock file is read once and at which it stands; the first that is refused, in that order, refuses the invocation, as `no_file`, `read_refused` or `file_unreadable`, with its path as the system resolves it (command line §5). A folder that holds no lock file has none, and its documents are checked beside none. Then the check parses each lock file once, and each document, and checks each document that it parsed beside its folder's lock file where the check took that lock file. Every finding, of a document or of a lock file, stands in `document_refused`, file by file in the order of the files' paths as text, and in one file in the check's order (types §3); each finding's `file` is its file's path as the system resolves it, carried as `no_file` carries a path.

use std::num::NonZeroU32;
use std::path::{Path, PathBuf};

use check::{Graph, LockFile, Manifest, Parsed, check, check_lock_file, parse};
use cli_runtime::{Expected, NotText, cut_path, file_text, path_judged, read_taken, same_file};
use graphs::Finding;
use output::{
    Asks, Checked, DocumentRefused, Effect, Lasting, Leaf as Fields, LeafError, PROGRAM,
    ProgramReason, ProgramRefusal, ResultSchema,
};
use serde_json::{Map, Value, json};

/// The leaf's path.
pub(crate) const PATH: &str = "check";

/// How a document's name ends, by which the leaf takes it from a folder (project §1).
const ENDING: &str = ".workflow.json";

/// The name of the lock file in a document's own folder (manifest §5).
const LOCK_FILE: &str = "kinds.lock.json";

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

/// The lock file of a folder, read.
struct Lock {
    /// The folder, as the system resolves it through each link and `..`, by which its lock file is read once however its documents' paths reach it.
    folder: PathBuf,
    /// The lock file's path as the system resolves it.
    path: PathBuf,
    /// Its text, or none where the folder holds no lock file.
    text: Option<String>,
}

/// What `check` of one folder gives a leaf that deploys the folder: each of its documents as the check read it, in the order of the files' names, and the manifests of the kinds that those documents name, each once, as the lock file holds it (command line §8).
#[derive(Clone, Debug, PartialEq)]
pub struct CheckedFolder {
    /// Each document, as the check read it.
    pub documents: Vec<Map<String, Value>>,
    /// The manifests of the kinds that the documents name and that are not kinegraph's own, each once, as written: the documents' in their order, and of one document by kind and then by version.
    pub manifests: Vec<Map<String, Value>>,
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
    Ok(Checked {
        documents: counted(checked.len()),
    })
}

/// Returns what `check` of `folder`, a folder as the system resolves it, gives: as `check` given that folder alone reads and judges it, each document as the check read it and the manifests of the kinds that the documents name, each once.
///
/// # Errors
///
/// What `check` of the folder would be refused as: what it met as it read, then `document_refused`.
pub fn checked_folder(folder: &Path) -> Result<CheckedFolder, ProgramRefusal> {
    let checked = checked(&[folder.to_owned()], &|| None)?;
    let mut manifests: Vec<&Manifest> = Vec::new();
    for (_, graph) in &checked {
        for manifest in graph.manifests() {
            if !manifests.contains(&manifest) {
                manifests.push(manifest);
            }
        }
    }
    Ok(CheckedFolder {
        documents: (checked.iter())
            .filter_map(|(parsed, _)| parsed.value().as_object().cloned())
            .collect(),
        manifests: manifests
            .into_iter()
            .map(|manifest| manifest.written().clone())
            .collect(),
    })
}

/// Returns each document of `paths`, a relative path read from the folder that `folder` gives, as the check parsed it, with its graph, in the order read, none of which the check refused.
///
/// # Errors
///
/// What it met as it read, of the first path, document or lock file that is refused; then `document_refused`, with every finding of the documents and their lock files.
fn checked(
    paths: &[PathBuf],
    folder: &dyn Fn() -> Option<PathBuf>,
) -> Result<Vec<(Parsed, Graph)>, ProgramRefusal> {
    let mut locks: Vec<Lock> = Vec::new();
    let mut documents = Vec::new();
    read_taken(paths, ENDING, folder, &mut |given| {
        let file = same_file(given);
        let text = file_text(&file)?;
        let lock_file = lock_of(&file, &mut locks)?;
        documents.push(Document {
            path: file,
            text,
            lock_file,
        });
        Ok(())
    })
    .map_err(NotText::refusal)?;
    judged(&documents, &locks).map_err(|findings| {
        ProgramRefusal::DocumentRefused(DocumentRefused {
            count: counted(findings.len()),
            findings,
        })
    })
}

/// Returns the place, among `locks`, of the lock file of `document`'s own folder, the folder of its path as the system resolves it, read at its path under that folder where no document before it is of that folder.
///
/// # Errors
///
/// `read_refused` or `file_unreadable` of a lock file that stands there and is not read as text.
fn lock_of(document: &Path, locks: &mut Vec<Lock>) -> Result<usize, NotText> {
    let folder = same_file(document.parent().unwrap_or(document));
    if let Some(place) = locks.iter().position(|lock| lock.folder == folder) {
        return Ok(place);
    }
    let path = folder.join(LOCK_FILE);
    let text = match file_text(&path) {
        Ok(text) => Some(text),
        Err(NotText::NoFile(_)) => None,
        Err(not_text @ (NotText::ReadRefused(_) | NotText::Unreadable(_))) => return Err(not_text),
    };
    locks.push(Lock { folder, path, text });
    Ok(locks.len().saturating_sub(1))
}

/// Returns each of `documents`, parsed, with the graph that the check made of it beside its folder's lock file, in their order, where the check refused none of them or of their `locks`.
///
/// # Errors
///
/// Every finding of `documents` and of their `locks`: of parsing each lock file once, and each document, then of checking each document beside its folder's lock file where the check took it; file by file, in the order of their paths as the system resolves them, as text, and in one file in the check's order. Each finding's `file` is its file's path, carried as a line carries a path.
fn judged(documents: &[Document], locks: &[Lock]) -> Result<Vec<(Parsed, Graph)>, Vec<Finding>> {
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
        Ok(graphs)
    } else {
        Err(findings)
    }
}

/// Returns `count` as a published count, the most that 32 bits hold where it is more.
fn counted(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}
