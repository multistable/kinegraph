// SPDX-License-Identifier: Apache-2.0
//! The leaf `convert <file>`, which asks no server and reaches no network: it writes the file of this format that a document, or with `--document` a scenario, of the format that came before this one becomes (converting §2), each of its fields as a row of converting §3 or §6 says.
//!
//! What this format has no form for is left as it stood in the new file, and named in the result's `left`, and what may mean something else there than it meant in the old file is named in its `changes`, each with its line and its place in the old file (converting §1, §4), so that nothing of the old file goes unsaid. A document is converted as a matter of form: nothing is read but the file, nothing is checked and no CEL is translated, and `kinegraph check` of the new file, the leaf's next action, is its judge. A scenario is converted beside the converted document that it rehearses, which the check must pass beside its folder's lock file, through `cli_graphs`, and whose text says the kind of each node; its next action is `kinegraph test`.
//!
//! The new file is `<name>.workflow.json`, by the document's name, or the old file's own name with the ending of what it holds, in the folder of `--dir`, which the leaf makes where it is missing, or in the old file's. The system makes it where nothing stands, so nothing is written over. A file of this format, one whose top holds `kinegraph` or `scenario`, is converted no further, whatever the options: its result is its path and what it is, and nothing is written.
//!
//! The leaf is refused in the order of converting §2: for its words, as `invalid_argument`; for a file that gives no text, the one that it converts and then the document, as command line §5 says; as `not_converted`, where the file is no JSON, or none that the invocation converts; as `document_refused`, for the document that a scenario is converted beside; as `not_converted`, where that document's trigger makes the run's input by a mapping; as `invalid_argument`, where `--out` names the file that is converted, the document or the new file; as `path_taken`; and as `write_refused`. The folder of `--dir` is made once nothing but the write is left to refuse. With `--out` its result holds `lines`, the old line of each line of the new file. A leaf gives its result or its refusal, and the program makes the line of it, or writes the file of `--out`: it builds no line and prints nothing.

mod document;
mod fields;
mod guard;
mod kinds;
mod new;
mod old;
mod path;
mod placed;
mod said;
mod scenario;
mod template;
mod value;
mod words;

use std::ffi::{OsStr, OsString};
use std::io::Write as _;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};

use cli_graphs::checked_nodes;
use cli_runtime::{Expected, NotText, cut_path, file_text, resolved, same_file, shell_word};
use output::{
    Asks, Converted, ConvertedWhat, Effect, Lasting, Leaf as Fields, LeafDescription, LeafError,
    NewFile, NextAction, NoFile, NotALeaf, NotConverted, NotConvertedWhy, PROGRAM, ProgramReason,
    ProgramRefusal, ResultSchema,
};
use serde_json::{Map, Value, json};

use crate::new::New;
use crate::old::{Old, Stop};
use crate::said::Said;
use crate::words::Words;

/// The leaf's path.
pub const PATH: &str = "convert";

/// How long the leaf may take, in whole seconds (command line §7): it reads its files, checks one at most and writes one.
const TIMEOUT: NonZeroU32 = match NonZeroU32::new(60) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// What `convert` gave: its result, and its next action, which names the new file whole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gave {
    /// The result, its two lists whole, and `lines` where the leaf was given `--out`.
    pub converted: Converted,
    /// The next action: `kinegraph check` of a new document, or `kinegraph test` of a new scenario; none where nothing was written, or where the new file's path is no UTF-8 text.
    pub next_actions: Vec<NextAction>,
}

impl Gave {
    /// Returns how many items the two lists of the result hold.
    #[must_use]
    pub fn count(&self) -> usize {
        let new = self.converted.new.as_ref();
        new.map_or(0, |new| new.changes.len() + new.left.len())
    }

    /// Returns the result with the first `kept` items of its two lists alone, those of `changes` before those of `left`, beside how many there are in all.
    #[must_use]
    pub fn part(&self, kept: usize) -> Converted {
        let mut part = self.converted.clone();
        if let Some(new) = &mut part.new {
            new.left.truncate(kept.saturating_sub(new.changes.len()));
            new.changes.truncate(kept);
        }
        part
    }
}

/// Returns the leaf's description.
///
/// # Errors
///
/// [`NotALeaf`] where the description is not what command line §7 asks of it, which is a fault of the program's.
pub fn description() -> Result<LeafDescription, NotALeaf> {
    let parameters = json!({
        "type": "object",
        "properties": {
            "file": {"type": "string", "minLength": 1, "description": "The file to convert: a document of the old format, or, with `--document`, a scenario of it. A file of this format is converted no further."},
            "dir": {"type": "string", "minLength": 1, "description": "The folder to write the new file into, made where it is missing. Given none, the old file's own."},
            "kind": {"type": "array", "items": {"type": "string", "pattern": "^.+=[^=@]+@[^=@]+$"}, "description": "A kind, with its version, for the nodes of a type of the old format to which this leaf gives none, written `<type>=<kind>`; one for each type. Without it such a node is left as it stood."},
            "document": {"type": "string", "minLength": 1, "description": "The converted document that the file, a scenario of the old format, rehearses."},
            "out": {"type": "string", "minLength": 1, "description": "A file to write the whole result to, as one JSON value, in place of the result, with the old line of each line of the new file. It names neither the file that is converted, nor the document given, nor the new file."},
        },
        "required": ["file"],
        "not": {"required": ["kind", "document"]},
        "additionalProperties": false,
    });
    let errors = [
        ProgramReason::UnknownOption,
        ProgramReason::InvalidVariable,
        ProgramReason::InvalidArgument,
        ProgramReason::NoFile,
        ProgramReason::ReadRefused,
        ProgramReason::FileUnreadable,
        ProgramReason::NotConverted,
        ProgramReason::DocumentRefused,
        ProgramReason::PathTaken,
        ProgramReason::WriteRefused,
    ];
    LeafDescription::new(Fields {
        path: PATH.to_owned(),
        description: "Write the file of this format that a document or a scenario of the old format becomes, and name what may mean something else in it.".to_owned(),
        template: format!(
            "{PROGRAM} {PATH} <file> [--dir <dir>] [--kind <kind>] [--document <document>] [--out <out>]"
        ),
        parameters: parameters.as_object().cloned().unwrap_or_default(),
        examples: vec![
            format!("{PROGRAM} {PATH} refunds.json"),
            format!("{PROGRAM} {PATH} refunds.json --kind agent_task=refunds.greet@1"),
            format!("{PROGRAM} {PATH} late.json --document refunds/refunds.workflow.json"),
        ],
        effect: Effect::Write,
        untrusted: false,
        asks: Asks::NoServer,
        lasting: Lasting::Finishes {
            result: ResultSchema::of::<Converted>(),
            timeout_seconds: TIMEOUT,
        },
        errors: errors.into_iter().map(LeafError::Program).collect(),
    })
}

/// Returns the value of the leaf's argument of `member` that `value`, as its word is written, gives, as the reader judges it: a path that is not empty, or a kind for a type of the old format to which the leaf gives none.
///
/// # Errors
///
/// What the argument is to be, where `value` is not of its form.
pub fn judged(member: &str, value: &str) -> Result<Value, Expected> {
    words::judged(member, value)
}

/// Returns what the leaf gives when it runs with `args`, a relative path read from the folder that `folder` gives, the one in which the program was started.
///
/// # Errors
///
/// The first refusal of converting §2, in its order.
pub fn ran(
    args: &Map<String, Value>,
    folder: &dyn Fn() -> Option<PathBuf>,
) -> Result<Gave, ProgramRefusal> {
    let words = Words::of(args, folder)?;
    let (from, text) = read(&words.file, folder)?;
    let document = (words.document.as_deref())
        .map(|document| read(document, folder))
        .transpose()?;
    let old = old::read(&text).map_err(|Stop { line, column }| {
        not_converted(&from, NotConvertedWhy::NotJson { line, column })
    })?;
    let converting = Converting {
        words: &words,
        from: &from,
        folder,
    };
    let current = [
        ("kinegraph", ConvertedWhat::Document),
        ("scenario", ConvertedWhat::Scenario),
    ];
    if let Some((_, what)) = (current.into_iter()).find(|(key, _)| old.member(key).is_some()) {
        return Ok(Gave {
            converted: Converted {
                from: cut_path(&from),
                what,
                new: None,
            },
            next_actions: Vec::new(),
        });
    }
    match document {
        None => converting.document(&old),
        Some((document, text)) => converting.scenario(&old, &document, &text),
    }
}

/// Returns the path of the file that `named` names, as the system resolves it, read from the folder that `folder` gives where it is relative, and the text that it holds.
///
/// # Errors
///
/// What the reader of a file that the caller names refuses it as (command line §5).
fn read(
    named: &Path,
    folder: &dyn Fn() -> Option<PathBuf>,
) -> Result<(PathBuf, String), ProgramRefusal> {
    let path = resolved(named, folder).ok_or_else(|| {
        ProgramRefusal::NoFile(NoFile {
            path: cut_path(named),
        })
    })?;
    let path = same_file(&path);
    let text = file_text(&path).map_err(NotText::refusal)?;
    Ok((path, text))
}

/// Returns the refusal of the file at `path`, which is not converted for the reason that `why` says.
fn not_converted(path: &Path, why: NotConvertedWhy) -> ProgramRefusal {
    ProgramRefusal::NotConverted(NotConverted {
        path: cut_path(path),
        why,
    })
}

/// A file of the old format as it is converted.
struct Converting<'c> {
    /// The leaf's arguments.
    words: &'c Words,
    /// The file, as the system resolves it.
    from: &'c Path,
    /// What gives the folder in which the program was started.
    folder: &'c dyn Fn() -> Option<PathBuf>,
}

impl Converting<'_> {
    /// Converts `old`, which is to be a document of the old format.
    fn document(&self, old: &Old) -> Result<Gave, ProgramRefusal> {
        if !document::is_old(old) {
            return Err(not_converted(self.from, NotConvertedWhy::NotOld));
        }
        let mut said = Said::default();
        let new = document::converted(old, &self.words.kinds, &mut said);
        let name = placed::document_name(document::name(old), self.from);
        let to = self.placed(&name, None)?.join(name);
        self.written(&to, ConvertedWhat::Document, &new, said)
    }

    /// Converts `old`, which is to be a scenario of the old format, beside the converted document at `document`, as the system resolves it, which holds `text`.
    fn scenario(&self, old: &Old, document: &Path, text: &str) -> Result<Gave, ProgramRefusal> {
        if old.members().is_none() || old.member(document::OLD_VERSION).is_some() {
            return Err(not_converted(self.from, NotConvertedWhy::NotOld));
        }
        let checked = checked_nodes(document)?;
        // The check read the file itself. A text that was read before it and is no JSON, of a file written over between the two, names no kind.
        let nodes = scenario::nodes(checked, old::read(text).ok().as_ref());
        if let Some(trigger) = scenario::mapped(old, &nodes) {
            let trigger = trigger.to_owned();
            let why = NotConvertedWhy::InputByMapping { trigger };
            return Err(not_converted(self.from, why));
        }
        let name: OsString = placed::scenario_name(self.from);
        let folder = self.placed(&name, Some(document))?;
        let mut said = Said::default();
        let document = placed::from_folder(document, &folder);
        let new = scenario::converted(old, &document, &nodes, &mut said);
        self.written(&folder.join(name), ConvertedWhat::Scenario, &new, said)
    }

    /// Returns the folder that the new file, whose name is `name`, is written into, as the system resolves it: that of `--dir`, made where it is missing, or the old file's own. `document` is the one that a scenario is converted beside, as the system resolves it.
    ///
    /// # Errors
    ///
    /// `invalid_argument` of `--out` where it names the old file, `document` or the new file, before any folder is made; and then `write_refused`, where the system refuses to make the folder.
    fn placed(&self, name: &OsStr, document: Option<&Path>) -> Result<PathBuf, ProgramRefusal> {
        let folder = match &self.words.dir {
            Some(dir) => {
                let dir = resolved(dir, self.folder).ok_or_else(|| {
                    let why = "the folder that the program was started in cannot be read";
                    placed::refused(dir, &std::io::Error::other(why))
                })?;
                placed::standing(&dir)
            }
            None => self.from.parent().map_or_default(Path::to_owned),
        };
        let out = self.words.out.as_deref();
        let out = out.and_then(|out| resolved(out, self.folder));
        if let Some(out) = out.map(|out| placed::standing(&out))
            && (out == self.from || Some(out.as_path()) == document || out == folder.join(name))
        {
            return Err(words::over());
        }
        if self.words.dir.is_some() {
            placed::made(&folder)
        } else {
            Ok(folder)
        }
    }

    /// Writes `new`, which is `what`, at `to`, and returns what the leaf gives of it, with what was `said` of it.
    fn written(
        &self,
        to: &Path,
        what: ConvertedWhat,
        new: &New,
        said: Said,
    ) -> Result<Gave, ProgramRefusal> {
        let (text, lines) = new.file();
        placed::written(to, &text, &mut |file, bytes| file.write_all(bytes))?;
        let (changes, left) = said.lists();
        let new = NewFile {
            to: cut_path(to),
            changes_count: counted(changes.len()),
            changes,
            left_count: counted(left.len()),
            left,
            lines: self.words.out.is_some().then_some(lines),
        };
        Ok(Gave {
            converted: Converted {
                from: cut_path(self.from),
                what,
                new: Some(new),
            },
            next_actions: judge(to, what).into_iter().collect(),
        })
    }
}

/// Returns the next action of the new file at `to`, which is `what`: the leaf that judges it, or none where its path is no UTF-8 text, since a next action runs as it is written (command line §2).
fn judge(to: &Path, what: ConvertedWhat) -> Option<NextAction> {
    let (leaf, description) = match what {
        ConvertedWhat::Document => ("check", "Check the new document."),
        ConvertedWhat::Scenario => ("test", "Rehearse the new scenario against its document."),
    };
    let to = shell_word(to.to_str()?);
    Some(NextAction {
        command: format!("{PROGRAM} {leaf} {to}"),
        description: description.to_owned(),
    })
}

/// Returns `count` as a published count, the most that 32 bits hold where it is more.
fn counted(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}
