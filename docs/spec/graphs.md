# Graphs

What a workflow's document says, and whether it is right: the document, the graph it states, the kinds its nodes are of, and the check that turns a document into a checked graph or refuses it, and that refuses a manifest or a lock file, each with findings, and gives the findings of a scenario's file that it cannot parse, whose refusal is rehearsals' (scenario §6).

**What it may use:** access alone: to know in which space a document is read, and what a secret's name is.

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
| **error** | [errors](errors.md) |
| **error type** | [errors](errors.md) |
| **details** | [errors](errors.md) |
| **stated failure** | [errors](errors.md) |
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
| **names**, of a document and a kind | [document](document.md) |
| **shape** | [manifest](manifest.md) |
| **version**, of a kind | [document](document.md) |
| **effect** | [manifest](manifest.md) |
| **mounted**, of a process | [manifest](manifest.md) |
| **example** | [manifest](manifest.md) |
| **lock file** | [manifest](manifest.md) |
| **cap** | [foundations](foundations.md) |
| **choice** | [foundations](foundations.md) |
| **map** | [foundations](foundations.md) |
| **collect** | [foundations](foundations.md) |
| **receive** | [foundations](foundations.md) |
| **process** | [foundations](foundations.md) |
| **call** | [foundations](foundations.md) |
| **approval node** | [foundations](foundations.md) |
| **destination** | [types](types.md) |
| **path** | [types](types.md) |
| **position** | [types](types.md) |
| **`unknown`** | [types](types.md) |
| **exact, loose** | [types](types.md) |
| **missing** | [types](types.md) |
| **may be missing** | [types](types.md) |
| **sure** | [types](types.md) |
| **refinement** | [types](types.md) |
| **stated type** | [types](types.md) |
| **expression** | [types](types.md) |
| **template** | [types](types.md) |
| **predicate** | [types](types.md) |
| **rule**, of a finding | [types](types.md) |

Owns, defined here:

| Word | Meaning |
|---|---|
| **finding** | what the check reports of a document, a manifest or a lock file that it refuses, or of a scenario's file that it cannot parse: where, and what is wrong. The [types](types.md) page states its form (§3) |
| **provider** | code whose kinds an outside system's catalogue defines, which serves that system and runs outside the server. Its kinds have manifests, as every kind that is not kinegraph's own has |

**Reads from below:** a space and a principal from access, when a document is checked for one, and from access a secret's name and how long it may be, which a configuration reads; and a connection, which a node names.

Never says what these pages list as never said, and says what they say instead: [document](document.md), [manifest](manifest.md), [types](types.md), [errors](errors.md), the [foundations](foundations.md) and [kinds](kinds.md).

**Translates at:** **finding**: the repository's own word, in the root hub, is a report of a fault in the tree; here it is what the check says of a document, a manifest, a lock file, or a scenario's file that it cannot parse. **rule**: the tools' own word, in `tools/AGENTS.md`, is a norm that code is held to; here, of a finding, it is the name of what the check found. **port**: here a node's named output; in the code's layers, a trait that an adapter or a runner implements. **process**: here a node that stays open while its work waits for events; in the code's layers, the layer `processes`, of long coordination that keeps state across events. **event**: intake delivers an event; graphs says only what type it has. **version**: here a kind's, what follows `@` in its name; the version of a format, which the check reads in a document, a manifest and a lock file, is the [versions](versions.md) page's (§1).

## Laws

graphs keeps these laws, stated where they stand: L15 and L16 of the [foundations](foundations.md), L18 of the [foundations](foundations.md) with the [types](types.md) page, and T1, T2, T4 and T5 of the [types](types.md) page.

## Why

**Why graphs is at the bottom of the contexts it serves.** A document can be read and checked with no run, no deployment and no server: the command line's `check` works offline. Anything above may ask whether a document is right; graphs asks nothing of them. The alternative, a check that reads what is live, was rejected: whether a text is right would then depend on when it is asked.

**Why the catalogue of kinds is graphs'.** A kind is what a node may be, so its manifest is part of what a document may say. Kept apart, the check would need a second context to answer whether a node is well formed.
