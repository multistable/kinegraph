// SPDX-License-Identifier: Apache-2.0
//! `kinds lock [<folder>] [--check]`: a project's lock file, written from what its workers' programs give (project §4, manifest §5).
//!
//! The leaf reads the project file (project §2), then starts each worker's program, in the order of the file's list and one at a time, with `--manifests` as its last word, and takes what it writes on standard output as a lock file: exactly one line, ended by a line feed, which the check takes as a lock file, of no more bytes than a body of `deploy` may hold, [`OUT_BYTES`]; a program that writes more gave no lock file. The programs share the leaf's time, counted from the first one's start; one that has not ended when it is up is ended, and the leaf is refused as `leaf_timed_out`, or, where `dev` makes the lock file, [`made`], as `manifests_not_given` with `timed_out` (project §5). The first program that gives no lock file refuses the leaf as `manifests_not_given`, and no program after it is started; one that gives a kind and version that an earlier one gave with another digest is `differs`, and one that gives it with the same digest gives it once.
//!
//! The lock file that the programs give holds their manifests, by kind and then by version, each compared as text, and no other; it is written with two spaces of indentation and a line feed at its end, in place of the file that was there. It is compared with the folder's lock file by kind, version and digest; a lock file that cannot be read, or that the check does not take, is as none. Without `--check` the leaf writes the file exactly where they differ, and with it, it writes nothing and is refused as `lock_stale` there, its three lists each by kind and then by version.

use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::time::Duration;

use check::{LockFile, Manifest, check_lock_file, parse};
use cli_project::{Ended, Heard, OUT_BYTES, Patience, Project, Said, heard, project};
use cli_runtime::{Expected, carried, cut_path, path_judged};
use graphs::{Digest, KindAndVersion};
use output::{
    Asks, Effect, FileRefused, Lasting, Leaf as Fields, LeafError, LeafTimedOut, LockStale,
    LockedKinds, ManifestsNotGiven, NotGivenWhy, PROGRAM, ProgramReason, ProgramRefusal,
    ResultSchema,
};
use serde_json::{Map, Value, json};

use crate::kinds::folder_of;
use crate::lock_file::{LOCK_FILE, lock_text};

/// The leaf's path.
pub(crate) const PATH: &str = "kinds lock";

/// The word that asks a worker's program for its manifests, after the words of its `command` (manifest §5).
const MANIFESTS: &str = "--manifests";

/// How long the leaf may take, in whole seconds: the time that the programs it starts share (command line §7).
const TIMEOUT: NonZeroU32 = match NonZeroU32::new(600) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// Returns what the leaf's description is made from.
pub(crate) fn described() -> Fields {
    let parameters = json!({
        "type": "object",
        "properties": {
            "folder": {"type": "string", "minLength": 1, "description": "The project's folder. Given none, the folder in which the program was started."},
            "check": {"type": "boolean", "description": "Write nothing, and be refused as `lock_stale` where the lock file is not what the workers' programs give."},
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
        ProgramReason::ProjectRefused,
        ProgramReason::ManifestsNotGiven,
        ProgramReason::LeafTimedOut,
        ProgramReason::LockStale,
        ProgramReason::WriteRefused,
    ];
    Fields {
        path: PATH.to_owned(),
        description:
            "Write a project's lock file from the manifests that its workers' programs give."
                .to_owned(),
        template: format!("{PROGRAM} {PATH} [<folder>] [--check]"),
        parameters: parameters.as_object().cloned().unwrap_or_default(),
        examples: vec![
            format!("{PROGRAM} {PATH}"),
            format!("{PROGRAM} {PATH} refunds"),
            format!("{PROGRAM} {PATH} refunds --check"),
        ],
        effect: Effect::Write,
        untrusted: false,
        asks: Asks::NoServer,
        lasting: Lasting::Finishes {
            result: ResultSchema::of::<LockedKinds>(),
            timeout_seconds: TIMEOUT,
        },
        errors: errors.into_iter().map(LeafError::Program).collect(),
    }
}

/// Returns the value of the leaf's argument of `member` that `value` gives, as the reader judges it: the folder as it is written, where it is not empty.
///
/// # Errors
///
/// What a path is to be, where the folder is empty.
pub(crate) fn form(member: &str, value: &str) -> Result<Value, Expected> {
    if member == "folder" {
        return path_judged(value);
    }
    Ok(Value::String(value.to_owned()))
}

/// Returns what the leaf gives when it runs with `args`, a relative folder read from the folder that `folder` gives, within its time of 600 seconds: the lock file, how many manifests it holds, and whether this invocation wrote it.
///
/// # Errors
///
/// The leaf's refusal, as [`locked`] gives it.
pub(crate) fn ran(
    args: &Map<String, Value>,
    folder: &dyn Fn() -> Option<PathBuf>,
) -> Result<LockedKinds, ProgramRefusal> {
    locked(args, folder, Duration::from_secs(u64::from(TIMEOUT.get())))
}

/// Returns what `kinds lock` gives when it runs with `args`, a relative folder read from the folder that `folder` gives, its programs sharing `time`: the lock file, how many manifests it holds, and whether this invocation wrote it. The leaf gives its own time, 600 seconds.
///
/// # Errors
///
/// The leaf's refusal, in project §4's order: of its folder, of the project file, `manifests_not_given`, `leaf_timed_out` with `time` in whole seconds, `lock_stale` with `--check`, and `write_refused`.
pub fn locked(
    args: &Map<String, Value>,
    folder: &dyn Fn() -> Option<PathBuf>,
    time: Duration,
) -> Result<LockedKinds, ProgramRefusal> {
    let folder = folder_of(args, folder)?;
    let checking = args.get("check").and_then(Value::as_bool) == Some(true);
    let timed_out = |_: &[String], _: Said| {
        ProgramRefusal::LeafTimedOut(LeafTimedOut {
            timeout_seconds: u32::try_from(time.as_secs()).unwrap_or(u32::MAX),
        })
    };
    let given = given(&project(&folder)?, &Patience::new(time), &timed_out)?;
    let path = folder.join(LOCK_FILE);
    let stale = stale(&given, &folder);
    match stale {
        Some(stale) if checking => Err(ProgramRefusal::LockStale(Box::new(stale.refusal(&path)))),
        stale => written(&path, &given, stale.as_ref()),
    }
}

/// What `dev`'s making of a project's lock file gives (project §5): the project file as it read it, by which it starts the workers' programs, and what the lock file that the programs gave states, which it wrote where the folder's differed.
#[derive(Clone, Debug)]
pub struct Made {
    /// The project file, read.
    pub project: Project,
    /// What the lock file that the programs gave states.
    pub lock: Locked,
}

/// What a lock file that the programs gave states: each manifest's kind, version and digest.
#[derive(Clone, Debug)]
pub struct Locked(LockFile);

impl Locked {
    /// Returns whether the lock file of `folder` states what this one does, judged by kind, version and digest as `kinds lock` judges a stale file, whatever its spacing; a lock file that cannot be read, or that the check does not take, states nothing.
    #[must_use]
    pub fn stands_in(&self, folder: &Path) -> bool {
        stale(&self.0, folder).is_none()
    }
}

/// Returns the patience of the programs that make a project's lock file: the time that `kinds lock` may take in all, 600 seconds, which `dev` gives anew to each making (project §5).
#[must_use]
pub fn patience() -> Patience {
    Patience::new(Duration::from_secs(u64::from(TIMEOUT.get())))
}

/// Returns what `dev`'s making of the lock file of `folder`, a project's folder as the system resolves it, gives, its programs sharing `patience`: as `kinds lock` of the folder makes and writes it, but that a program that has not ended when the time is up, or the patience is given up, is `manifests_not_given` with `timed_out` (project §5, §7).
///
/// # Errors
///
/// `kinds lock`'s refusal, in project §4's order, of the project file, `manifests_not_given` and `write_refused`.
pub fn made(folder: &Path, patience: &Patience) -> Result<Made, ProgramRefusal> {
    let project = project(folder)?;
    let timed_out =
        |command: &[String], said: Said| not_given(command, NotGivenWhy::TimedOut, said);
    let given = given(&project, patience, &timed_out)?;
    let path = folder.join(LOCK_FILE);
    let stale = stale(&given, folder);
    written(&path, &given, stale.as_ref())?;
    Ok(Made {
        project,
        lock: Locked(given),
    })
}

/// Returns the result of the lock file at `path`, which holds `given`, written where it is `stale`, how it differs from them.
///
/// # Errors
///
/// `write_refused` where the system refuses the write.
fn written(
    path: &Path,
    given: &LockFile,
    stale: Option<&Stale>,
) -> Result<LockedKinds, ProgramRefusal> {
    if stale.is_some() {
        std::fs::write(path, text(given)).map_err(|error| {
            ProgramRefusal::WriteRefused(FileRefused {
                path: cut_path(path),
                why: error.to_string(),
            })
        })?;
    }
    Ok(LockedKinds {
        path: cut_path(path),
        count: u32::try_from(given.manifests().count()).unwrap_or(u32::MAX),
        written: stale.is_some(),
    })
}

/// Returns the text of the lock file that holds the manifests of `given`, in their order: two spaces of indentation, and a line feed at its end.
fn text(given: &LockFile) -> String {
    let kinds: Vec<&Map<String, Value>> = given.manifests().map(Manifest::written).collect();
    let file = json!({"lock": 1, "kinds": kinds});
    let mut text = serde_json::to_string_pretty(&file).unwrap_or_default();
    text.push('\n');
    text
}

/// Returns the lock file that the workers' programs of `project` give together, each started in its order within `patience`, which they share.
///
/// # Errors
///
/// `manifests_not_given` of the first program that gives none, and what `late` makes of the words and what was said of a program that had not ended when the time was up.
fn given(
    project: &Project,
    patience: &Patience,
    late: &dyn Fn(&[String], Said) -> ProgramRefusal,
) -> Result<LockFile, ProgramRefusal> {
    let mut manifests: Vec<Manifest> = Vec::new();
    for worker in &project.workers {
        let command = worker.command();
        let refused = |why: NotGivenWhy, said: Said| not_given(&command, why, said);
        let ended = match heard(&project.folder, &command, &[MANIFESTS], patience, OUT_BYTES) {
            Heard::Ended(ended) => ended,
            Heard::NotStarted => return Err(refused(NotGivenWhy::NotStarted, Said::default())),
            Heard::TimeUp { said } => return Err(late(&command, said)),
        };
        let Ended {
            succeeded,
            status,
            out,
            said,
        } = ended;
        if !succeeded {
            return Err(refused(NotGivenWhy::Ended { status }, said));
        }
        let Some(lock_file) = lock_of(&out) else {
            return Err(refused(NotGivenWhy::NotALock, said));
        };
        for manifest in lock_file.manifests() {
            match manifests
                .iter()
                .find(|earlier| same_kind(earlier, manifest))
            {
                Some(earlier) if earlier.digest() == manifest.digest() => {}
                Some(_) => {
                    let kind = manifest.kind_and_version();
                    return Err(refused(NotGivenWhy::Differs { kind }, said));
                }
                None => manifests.push(manifest.clone()),
            }
        }
    }
    // Each kind and version is gathered once above, so the lock file of them is always made.
    Ok(LockFile::of(manifests).unwrap_or_else(|_| LockFile::empty()))
}

/// Returns whether `one` and `other` are of one kind and version.
fn same_kind(one: &Manifest, other: &Manifest) -> bool {
    (one.kind(), one.version()) == (other.kind(), other.version())
}

/// Returns the lock file that `out`, what a program wrote on standard output, is: exactly one line, ended by a line feed, which the check takes as a lock file, of no more than [`OUT_BYTES`] bytes; none where it is not.
fn lock_of(out: &[u8]) -> Option<LockFile> {
    if out.len() > OUT_BYTES {
        return None;
    }
    let line = out.strip_suffix(b"\n")?;
    if line.contains(&b'\n') {
        return None;
    }
    let text = std::str::from_utf8(line).ok()?;
    parse(text, None)
        .and_then(|parsed| check_lock_file(&parsed))
        .ok()
}

/// Returns `manifests_not_given` of the program that `command` started with `--manifests` after it, for `why`, with what it `said`: the words carried as a line carries a list among an invocation's arguments, and the lines left out where it wrote none.
fn not_given(command: &[String], why: NotGivenWhy, said: Said) -> ProgramRefusal {
    let words: Vec<Value> = (command.iter().map(String::as_str))
        .chain([MANIFESTS])
        .map(Value::from)
        .collect();
    let args = Map::from_iter([("command".to_owned(), Value::Array(words))]);
    let command =
        (carried(&args).get("command").and_then(Value::as_array)).map_or_else(Vec::new, |words| {
            words
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        });
    let wrote = said.count > 0;
    ProgramRefusal::ManifestsNotGiven(Box::new(ManifestsNotGiven {
        command,
        why,
        said: wrote.then_some(said.lines),
        said_count: wrote.then_some(said.count),
    }))
}

/// How the folder's lock file differs from the one that the programs give: each list by kind and then by version, each compared as text.
struct Stale {
    /// What the programs give and the file lacks.
    added: Vec<KindAndVersion>,
    /// What both hold, with different digests.
    changed: Vec<KindAndVersion>,
    /// What the file holds and no program gives.
    removed: Vec<KindAndVersion>,
}

impl Stale {
    /// Returns `lock_stale` of the lock file at `path`, each kind whole with its version, since a kind is no text that the caller gave, beside the counts of them all; the line keeps of each list as many as fit (project §7).
    fn refusal(self, path: &Path) -> LockStale {
        let texts =
            |kinds: &[KindAndVersion]| kinds.iter().map(|kind| kind.0.clone()).collect::<Vec<_>>();
        let count = |kinds: &[KindAndVersion]| u32::try_from(kinds.len()).unwrap_or(u32::MAX);
        LockStale {
            path: cut_path(path),
            added: texts(&self.added),
            changed: texts(&self.changed),
            removed: texts(&self.removed),
            added_count: count(&self.added),
            changed_count: count(&self.changed),
            removed_count: count(&self.removed),
        }
    }
}

/// Returns how the lock file of `folder` differs from `given`, compared by kind, version and digest, or none where it does not; a lock file that cannot be read, or that the check does not take, is as none, and differs where any program gives a kind, and where none does.
fn stale(given: &LockFile, folder: &Path) -> Option<Stale> {
    let kept = lock_text(folder).ok().flatten().and_then(|text| {
        parse(&text, None)
            .and_then(|parsed| check_lock_file(&parsed))
            .ok()
    });
    let digests = |lock_file: &LockFile| -> Vec<(KindAndVersion, Digest)> {
        (lock_file.manifests())
            .map(|manifest| (manifest.kind_and_version(), manifest.digest().clone()))
            .collect()
    };
    let given = digests(given);
    let Some(kept) = kept.as_ref().map(digests) else {
        let added = given.into_iter().map(|(kind, _)| kind).collect();
        return Some(Stale {
            added,
            changed: Vec::new(),
            removed: Vec::new(),
        });
    };
    let find = |list: &[(KindAndVersion, Digest)], kind: &KindAndVersion| {
        list.iter()
            .find(|(other, _)| other == kind)
            .map(|(_, digest)| digest.clone())
    };
    let (mut added, mut changed) = (Vec::new(), Vec::new());
    for (kind, digest) in &given {
        match find(&kept, kind) {
            None => added.push(kind.clone()),
            Some(other) if &other != digest => changed.push(kind.clone()),
            Some(_) => {}
        }
    }
    let removed: Vec<KindAndVersion> = (kept.iter())
        .filter(|(kind, _)| find(&given, kind).is_none())
        .map(|(kind, _)| kind.clone())
        .collect();
    let same = added.is_empty() && changed.is_empty() && removed.is_empty();
    (!same).then_some(Stale {
        added,
        changed,
        removed,
    })
}
