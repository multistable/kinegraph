// SPDX-License-Identifier: Apache-2.0
//! `kinds list [<folder>] [--limit <limit>] [--after <after>]`: the manifests that the check holds a document of the folder to, a page at a time (project §4, command line §10).
//!
//! The list is in the order of kind and then of version, each compared as text, and begins after `--after`, any kind with its version, whether the list holds it or not; a page holds at most `--limit` items, 50 where none is given. Each item holds its manifest's `kind`, `version` and `shape`, its `description` carried as a line carries a text that the caller gave, left out where the manifest holds none that is text, its `digest` and where it comes from. Where more are left, or the items asked for do not fit the line, the page gives `next`, the kind and version of its last item, and a next action that asks for the page after it, of the folder that the leaf read, as the system resolves it; a page of no item, where not even one fits, gives neither. The twelve kinds of the kinds page and `on_webhook` have no manifest, so the list holds none of them; the page that states them is printed by no leaf of this build, so no next action names it.

use std::cmp::Ordering;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};

use check::Manifest;
use cli_runtime::{Expected, cut, path_judged, shell_word};
use graphs::KindAndVersion;
use output::{
    Asks, Effect, KindFrom, Lasting, Leaf as Fields, LeafError, ListedKind, ListedKinds,
    NextAction, PROGRAM, ProgramReason, ProgramRefusal, ResultSchema,
};
use serde_json::{Map, Value, json};

use crate::kinds::{KIND_FORM, folder_of, held, kind_judged};

/// The leaf's path.
pub(crate) const PATH: &str = "kinds list";

/// How many items a page holds where `--limit` is not given, and the most that it may be given (command line §10).
const LIMITS: (usize, usize) = (50, 100);

/// What `--limit` is to be.
const LIMIT_FORM: &str = "a whole number from 1 to 100";

/// How long the leaf may take, in whole seconds: it reads a file and checks it, and asks nothing.
const TIMEOUT: NonZeroU32 = match NonZeroU32::new(60) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// Returns what the leaf's description is made from.
pub(crate) fn described() -> Fields {
    let parameters = json!({
        "type": "object",
        "properties": {
            "folder": {"type": "string", "minLength": 1, "description": "The folder whose documents the manifests are those of. Given none, the folder in which the program was started."},
            "limit": {"type": "integer", "minimum": 1, "maximum": LIMITS.1, "description": "The most items that the page holds: 50 where none is given."},
            "after": {"type": "string", "description": format!("The list goes on after this kind with its version, {KIND_FORM}: the `next` of the page before.")},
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
        description: "List the manifests that a folder's documents are checked against.".to_owned(),
        template: format!("{PROGRAM} {PATH} [<folder>] [--limit <limit>] [--after <after>]"),
        parameters: parameters.as_object().cloned().unwrap_or_default(),
        examples: vec![
            format!("{PROGRAM} {PATH}"),
            format!("{PROGRAM} {PATH} refunds --limit 10"),
            format!("{PROGRAM} {PATH} refunds --after refunds.greet@1"),
        ],
        effect: Effect::Read,
        untrusted: false,
        asks: Asks::NoServer,
        lasting: Lasting::Finishes {
            result: ResultSchema::of::<ListedKinds>(),
            timeout_seconds: TIMEOUT,
        },
        errors: errors.into_iter().map(LeafError::Program).collect(),
    }
}

/// Returns the value of the leaf's argument of `member` that `value` gives, as the reader judges it: the folder where it is not empty, `--limit` a whole number from 1 to 100, and `--after` a kind with its version.
///
/// # Errors
///
/// What the argument is to be, where `value` is not of its form.
pub(crate) fn form(member: &str, value: &str) -> Result<Value, Expected> {
    match member {
        "folder" => path_judged(value),
        "after" => kind_judged(value),
        "limit" => {
            let digits = !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit());
            (value.parse::<usize>().ok())
                .filter(|limit| digits && (1..=LIMITS.1).contains(limit))
                .map(Value::from)
                .ok_or_else(|| Expected(LIMIT_FORM.to_owned()))
        }
        _ => Ok(Value::String(value.to_owned())),
    }
}

/// The items that a page of the list may hold, from which the program takes as many as fit its line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    /// The items after `--after`, at most `--limit` of them.
    items: Vec<ListedKind>,
    /// Whether the list holds more after them.
    more: bool,
    /// The words of the invocation that asks for the page after one, before its `--after`: the program's, the leaf's, the folder that the leaf read, as the system resolves it, and the limit where the caller gave one.
    asked: String,
}

impl Listed {
    /// Returns how many items the page may hold.
    #[must_use]
    pub fn count(&self) -> usize {
        self.items.len()
    }

    /// Returns the page of the first `kept` items, with `next` where it gives fewer than the list holds after `--after`, and the next action that asks for the page after it.
    #[must_use]
    pub fn page(&self, kept: usize) -> (ListedKinds, Vec<NextAction>) {
        let kinds: Vec<ListedKind> = self.items.iter().take(kept).cloned().collect();
        let fewer = kinds.len() < self.items.len() || self.more;
        let next = (kinds.last())
            .filter(|_| fewer)
            .map(|last| KindAndVersion::of(&last.kind, &last.version));
        let actions = next.iter().map(|next| NextAction {
            command: format!("{} --after {}", self.asked, shell_word(&next.0)),
            description: "List the manifests after the last of this page.".to_owned(),
        });
        let actions = actions.collect();
        (ListedKinds { kinds, next }, actions)
    }
}

/// Returns the items that the leaf gives when it runs with `args`, a relative folder read from the folder that `folder` gives, from which the program takes a page.
///
/// # Errors
///
/// What it met of its folder or of the folder's lock file, and `document_refused` of a lock file that the check refuses.
pub(crate) fn ran(
    args: &Map<String, Value>,
    folder: &dyn Fn() -> Option<PathBuf>,
) -> Result<Listed, ProgramRefusal> {
    let read = folder_of(args, folder)?;
    let lock_file = held(&read)?;
    let limit = (args.get("limit").and_then(Value::as_u64))
        .and_then(|limit| usize::try_from(limit).ok())
        .unwrap_or(LIMITS.0);
    let after = args
        .get("after")
        .and_then(Value::as_str)
        .and_then(KindAndVersion::written);
    let mut items = (lock_file.manifests())
        .filter(|manifest| after.as_ref().is_none_or(|after| later(manifest, after)))
        .map(item);
    let page: Vec<ListedKind> = items.by_ref().take(limit).collect();
    let more = items.next().is_some();
    Ok(Listed {
        items: page,
        more,
        asked: asked(&read, args),
    })
}

/// Returns whether `manifest` stands after `after` in the order of kind and then of version, each compared as text.
fn later(manifest: &Manifest, after: &KindAndVersion) -> bool {
    let place = (manifest.kind().0.as_str(), manifest.version().0.as_str());
    place.cmp(&(after.kind().0.as_str(), after.version().0.as_str())) == Ordering::Greater
}

/// Returns the item of `manifest`, which the folder's lock file holds.
fn item(manifest: &Manifest) -> ListedKind {
    let written = manifest.written();
    let text = |field: &str| written.get(field).and_then(Value::as_str);
    ListedKind {
        kind: manifest.kind().clone(),
        version: manifest.version().clone(),
        shape: text("shape").unwrap_or_default().to_owned(),
        description: text("description").map(cut),
        digest: manifest.digest().clone(),
        from: KindFrom::Lock,
    }
}

/// Returns the words of the invocation that asks for a page after one, before its `--after`: the program's, the leaf's, then `read`, the folder that the leaf read, as the system resolves it, whether or not the caller named one, and the limit where the caller gave one, each as one shell word (command line §10 item 6).
fn asked(read: &Path, args: &Map<String, Value>) -> String {
    let folder = shell_word(&read.to_string_lossy());
    let mut words = format!("{PROGRAM} {PATH} {folder}");
    if let Some(limit) = args.get("limit").and_then(Value::as_u64) {
        words = format!("{words} --limit {limit}");
    }
    words
}
