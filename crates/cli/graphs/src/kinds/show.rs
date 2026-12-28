// SPDX-License-Identifier: Apache-2.0
//! `kinds show <kind> [<folder>] [--out <out>]`: one manifest that the check holds a document of the folder to, whole, beside its digest and where it comes from (project §4).
//!
//! The kind is written as a document writes one, with its version. Where neither the build nor the folder's lock file holds a manifest of it, the leaf is refused as `no_kind`, with the kind as it was asked for, carried as a line carries a text that the caller gave. Where the manifest does not fit the line, the program gives the digest and where it comes from alone, with `result_cut`, and `--out` gives the manifest whole.

use std::num::NonZeroU32;
use std::path::PathBuf;

use cli_runtime::{Expected, cut, path_judged};
use graphs::KindAndVersion;
use output::{
    Asks, Effect, KindFrom, Lasting, Leaf as Fields, LeafError, NoKind, PROGRAM, ProgramReason,
    ProgramRefusal, ResultSchema, ShownKind,
};
use serde_json::{Map, Value, json};

use crate::kinds::{KIND_FORM, folder_of, held, kind_judged};

/// The leaf's path.
pub(crate) const PATH: &str = "kinds show";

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
            "kind": {"type": "string", "description": format!("The kind, {KIND_FORM}.")},
            "folder": {"type": "string", "minLength": 1, "description": "The folder whose documents the manifest is one of. Given none, the folder in which the program was started."},
            "out": {"type": "string", "minLength": 1, "description": "A file to write the whole result to, as one JSON value, in place of the result."},
        },
        "required": ["kind"],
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
        ProgramReason::NoKind,
        ProgramReason::WriteRefused,
    ];
    Fields {
        path: PATH.to_owned(),
        description: "Show one manifest that a folder's documents are checked against, whole."
            .to_owned(),
        template: format!("{PROGRAM} {PATH} <kind> [<folder>] [--out <out>]"),
        parameters: parameters.as_object().cloned().unwrap_or_default(),
        examples: vec![
            format!("{PROGRAM} {PATH} refunds.greet@1"),
            format!("{PROGRAM} {PATH} refunds.greet@1 refunds"),
            format!("{PROGRAM} {PATH} refunds.greet@1 refunds --out manifest.json"),
        ],
        effect: Effect::Read,
        untrusted: false,
        asks: Asks::NoServer,
        lasting: Lasting::Finishes {
            result: ResultSchema::of::<ShownKind>(),
            timeout_seconds: TIMEOUT,
        },
        errors: errors.into_iter().map(LeafError::Program).collect(),
    }
}

/// Returns the value of the leaf's argument of `member` that `value` gives, as the reader judges it: the kind with its version, and the folder and the file of `--out` where they are not empty.
///
/// # Errors
///
/// What the argument is to be, where `value` is not of its form.
pub(crate) fn form(member: &str, value: &str) -> Result<Value, Expected> {
    match member {
        "kind" => kind_judged(value),
        "folder" | "out" => path_judged(value),
        _ => Ok(Value::String(value.to_owned())),
    }
}

/// Returns what the leaf gives when it runs with `args`, a relative folder read from the folder that `folder` gives: the manifest whole, its digest and where it comes from.
///
/// # Errors
///
/// What it met of its folder or of the folder's lock file, `document_refused` of a lock file that the check refuses, and `no_kind`.
pub(crate) fn ran(
    args: &Map<String, Value>,
    folder: &dyn Fn() -> Option<PathBuf>,
) -> Result<ShownKind, ProgramRefusal> {
    let asked = args.get("kind").and_then(Value::as_str).unwrap_or_default();
    let read = folder_of(args, folder)?;
    let lock_file = held(&read)?;
    let manifest = KindAndVersion::written(asked)
        .and_then(|kind| lock_file.manifest(&kind.kind(), &kind.version()).cloned());
    let Some(manifest) = manifest else {
        return Err(ProgramRefusal::NoKind(NoKind { kind: cut(asked) }));
    };
    Ok(ShownKind {
        manifest: Some(manifest.written().clone()),
        digest: manifest.digest().clone(),
        from: KindFrom::Lock,
    })
}
