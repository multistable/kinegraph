# Graphs

What a workflow's document says, and whether it is right: the document, the graph it states, the kinds its nodes are of, and the check that turns a document into a checked graph or refuses it with findings.

**What it may use:** access alone, to know in which space a document is read.

## Language

Owns, each word with the page that defines it:

| Word | Defined on |
|---|---|
| **document** | [foundations](foundations.md) |
| **graph** | [foundations](foundations.md) |
| **node** | [foundations](foundations.md) |
| **edge** | [foundations](foundations.md) |
| **port** | [foundations](foundations.md) |
| **join** | [foundations](foundations.md) |
| **guard** | [foundations](foundations.md) |
| **region** | [foundations](foundations.md) |
| **reference** | [foundations](foundations.md) |
| **trigger** | [foundations](foundations.md) |
| **check** | [foundations](foundations.md) |
| **canonical form** | [foundations](foundations.md) |
| **error code** | [foundations](foundations.md) |
| **kind** | [types](types.md) |
| **manifest** | [types](types.md) |
| **type** | [types](types.md) |
| **fit** | [types](types.md) |
| **interface** | [types](types.md) |
| **read** | [types](types.md) |
| **schema** | [foundations](foundations.md) |
| **digest** | [document](document.md) |
| **configuration** | [document](document.md) |
| **namespace** | [document](document.md) |
| **event, of a trigger** | [document](document.md) |
| **output** | [document](document.md) |
| **source** | [document](document.md) |
| **slot** | [document](document.md) |
| **subject** | [document](document.md) |
| **shape** | [manifest](manifest.md) |
| **effect** | [manifest](manifest.md) |
| **example** | [manifest](manifest.md) |
| **lock file** | [manifest](manifest.md) |

Owns, defined here:

| Word | Meaning |
|---|---|
| **finding** | what the check reports of a document that it refuses: where, what is wrong and the mend. The [types](types.md) page states the check's findings |
| **provider** | an outside system whose catalogue defines kinds. Its kinds have manifests like any other kind's |

**Reads from below:** a space and a principal from access, when a document is checked for one.

Never says, with what it says instead:

| Not said | Said |
|---|---|
| binding, bindable | a read; a field that takes an expression |
| condition, as the name of a node's or an edge's field | guard, which is written `when` |
| source node | trigger |
| registry | the lock file |
| contract, of a kind | manifest |
| step type | kind |
| dynamic, untyped | `unknown` |
| compatible, subtype | fit |
| closed and open, of an object | exact and loose |

**Translates at:** **finding**: the tool's own word, in the root hub, is a report of a fault in the tree; here it is what the check says of a document. **port**: here a node's named output; in the code's layers, a trait that an adapter implements. **event**: intake delivers an event; graphs says only what type it has.

## Laws

graphs keeps these laws, stated where they stand: L15 and L16 of the [foundations](foundations.md), L18 of the [foundations](foundations.md) with the [types](types.md) page, and T1, T2, T4 and T5 of the [types](types.md) page.

## Why

**Why graphs is at the bottom of the contexts it serves.** A document can be read and checked with no run, no deployment and no server: the command line's `check` works offline. Anything above may ask whether a document is right; graphs asks nothing of them. The alternative, a check that reads what is live, was rejected: whether a text is right would then depend on when it is asked.

**Why the catalogue of kinds is graphs'.** A kind is what a node may be, so its manifest is part of what a document may say. Kept apart, the check would need a second context to answer whether a node is well formed.
