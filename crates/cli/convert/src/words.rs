// SPDX-License-Identifier: Apache-2.0
//! The words that `convert` takes (converting §2), judged: a path that is not empty, for each that names a file or a folder; and a kind for a type of the old format to which the page gives none, for each `--kind`, no type twice.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use cli_runtime::{Expected, path_judged, resolved};
use graphs::KindAndVersion;
use output::{InvalidArgument, ProgramRefusal};
use serde_json::{Map, Value};

use crate::kinds::{Becomes, becomes};

/// What the value of `--kind` is to be.
const KIND_FORM: &str = "written `<type>=<kind>`: a type of the old format to which `convert` gives no kind, named by one `--kind` alone, and the kind that a node of it takes, with its version, such as `shop.refund@1`";

/// What `--dir` is to be, where a file stands at it.
const FOLDER_FORM: &str = "a folder, or a path at which nothing stands";

/// What `--out` is to be, where the result would be written over one of the leaf's own files.
const OUT_FORM: &str = "a file other than the one that is converted, the document that `--document` names and the new file, since the result would be written over it";

/// The arguments of the leaf, judged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Words {
    /// The file that it converts, as it is named.
    pub(crate) file: PathBuf,
    /// The folder that the new file is written into, as it is named, where one is.
    pub(crate) dir: Option<PathBuf>,
    /// The converted document that the file, an old scenario, rehearses, as it is named, where one is.
    pub(crate) document: Option<PathBuf>,
    /// The file that the result is written to, as it is named, where one is.
    pub(crate) out: Option<PathBuf>,
    /// Each type that `--kind` names, with its kind.
    pub(crate) kinds: BTreeMap<String, String>,
}

/// Returns the value of the leaf's argument of `member` that `value`, as its word is written, gives, as the reader judges it.
///
/// # Errors
///
/// What the argument is to be, where `value` is not of its form.
pub(crate) fn judged(member: &str, value: &str) -> Result<Value, Expected> {
    match member {
        "kind" => match named(value) {
            Some(_) => Ok(Value::String(value.to_owned())),
            None => Err(Expected(KIND_FORM.to_owned())),
        },
        _ => path_judged(value),
    }
}

/// Returns the type and the kind that `value`, written `<type>=<kind>`, names, where the page gives the type no kind and the kind is written as one, with its version.
fn named(value: &str) -> Option<(&str, &str)> {
    let (old, kind) = value.rsplit_once('=')?;
    let left = matches!(becomes(old, &BTreeMap::new()), Becomes::Left);
    (left && !old.is_empty() && KindAndVersion::written(kind).is_some()).then_some((old, kind))
}

impl Words {
    /// Returns the arguments that `args` holds, a relative path read from the folder that `folder` gives.
    ///
    /// # Errors
    ///
    /// `invalid_argument` of `--kind` where one is of another form, or names a type that one before it names, and then, once the words are judged, of `--dir` where a file stands at it.
    pub(crate) fn of(
        args: &Map<String, Value>,
        folder: &dyn Fn() -> Option<PathBuf>,
    ) -> Result<Self, ProgramRefusal> {
        let path = |member: &str| args.get(member).and_then(Value::as_str).map(PathBuf::from);
        let mut kinds = BTreeMap::new();
        let stated = args.get("kind").and_then(Value::as_array);
        for stated in stated.into_iter().flatten() {
            let named = stated.as_str().and_then(named);
            let (old, kind) = named.ok_or_else(|| invalid("--kind", KIND_FORM))?;
            if kinds.insert(old.to_owned(), kind.to_owned()).is_some() {
                return Err(invalid("--kind", KIND_FORM));
            }
        }
        let dir = path("dir");
        let stands = |dir: &Path| {
            let dir = resolved(dir, folder)?;
            fs::metadata(dir).ok().filter(|stands| !stands.is_dir())
        };
        if dir.as_deref().and_then(stands).is_some() {
            return Err(invalid("--dir", FOLDER_FORM));
        }
        Ok(Self {
            file: path("file").unwrap_or_default(),
            dir,
            document: path("document"),
            out: path("out"),
            kinds,
        })
    }
}

/// Returns the refusal of `--out` where it names one of the leaf's own files.
pub(crate) fn over() -> ProgramRefusal {
    invalid("--out", OUT_FORM)
}

/// Returns the refusal of `argument`, which is to be `expected`.
fn invalid(argument: &str, expected: &str) -> ProgramRefusal {
    ProgramRefusal::InvalidArgument(InvalidArgument {
        argument: argument.to_owned(),
        expected: expected.to_owned(),
        valid: None,
    })
}
