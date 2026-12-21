// SPDX-License-Identifier: Apache-2.0
//! The check of a project's lock file, `kinds.lock.json`: an object of `lock` and `kinds`, with
//! one manifest for each kind and version, in whatever order the list stands (manifest §5, §7).
//!
//! Each manifest's shape, kind and version are read, and its kind has a namespace: kinegraph's
//! own kinds, which have none, are carried by the check (manifest §1). An effect's manifest is
//! checked as manifest §7 refuses it, but for its examples' ports and values (item 10), the arm
//! of item 11 for an error type that the engine makes, and the error types that
//! `non_retryable_error_types` names (item 12); of a process's or a trigger's no more is read.
//! Where it reads the type of a position in a manifest's schema, a `$ref`, a `$dynamicRef`, an
//! `anyOf` and a `oneOf` are refused as not checked, as `schemas.rs` says. Held by
//! `of_a_process_s_or_a_trigger_s_manifest_its_shape_kind_and_version_alone_are_read`,
//! `an_effect_s_manifest_takes_its_fields_and_states_the_required_ones` and
//! `a_ref_where_the_type_of_a_position_is_read_is_refused_as_not_checked`.

mod effect;
pub(crate) mod schemas;

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use graphs::{Digest, KindName, KindVersion};
use pointer::Pointer;
use serde_json::{Map, Value};

use crate::check::list;
use crate::digest::digest;
use crate::finding::Finding;
use crate::findings::{Findings, Object};
use crate::names;
use crate::parse::Parsed;

/// The fields that a lock file takes (manifest §5).
const LOCK_FILE: [&str; 2] = ["lock", "kinds"];

/// A manifest's shapes, by name (manifest §1, providers §2).
const SHAPES: [(&str, Written); 3] = [
    ("effect", Written::Effect),
    ("process", Written::Process),
    ("trigger", Written::Trigger),
];

/// The shape that a manifest says that it is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Written {
    /// An effect, whose manifest is checked whole.
    Effect,
    /// A process, of whose manifest the shape, the kind and the version are read.
    Process,
    /// A trigger, of whose manifest the shape, the kind and the version are read.
    Trigger,
}

/// A project's lock file, checked: its manifests, each by its kind and version (manifest §5).
///
/// Only the check makes one: from a file that it takes, or for a project that keeps no
/// manifests.
#[derive(Debug, Clone)]
pub struct LockFile {
    /// The manifests, by the kind's name and then its version, each as written.
    manifests: BTreeMap<(String, String), Manifest>,
}

/// A kind's manifest, for one of its versions, as a lock file holds it (manifest §1).
#[derive(Debug, Clone, PartialEq)]
pub struct Manifest {
    /// The kind's name.
    kind: KindName,
    /// The kind's version.
    version: KindVersion,
    /// The shape that it says that the kind is of.
    shape: Written,
    /// The manifest, as written, each number in it as the check reads it.
    written: Map<String, Value>,
    /// The manifest's digest: the SHA-256 of its canonical form, as written (manifest §5).
    digest: Digest,
}

impl LockFile {
    /// Returns the lock file of a project that keeps no manifests, since it has no kinds of its
    /// own: a document of such a project names kinegraph's own kinds alone.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            manifests: BTreeMap::new(),
        }
    }

    /// Returns the manifest of `kind` at `version`, where the lock file holds one.
    #[must_use]
    pub fn manifest(&self, kind: &KindName, version: &KindVersion) -> Option<&Manifest> {
        self.manifests.get(&(kind.0.clone(), version.0.clone()))
    }
}

impl Manifest {
    /// Returns the kind's name.
    #[must_use]
    pub fn kind(&self) -> &KindName {
        &self.kind
    }

    /// Returns the kind's version.
    #[must_use]
    pub fn version(&self) -> &KindVersion {
        &self.version
    }

    /// Returns the manifest's digest: the SHA-256 of its canonical form, of the manifest as it
    /// was worked out, no schema in it rewritten (manifest §5).
    #[must_use]
    pub fn digest(&self) -> &Digest {
        &self.digest
    }

    /// Returns the shape that the manifest says that the kind is of.
    pub(crate) fn shape(&self) -> Written {
        self.shape
    }

    /// Returns the manifest, as written.
    pub(crate) fn written(&self) -> &Map<String, Value> {
        &self.written
    }
}

/// Returns the lock file that `parsed` holds, or the findings that refuse it, in the order of
/// the places that they point at, and then by message as text (types §3).
///
/// The check refuses a lock file that is not an object of `lock`, which is `1`, and `kinds`, a
/// list of manifests; that holds two manifests of one kind and version, at the second; and each
/// manifest whose shape, kind or version is not written as manifest §1 writes them, or whose
/// kind has no namespace. Of an effect's manifest it refuses what manifest §7 refuses, but for
/// its examples' ports and values (item 10), the arm of item 11 for an error type that the
/// engine makes, and the error types that `non_retryable_error_types` names (item 12). Of a
/// process's and a trigger's it reads no more.
///
/// # Errors
///
/// Returns every finding of the lock file; a lock file with any gives none.
pub fn check_lock_file(parsed: &Parsed) -> Result<LockFile, Vec<Finding>> {
    let mut findings = Findings::default();
    let lock_file = lock_file(&mut findings, parsed.value());
    match lock_file {
        Some(lock_file) if findings.is_empty() => Ok(lock_file),
        Some(_) | None => Err(findings.located(parsed)),
    }
}

/// Returns the lock file that `value` holds, where every field that it needs was read.
fn lock_file(findings: &mut Findings, value: &Value) -> Option<LockFile> {
    let at = Pointer::root();
    let object = findings.object(&at, value, Object::LockFile, &LOCK_FILE)?;
    let version = findings.required(&at, object, Object::LockFile, "lock");
    if version.is_some_and(|version| version.as_f64() != Some(1.0)) {
        let message = "This format is at version 1, and the lock file states another.";
        findings.add(at.key("lock"), message.to_owned());
    }
    let kinds = findings.required(&at, object, Object::LockFile, "kinds")?;
    let manifests = list(findings, &at.key("kinds"), kinds, manifest)?;
    let mut held = BTreeMap::new();
    for (at, key, manifest) in manifests {
        let Some(key) = key else {
            continue;
        };
        match held.entry(key) {
            Entry::Vacant(vacant) => {
                vacant.insert(manifest);
            }
            Entry::Occupied(occupied) => {
                let (kind, version) = occupied.key();
                let quoted = Value::from(format!("{kind}@{version}"));
                let message = format!(
                    "The lock file holds a manifest of {quoted} before this one, and it holds one \
                     manifest for each kind and version."
                );
                findings.add(at, message);
            }
        }
    }
    let manifests = held
        .into_iter()
        .filter_map(|(key, manifest)| manifest.map(|manifest| (key, manifest)))
        .collect();
    Some(LockFile { manifests })
}

/// A manifest, read: where it stands, its kind's name and version as text where both were read,
/// and the manifest where its shape was read too, whatever else is found of it.
type Read = (Pointer, Option<(String, String)>, Option<Manifest>);

/// Returns a manifest, read.
fn manifest(findings: &mut Findings, at: &Pointer, value: &Value) -> Read {
    let Some(object) = value.as_object() else {
        let message = "A manifest is an object, and this value is not one.";
        findings.add(at.clone(), message.to_owned());
        return (at.clone(), None, None);
    };
    let shape = findings.required(at, object, Object::Manifest, "shape");
    let shape = shape.and(findings.one_of(at, object, "shape", &SHAPES));
    let kind = findings.required(at, object, Object::Manifest, "kind");
    let kind = kind.and_then(|kind| kind_name(findings, &at.key("kind"), kind));
    let version = findings.required(at, object, Object::Manifest, "version");
    let version = version.and_then(|version| kind_version(findings, &at.key("version"), version));
    match shape {
        Some(Written::Effect) => {
            let namespace = kind.as_ref().and_then(|kind| kind.0.split_once('.'));
            effect::judge(findings, at, object, namespace.map(|(space, _)| space));
        }
        Some(Written::Process | Written::Trigger) | None => {}
    }
    let key = kind
        .as_ref()
        .zip(version.as_ref())
        .map(|(kind, version)| (kind.0.clone(), version.0.clone()));
    let manifest = kind
        .zip(version)
        .zip(shape)
        .map(|((kind, version), shape)| Manifest {
            kind,
            version,
            shape,
            written: object.clone(),
            digest: digest(value),
        });
    (at.clone(), key, manifest)
}

/// Returns the kind's name that `value` writes, with a finding where it is none, or a name with
/// no namespace (manifest §1).
fn kind_name(findings: &mut Findings, at: &Pointer, value: &Value) -> Option<KindName> {
    let Some(name) = value.as_str().filter(|name| names::kind_name(name)) else {
        let message = "This is not a kind's name, which is a namespace and a dot, and then 1 to \
                       128 of letters, digits, `_`, `.` and `-`.";
        findings.add(at.clone(), message.to_owned());
        return None;
    };
    if !name.contains('.') {
        let message = "A lock file holds the manifests of kinds that have a namespace, and a kind \
                       with none is one of kinegraph's own, whose manifest the check carries.";
        findings.add(at.clone(), message.to_owned());
        return None;
    }
    Some(KindName(name.to_owned()))
}

/// Returns the kind's version that `value` writes, with a finding where it is none.
fn kind_version(findings: &mut Findings, at: &Pointer, value: &Value) -> Option<KindVersion> {
    let version = value
        .as_str()
        .filter(|version| names::kind_version(version));
    if version.is_none() {
        let message = "This is not a kind's version, which is 1 to 64 of letters, digits, `_`, \
                       `.` and `-`.";
        findings.add(at.clone(), message.to_owned());
    }
    version.map(|version| KindVersion(version.to_owned()))
}
