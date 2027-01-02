// SPDX-License-Identifier: Apache-2.0
//! The check of a workflow's files: a file's text parsed into one JSON value, with where each
//! value in it is written, a document checked into its graph beside the lock file of its own
//! folder, and the lock file into its manifests; or refused with findings.
//!
//! The text is JSON as RFC 8259 writes it, and no more: no comment, no comma after the last
//! item, no text in single quotes, no number in hexadecimal or with a plus sign, no control
//! character in a text, outside a text no white space but JSON's four and no character beyond
//! ASCII, and one value. A pass over the text judges, apart, each character that JSON writes
//! nowhere or in a text only as an escape, and how deep the text nests, as `nesting` counts it:
//! one that nests deeper than [`nesting::DEEPEST`] is refused at the bracket that opens the level
//! past it, however deep it goes (bounds §1). Of the two faults, the pass's is the one written
//! first. The parser judges the rest. A `\u` escape that writes half of a surrogate pair
//! alone, which RFC 8259's grammar writes, is refused too, as `serde_json` refuses it: no
//! Unicode text can hold it.
//!
//! A text that is not JSON, or nests too deep, has one finding, the first fault in it, which
//! says why: where the pass and the parser both refuse it, the one that stands first in the
//! text, and the pass where both stand at one place. Only a text that is JSON has one for each
//! thing wrong in it: each number that no finite double holds, and the second of two keys of
//! one name in an object (document §7). Each number is taken as the double nearest to it, so
//! `1` and `1.0` are one value and a whole number past 2^53 is the double nearest to it
//! (types §2.6). A number with no fraction whose magnitude is at most 2^53 is kept as a whole
//! number, so that it is written with none, and `-0` as `0`: the same value, as the canonical
//! form writes it (types §2.6).
//!
//! A finding says where it is: `at`, a JSON Pointer, and, where the text is a file's, the file,
//! the line and the column, each counted from 1 and the column in code points; and what it found,
//! its rule, one of `graphs::Rule` (types §3). Where one sentence serves a value of another form
//! and one outside its bounds, the value chooses the rule. A
//! member of an object is written at its key, and any other value where it starts. Findings
//! stand in the order of the text, and of two at one key, the key's before its number's.
//! The check opens no file: it is given the text and the file's name.
//!
//! [`check`] makes the [`Graph`] of the document that a parsed text holds, beside the
//! [`LockFile`] of its own folder, or refuses the document with every finding of it. Only the
//! check makes a graph, and a document with any finding gives none (types §1); the graph holds the
//! manifests of the kinds that its nodes name. This build checks a node of `on_start`, `transform`,
//! `switch`, `wait` and `receive`, and of an effect or a mounted process by its kind's manifest: the
//! fields of the document, of its nodes and of its edges, and their forms; its ids, edges, ports and
//! triggers, and an edge on the port `error` (document §7, 1 to 7); that a node of more than one
//! in-edge names its join (foundations §2.2); what kinds §9 refuses of the five; and of a node of a
//! kind that has a manifest its `retry`, which a mounted process's takes none of,
//! `timeout_seconds` and configuration, as the manifest gives them (manifest §2, §3). It
//! refuses a join that needs its in-edges to agree, on a node where they never do, a node that emits
//! more than once on a port in the region that a receive opens, and the output's read of a node of
//! that region or of what the receive emitted (foundations §2.1, types §2.2), as
//! `structure/regions.rs` and `forms/reads.rs` say. It judges what a read names and not the type of
//! what is there: no read is typed. It refuses a kind with a namespace whose manifest the lock file
//! does not hold. It refuses a node of any other kind, of a process that takes turns or of a
//! trigger, a wait's `until`, a message edge, an edge on a port that does not close, a call at the
//! whole whose answer turns on an argument that this build does not type, as `forms/whole.rs` says,
//! and `non_retryable_error_types` and `connection`, where the node of an effect or a mounted
//! process or its kind's manifest states them, with a finding that says "This build does not check"
//! and what: the kind with its version, the port, the call by its function, or the field by its
//! name; and so a
//! reference, a base, an anchor or `$schema` in a schema that a node states for a position of a
//! port, and, in a port's schema that leaves a position to the node, a `$schema` that is not the
//! one text of 2020-12, whatever draft it names; and, with a finding that says "This build does not
//! read whether this position takes an expression" and the keyword, an expression at a position
//! that takes a literal as far as the check reads `config`, where a keyword of the schema that holds
//! the position may give it a schema that the check does not read, and so a text with `{{` there,
//! whatever the position that holds it takes, until it is declared beside that keyword with an
//! `x-takes` of its own. A position that takes a secret
//! holds the read of one alone, as `forms/reads.rs` says, and what an expression takes whole is
//! judged as `forms/whole.rs` says (document §7, item 15). A node's schema holds no `x-stated-by`
//! either. A schema is kept as written, but for a manifest's schema of a port, in which each
//! position that the node states is the node's schema. Each expression is parsed as `JSONata`
//! within its bounds, and each guard built as an expression or a predicate within its own (bounds
//! §2), before the graph is made (bounds §6, B2): one past a bound, not read, or that writes what
//! document §4 refuses is a finding at it. Each slot of a template, a text with a slot at a
//! position that takes one, is parsed as a path within the bounds of an expression, before the
//! graph is made too, as `forms/template.rs` says. Each position that takes an expression or a template, and an example's
//! `with`, refuses an object with the key `$expr` that is no expression, one with another key or
//! whose `$expr` is not text: it is no literal either; and a position that takes either
//! refuses a literal text that is a path from a source (document §4, §7, items 10 and 12). A
//! position that takes no expression refuses an object with `$expr` at any depth of the literal
//! written there. Each literal in such a node's configuration is held to its kind's `config` at its
//! position by the one validator, and each literal part of an object or a list beside an expression
//! or a template at its own, where a schema reaches it; what stands beside such a position is the
//! run's (manifest
//! §2). A node's [`Shape`] holds its work: a trigger's event and input mapping, a transform's
//! value, a choice's cases, each with its [`Guard`], default and mode, a wait's length, each value
//! by its form, a receive's name, the validator of its messages' payloads and its cap, and an
//! effect's `retry` and `timeout_seconds`, each field the node's, else its manifest's, else document
//! §2's, with the schema of its `main`, in which a position that the
//! manifest leaves to the node is the node's schema; its configuration, each field [`Formed`] as a
//! literal, an [`Expression`] or a [`Template`] by what its position takes, the validator of its
//! kind's `config`,
//! and the failures that its kind states. A mounted process's holds what an effect's does but
//! `retry` and `main`: in their place each port of its manifest, with whether it closes, its cap
//! and its schema, and the messages that it takes. A document's findings stand in the order of the
//! places that they point at, as the file writes them, and then by message as text (types §3).
//!
//! [`digest`] gives the digest of a value: the SHA-256 of its canonical form, as RFC 8785
//! writes it (document §1, deployments §1). The check makes every digest: a graph's is of its
//! document as written, in which a field that is left out is not filled in and the order of
//! `nodes` is kept, and a manifest's of the manifest as written (manifest §5). A graph gives the
//! manifests of the kinds that its document names and that are not kinegraph's own, each once,
//! by kind and then by version, which a revision holds beside the document (deployments §1).
//!
//! [`check_lock_file`] makes the [`LockFile`] that a project's parsed `kinds.lock.json` holds, its
//! manifests each by its kind and version, or refuses it with every finding of it; a lock file with
//! any finding gives none, and [`LockFile::empty`] is the one of a project of no kinds of its own
//! (manifest §5). It refuses two manifests of one kind and version, at the second, and a manifest's
//! kind with no namespace. An effect's manifest, and that of a mounted process, one that names a
//! `runner`, it checks as manifest §7 refuses it, its examples held to it (item 10), but for the
//! error types that `non_retryable_error_types` names (item 12), and with a mounted process's
//! `node_ports` refused as not checked. Of the manifest of a process that takes turns and of a
//! trigger's it reads the shape, the kind and the version alone. An `x-takes` of `config` that the
//! check does not read is refused as not checked where it stands, as `forms/takes/marks.rs` says.
//! Where it reads the type of a position in a manifest's schema, a `$ref`, a `$dynamicRef`, an `anyOf`
//! and a `oneOf` are refused as not checked, since it reads none of them. Each schema of a manifest
//! that it checks whole, `config`, that of each port and of each message and each failure's
//! `details`, is read by the one validator, once; a reference in it leads inside it, and what the validator does not read
//! is refused in a sentence of ours. A document's schemas are read alike, as `read.rs` says.
//!
//! [`check_manifest`] judges one manifest alone, as [`check_lock_file`] judges each in its list,
//! its findings pointing into the manifest, and gives beside them the manifest's kind and
//! version where both are written in their forms. [`LockFile::of`] makes the lock file of
//! manifests so judged, which holds each kind and version once, or names each given more than
//! once. [`named`] reads a document's workflow's name and the kind of each of its nodes, with its
//! version, by their forms alone, judging nothing; not the kinds that a configuration lists in a
//! field that its kind's manifest marks `node_kinds`. A finding is the
//! format's, `graphs::Finding`, its place in a file the format's `graphs::Location`; a deployment's
//! has none (types §3).
//! [`NODE_FIELDS`] and [`RUN_FIELDS`] state once the fields at which a node is read and the keys
//! of the run, in document §4's order, by which the check judges a read and the machine builds
//! what a run's expressions read, and [`positions`] where each value of a node and the output
//! stands in its document, by which the check's reads of those values and the machine's failures
//! point at it; the check's other findings, and its reads of an edge's guard, point where it read
//! each value.

mod attempts;
mod check;
mod digest;
mod findings;
mod forms;
mod graph;
mod kinds;
mod lock;
mod manifested;
mod names;
mod parse;
mod read;
mod scan;
mod structure;

pub use check::check;
pub use digest::digest;
pub use forms::reads::{NODE_FIELDS, RUN_FIELDS};
pub use graph::positions;
pub use graph::{
    Case, Choice, DurationSeconds, Edge, Effect, Expression, Formed, Graph, Guard, Manifested,
    Mode, Mounted, Node, Port, Receive, Retry, Shape, Template, Transform, Trigger, Wait,
};
pub use lock::{LockFile, Manifest, ManifestFindings, check_lock_file, check_manifest};
pub use names::{Named, named};
pub use parse::{Parsed, parse};
