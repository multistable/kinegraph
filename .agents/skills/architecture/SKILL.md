---
name: architecture
description: "Where code goes and what it may use: the rows of the workspace, the six contexts and their layers, the members beside the Rust workspace, and how one context reaches another. Use before you add or move a crate, a module or a folder, add a port, an adapter, a route or a call to an outside system, make one context or row use another, or when `cargo xtask map` prints a finding."
---

# Architecture

Where a piece of code goes is a design decision, made before the code is written. This skill says how to make it, in three steps: the row, the context, the layer. The map that every step reads is [`crates/map.toml`](../../../crates/map.toml); the contexts and their words are [`docs/spec/contexts.md`](../../../docs/spec/contexts.md) and one page for each context beside it. The rules of how code is written are [`coding-style`](../coding-style/SKILL.md)'s, and of tests [`writing-tests`](../writing-tests/SKILL.md)'s.

Run `cargo xtask map` after a change that adds, moves or imports. Its finding names the file and what the map refuses; the mend is to put the code where the map allows it, never to bend the map. A change to the map is a pull request of its own, but for a line of `imports-also`, which stands with the crate that it names: `map` refuses the line with no such crate, and the crate's import with no such line.

## 1. The row

A row is a folder of `crates/`, and imports only the rows below it. From the top:

| Row | Holds |
|---|---|
| `hosts` | the programs; each composes the rest, and decides nothing |
| `cli` | the program's leaves, and the client of its HTTP API |
| `packs` | sets of kinds, built only on `sdk` and `formats`, as anyone's pack is |
| `contexts` | the six bounded contexts |
| `mechanisms` | closed formal machinery, such as a language and its evaluator, that knows no word of kinegraph |
| `sdk` | what a kind's work in Rust is written with |
| `formats` | the published language: a crate for each context, and one for what the program says of itself |
| `utils` | plumbing that carries no policy |

Ask, in this order:

1. **Does it decide something that a word of a context names?** It goes in `contexts`, in that context. Most code does.
2. **Does it know no word of kinegraph, and would be the same in another program?** A language, an evaluator, a parser of a standard: `mechanisms`. Plumbing with no policy: `utils`.
3. **Is it what another program reads of ours?** `formats`, in the crate of the context that owns the words.
4. **Does it only wire the others together?** `hosts`, or `cli` for a leaf.

Four rows import less than the order allows: a pack imports `sdk` and `formats` alone, a mechanism imports `utils` alone, a crate of `sdk` imports its own row, `formats` and `utils` alone, and a crate of `cli` imports its own row, `formats` and `utils` alone, but for the crates that `crates/map.toml` names with the contexts that each imports. Held by the check `map`.

## 2. The context

The six, from the top of the map: `intake` and `rehearsals` (strangers to each other), `runs`, `releases`, `graphs`, `access`. A context may use those below it, never one above or beside it. Held by the check `map`.

The test of a context is its words. Read its page's `## Language`:

- **A word the change needs is owned by a context:** the code goes in that context.
- **The change needs words of two contexts:** it goes in the higher one, which may use the lower. If it needs a higher context's words in a lower one, the design is upside down: see [talking across contexts](references/talking-across-contexts.md).
- **No context owns the word:** stop. Either a context's page gains the word, in a change that its owner reads, or the concept belongs to no context and goes in a lower row. A new context is earned only by a language of its own, and the map changes in a pull request of its own.

Reuse comes first: a page gains a word only where none that it owns or reads from below names the concept. The new word's line says which owned word it is not. A second word for a concept that has one is a fault, even where a page lists both. Held by a reader.

[Placement](references/placement.md) walks examples of each case.

## 3. The layer

Inside a context, code stands in one of six layers, from the top: `api`, `processes`, `application`, `infrastructure`, `ports`, `domain`. A layer imports its own and those below; only `hosts` imports `infrastructure`. A context has only the layers it needs, and a layer gets a folder only once it has code. Held by the check `map`.

| Layer | Holds | Never |
|---|---|---|
| `api` | adapters that are driven from outside, such as HTTP routes: each turns a request into a call, and what the call gives back into a reply | decides |
| `processes` | long coordination that keeps state across events | reaches a supplier but through a port |
| `application` | use cases: each applies the domain's decisions and talks to ports | holds a rule that the domain could state |
| `infrastructure` | adapters that drive a supplier, such as a database or a vendor: each is its context's only way in to its supplier | is imported by anything but a host |
| `ports` | the traits that the layers above call and something outside implements, an adapter or a runner, each with the suite that every implementation passes | holds an implementation |
| `domain` | the pure core: types and decisions | reads a clock, the network, the environment or a random source |

[Layers](references/layers.md) says how to choose between two, and when a port is earned.

## 4. The members beside the workspace

The repository's members are listed in [`members.toml`](../../../members.toml): what each holds, what it publishes, what it reads, and the checks it owes. A member reads another only through what that one publishes, as that file lists: `python` and `typescript` read `crates`, which publishes `contracts/` and the files beside it, and `ui` reads `typescript`. The six context names stand on a crate's folder, a folder of the Python package's models, `kinegraph/formats/`, a folder of each TypeScript package and a page of the specification. A folder of `kinegraph/formats/` or of a TypeScript package that names no context is refused: held by the check `map`. A folder or a module at the Python package's top that its order does not list is refused: held by the check `imports`. What a member reads: held by a reader.

## Before you finish

- The row, the context and the layer are each named in the change's description, with the word that decided the context.
- `cargo xtask map` and `cargo xtask verify` print nothing.
- A word that the change adds to a context is on that context's page, in the same change.
