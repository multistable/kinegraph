// SPDX-License-Identifier: Apache-2.0
//! The check of a project's lock file, `kinds.lock.json`: an object of `lock` and `kinds`, with
//! one manifest for each kind and version, in whatever order the list stands (manifest §5, §7).
//!
//! Each manifest's shape, kind and version are read, and its kind has a namespace: kinegraph's
//! own kinds, which have none, are carried by the check (manifest §1). An effect's manifest and
//! that of a mounted process, a process that names a `runner`, are checked as manifest §7 refuses
//! them, their examples held to them as `example.rs` says (item 10), but for the error types that
//! an effect's `non_retryable_error_types` names (item 12), and with a mounted process's
//! `node_ports` refused as not checked; of the manifest of a process that takes turns or of a
//! trigger no more is read.
//! Where it reads the type of a position in a manifest's schema, a `$ref`, a `$dynamicRef`, an
//! `anyOf` and a `oneOf` are refused as not checked, as `schemas.rs` says, and so is each `x-takes`
//! that it does not read, as `forms/takes/marks.rs` says. Held by
//! `of_a_process_that_takes_turns_and_a_trigger_the_shape_kind_and_version_alone_are_read`,
//! `an_effect_s_manifest_takes_its_fields_and_states_the_required_ones`,
//! `a_mounted_process_s_manifest_takes_its_fields_and_states_the_required_ones`,
//! `a_ref_where_the_type_of_a_position_is_read_is_refused_as_not_checked` and
//! `an_x_takes_that_the_walk_of_config_does_not_come_to_is_refused_where_it_stands`.
//!
//! A manifest is judged one way, alone or in a lock file: once its file is parsed,
//! [`check_manifest`] judges one as [`check_lock_file`] judges each in its list, with the same
//! findings, each pointing into the manifest. The bound of nesting is the parse's, of each file
//! as given (bounds §1), so a manifest that a file of its own holds within the bound may stand
//! past it in a lock file. [`LockFile::of`] gathers manifests that were judged alone, and
//! [`check_lock_file`] those of its list, through one gathering: each kind and version once.

mod effect;
mod example;
mod mounted;
pub(crate) mod schemas;
mod stated;

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::num::NonZeroU32;

use graphs::{Digest, Example, Finding, KindAndVersion, KindName, KindVersion, Name, Rule};
use pointer::Pointer;
use serde_json::{Map, Value};

pub(crate) use self::mounted::{cap, closes};
use self::stated::Schemas;
use crate::check::list;
use crate::digest::digest;
use crate::findings::{Findings, Format, Object};
use crate::parse::Parsed;

/// A kind's name and its version: what a lock file holds a manifest by, and a graph its
/// manifests, in the order of the two names, which is that of their texts.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Key(KindName, KindVersion);

impl Key {
    /// Returns the key of `kind` at `version`.
    pub(crate) fn of(kind: &KindName, version: &KindVersion) -> Self {
        Self(kind.clone(), version.clone())
    }

    /// Returns the kind and its version, written `name@version` (document §2).
    pub(crate) fn written(&self) -> KindAndVersion {
        KindAndVersion::of(&self.0, &self.1)
    }
}

/// The fields that a lock file takes (manifest §5).
const LOCK_FILE: [&str; 2] = ["lock", "kinds"];

/// A manifest's shapes, by name (manifest §1, providers §2). Which sort a process is of, its
/// `runner` says, and [`manifest`] reads.
const SHAPES: [(&str, Written); 3] = [
    ("effect", Written::Effect),
    ("process", Written::Process),
    ("trigger", Written::Trigger),
];

/// The shape that a manifest says that it is of, a process's as one of its two sorts (manifest §1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Written {
    /// An effect, whose manifest is checked whole.
    Effect,
    /// A process that takes turns, of whose manifest the shape, the kind and the version are read.
    Process,
    /// A mounted process, which names a `runner`, whatever value that holds, and whose manifest is
    /// checked whole.
    Mounted,
    /// A trigger, of whose manifest the shape, the kind and the version are read.
    Trigger,
}

/// A project's lock file, checked: its manifests, each by its kind and version (manifest §5).
///
/// Only the check makes one: from a file that it takes, from manifests that it judged alone
/// ([`LockFile::of`]), or for a project that keeps no manifests.
#[derive(Debug, Clone)]
pub struct LockFile {
    /// The manifests, by the kind's name and then its version, each as written.
    manifests: BTreeMap<Key, Manifest>,
}

/// What refuses a manifest judged alone: its kind and version, where both are written in their
/// forms, and its findings, each pointing into the manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestFindings {
    /// The manifest's kind and version, where both are written in their forms, kinegraph's own
    /// among them; none where either is not.
    pub kind: Option<KindAndVersion>,
    /// Every finding of the manifest, in the order of the places that they point at, and then
    /// by message as text (types §3).
    pub findings: Vec<Finding>,
}

/// A kind's manifest, for one of its versions, as the check takes it, alone or in a lock file
/// (manifest §1). Two are equal where they were written alike: what is read of one is read of
/// what it writes.
#[derive(Debug, Clone)]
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
    /// The schemas of the manifest that the validator read once, by which a node's literals are
    /// held and which its shape hands a run; none of a process that takes turns or of a trigger,
    /// whose schemas are not read.
    schemas: Schemas,
    /// The manifest's examples, which the check held to its schemas, as the formats state one;
    /// none of a process that takes turns or of a trigger, whose examples are not read.
    examples: Vec<Example>,
}

impl PartialEq for Manifest {
    fn eq(&self, other: &Self) -> bool {
        (
            &self.kind,
            &self.version,
            self.shape,
            &self.written,
            &self.digest,
        ) == (
            &other.kind,
            &other.version,
            other.shape,
            &other.written,
            &other.digest,
        )
    }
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

    /// Returns the manifests, by the kind's name and then its version, each compared as text.
    pub fn manifests(&self) -> impl Iterator<Item = &Manifest> {
        self.manifests.values()
    }

    /// Returns the manifest of `kind` at `version`, where the lock file holds one.
    #[must_use]
    pub fn manifest(&self, kind: &KindName, version: &KindVersion) -> Option<&Manifest> {
        self.manifests.get(&Key::of(kind, version))
    }

    /// Returns the lock file of `manifests`, each judged alone by [`check_manifest`], gathered as
    /// [`check_lock_file`] gathers the manifests of its list: each kind and version once. The
    /// judgment after the parse is one; the bound of nesting is the parse's, of each file as
    /// given (bounds §1), so a manifest that was taken alone may nest too deep for a lock file to
    /// list it.
    ///
    /// # Errors
    ///
    /// Returns each kind and version of which more than one manifest is given, once each, in
    /// the order in which the second of each is given; such manifests give no lock file.
    pub fn of(manifests: impl IntoIterator<Item = Manifest>) -> Result<Self, Vec<KindAndVersion>> {
        let given = manifests
            .into_iter()
            .map(|manifest| ((), manifest.key(), Some(manifest)));
        let (manifests, again) = gathered(given);
        let mut named: Vec<KindAndVersion> = Vec::new();
        for ((), key) in again {
            let written = key.written();
            if !named.contains(&written) {
                named.push(written);
            }
        }
        if named.is_empty() {
            Ok(Self { manifests })
        } else {
            Err(named)
        }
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

    /// Returns the kind and its version, written `name@version` (document §2).
    #[must_use]
    pub fn kind_and_version(&self) -> KindAndVersion {
        KindAndVersion::of(&self.kind, &self.version)
    }

    /// Returns what a lock file holds the manifest by.
    fn key(&self) -> Key {
        Key::of(&self.kind, &self.version)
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
    #[must_use]
    pub fn written(&self) -> &Map<String, Value> {
        &self.written
    }

    /// Returns the schemas of the manifest that the validator read once: an effect's or a mounted
    /// process's; none of another's.
    pub(crate) fn schemas(&self) -> &Schemas {
        &self.schemas
    }

    /// Returns the port `name` as the manifest writes it, where it states one.
    pub(crate) fn port(&self, name: &Name) -> Option<&Value> {
        self.written.get("ports")?.get(&name.0)
    }

    /// Returns whether the manifest, a mounted process's, states the port `name` and does not say
    /// that it closes (manifest §3).
    pub(crate) fn leaves_open(&self, name: &Name) -> bool {
        self.shape == Written::Mounted && self.port(name).is_some_and(|port| !closes(port))
    }

    /// Returns the first, by name, of the ports that the manifest, a mounted process's, states and
    /// on which one firing emits more than once (manifest §3); none where each emits once.
    pub(crate) fn emits_again(&self) -> Option<&Name> {
        let again =
            |name: &&Name| (self.port(name).and_then(cap)).is_some_and(|cap| cap > NonZeroU32::MIN);
        (self.schemas.ports.keys()).find(|name| self.shape == Written::Mounted && again(name))
    }

    /// Returns the examples of an effect's manifest or a mounted process's, in the order that it
    /// writes them, each held to the manifest's schemas (manifest §4, §7 item 10); none of a
    /// process that takes turns or of a trigger, whose examples this build does not read. Which example a rehearsal answers
    /// from is the rehearsal's to say.
    #[must_use]
    pub fn examples(&self) -> &[Example] {
        &self.examples
    }
}

/// Returns the lock file that `parsed` holds, or the findings that refuse it, in the order of
/// the places that they point at, and then by message as text (types §3).
///
/// The check refuses a lock file that is not an object of `lock`, which is `1`, and `kinds`, a
/// list of manifests; that holds two manifests of one kind and version, at the second; and each
/// manifest whose shape, kind or version is not written as manifest §1 writes them, or whose
/// kind has no namespace. Of an effect's manifest and a mounted process's it refuses what manifest
/// §7 refuses, but for the error types that `non_retryable_error_types` names (item 12), and of a
/// mounted process's `node_ports`, as not checked. Of the manifest of a process that takes turns
/// and of a trigger's it reads no more.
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

/// Returns the manifest that `parsed` holds, judged alone as [`check_lock_file`] judges each
/// manifest in its list, or what refuses it: its kind and version where both are written in
/// their forms, and its findings, which point into the manifest, in the order of the places
/// that they point at, and then by message as text (types §3).
///
/// # Errors
///
/// Returns every finding of the manifest, with its kind where it is read; a manifest with any
/// finding is not given.
pub fn check_manifest(parsed: &Parsed) -> Result<Manifest, ManifestFindings> {
    let mut findings = Findings::default();
    let read = manifest(&mut findings, &Pointer::root(), parsed.value());
    match read.manifest {
        Some(manifest) if findings.is_empty() => Ok(manifest),
        Some(_) | None => Err(ManifestFindings {
            kind: read
                .written
                .map(|(kind, version)| KindAndVersion::of(&kind, &version)),
            findings: findings.located(parsed),
        }),
    }
}

/// Returns the lock file that `value` holds, where every field that it needs was read.
fn lock_file(findings: &mut Findings, value: &Value) -> Option<LockFile> {
    let at = Pointer::root();
    let object = findings
        .object(&at, value, Object::LockFile, &LOCK_FILE)
        .ok()?;
    findings.version(&at, object, Format::LockFile);
    let kinds = findings
        .required(&at, object, Object::LockFile, "kinds")
        .ok()?;
    let manifests = list(findings, &at.key("kinds"), kinds, manifest)?;
    let read = manifests
        .into_iter()
        .filter_map(|read| Some((read.at, read.key?, read.manifest)));
    let (manifests, again) = gathered(read);
    for (at, key) in again {
        let quoted = Value::from(key.written().0);
        let message = format!(
            "The lock file holds a manifest of {quoted} before this one, and it holds one manifest \
             for each kind and version."
        );
        findings.add(at, Rule::StatedTwice, message);
    }
    Some(LockFile { manifests })
}

/// Returns the first manifest of each kind and version that `read` gives, by its kind and
/// version, and each other that it gives of a kind and version given before, with its `at` and
/// its key, in the order given. A manifest given as none, which was refused, holds its kind
/// and version all the same, so that a second of them is found.
fn gathered<At>(
    read: impl IntoIterator<Item = (At, Key, Option<Manifest>)>,
) -> (BTreeMap<Key, Manifest>, Vec<(At, Key)>) {
    let mut held = BTreeMap::new();
    let mut again = Vec::new();
    for (at, key, manifest) in read {
        match held.entry(key) {
            Entry::Vacant(vacant) => {
                vacant.insert(manifest);
            }
            Entry::Occupied(occupied) => again.push((at, occupied.key().clone())),
        }
    }
    let manifests = held
        .into_iter()
        .filter_map(|(key, manifest)| manifest.map(|manifest| (key, manifest)))
        .collect();
    (manifests, again)
}

/// A manifest, read, whatever else is found of it.
struct Read {
    /// Where it stands.
    at: Pointer,
    /// Its kind's name and version as written, where both are written in their forms,
    /// kinegraph's own among them.
    written: Option<(KindName, KindVersion)>,
    /// What a lock file holds it by, where its kind, with a namespace, and its version were read.
    key: Option<Key>,
    /// The manifest, where its shape was read too.
    manifest: Option<Manifest>,
}

/// Returns a manifest, read.
fn manifest(findings: &mut Findings, at: &Pointer, value: &Value) -> Read {
    let mut read = Read {
        at: at.clone(),
        written: None,
        key: None,
        manifest: None,
    };
    let Some(object) = value.as_object() else {
        let message = "A manifest is an object, and this value is not one.";
        findings.add(at.clone(), Rule::WrongForm, message.to_owned());
        return read;
    };
    let shape = findings
        .required(at, object, Object::Manifest, "shape")
        .ok();
    let shape = shape.and(findings.one_of(at, object, "shape", &SHAPES).ok().flatten());
    let shape = shape.map(|shape| match shape {
        Written::Process if object.contains_key("runner") => Written::Mounted,
        Written::Effect | Written::Process | Written::Mounted | Written::Trigger => shape,
    });
    let kind = findings.required(at, object, Object::Manifest, "kind").ok();
    let kind = kind.and_then(|kind| kind_name(findings, &at.key("kind"), kind));
    let version = findings
        .required(at, object, Object::Manifest, "version")
        .ok();
    let version = version.and_then(|version| kind_version(findings, &at.key("version"), version));
    read.written = kind.clone().zip(version.clone());
    let kind = match kind {
        Some(kind) if kind.is_own() => {
            let message = "A lock file holds the manifests of kinds that have a namespace, and a \
                           kind with none is one of kinegraph's own, whose manifest the check \
                           carries.";
            findings.add(at.key("kind"), Rule::OwnKindManifest, message.to_owned());
            None
        }
        kind => kind,
    };
    let namespace = kind.as_ref().and_then(KindName::namespace);
    let schemas = match shape {
        Some(Written::Effect) => effect::judge(findings, at, object, namespace),
        Some(Written::Mounted) => mounted::judge(findings, at, object, namespace),
        Some(Written::Process | Written::Trigger) | None => Schemas::default(),
    };
    read.key = kind
        .as_ref()
        .zip(version.as_ref())
        .map(|(kind, version)| Key::of(kind, version));
    read.manifest = kind
        .zip(version)
        .zip(shape)
        .map(|((kind, version), shape)| Manifest {
            kind,
            version,
            shape,
            written: object.clone(),
            digest: digest(value),
            schemas,
            examples: match shape {
                Written::Effect | Written::Mounted => example::examples(object),
                Written::Process | Written::Trigger => Vec::new(),
            },
        });
    read
}

/// Returns the kind's name that `value` writes, with a finding where it is none (manifest §1).
fn kind_name(findings: &mut Findings, at: &Pointer, value: &Value) -> Option<KindName> {
    let name = value.as_str().and_then(KindName::written);
    if name.is_none() {
        let message = "This is not a kind's name, which is a namespace and a dot, and then 1 to \
                       128 of letters, digits, `_`, `.` and `-`.";
        findings.add(at.clone(), Rule::NotAName, message.to_owned());
    }
    name
}

/// Returns the kind's version that `value` writes, with a finding where it is none.
fn kind_version(findings: &mut Findings, at: &Pointer, value: &Value) -> Option<KindVersion> {
    let version = value.as_str().and_then(KindVersion::written);
    if version.is_none() {
        let message = "This is not a kind's version, which is 1 to 64 of letters, digits, `_`, \
                       `.` and `-`.";
        findings.add(at.clone(), Rule::NotAName, message.to_owned());
    }
    version
}
