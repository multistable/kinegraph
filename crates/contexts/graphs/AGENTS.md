`crates/contexts/graphs/` is the context graphs: what a workflow's document says, and whether it is right. Its page is [`docs/spec/graphs.md`](../../../docs/spec/graphs.md). The hubs above it hold for it too.

## Rules

- **graphs uses access alone,** and reads from it a secret's name, as `SecretName` reads one, and the longest that such a name may be, `Space::LONGEST`. Held by a reader. The check `map` holds that no crate of graphs imports a crate of a context above it.
- **Change this file with a change that adds a crate to the context or a rule of its own.**

## Map

- [`domain/check`](domain/check/AGENTS.md): the check of a workflow's files: a text parsed as strict JSON, a document checked into its graph beside its lock file, a lock file or a manifest alone, a document's names read by form; or refused with findings.

## Language

Owns, as its page defines them, the words of [`docs/spec/graphs.md`](../../../docs/spec/graphs.md)'s `## Language`. What it never says, and says at a boundary instead, are its page's.
