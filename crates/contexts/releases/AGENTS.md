`crates/contexts/releases/` is the context releases: what is live, and how it got there. Its page is [`docs/spec/releases.md`](../../../docs/spec/releases.md), and its deployments' [`docs/spec/deployments.md`](../../../docs/spec/deployments.md). The hubs above it hold for it too.

## Rules

- **releases uses graphs and access, and no context above it: it never asks runs.** Held by the check `map`.
- **What keeps the deployments judges nothing:** a revision is kept as the texts that were given, and read back byte for byte, so before a build uses what it reads, it holds it to the workflow and the digest that it was kept under, and checks again, by one check, a revision that a deployment states by its digest or whose graph a start or a run's step asks for; texts that it cannot hold so are the server's fault wherever they are read (the deployments hub). A deployment is kept all of it or none of it, numbered in its space from 1 with no gap, and only over the number that it was judged against, which it compares and keeps in one step, so no two deployments of a space share a number; a revision is never changed or dropped, and is found for its own workflow alone, in no stated order; names are ordered as their bytes compare, and a list of workflows starts past any `after`, a workflow's name or not, and holds a workflow that a deployment retired, with no revision; a deployment is read back by its number whole, who made it, when, whether it pruned, its labels, its evidence, an empty object among them, and its changes, with what differs in a change of `changed` in the order given, and a number that names none is none. Held by the port's suite, which each adapter passes and `an_adapter_that_keeps_to_the_port_passes` runs, and by `an_adapter_with_a_fault_breaks_its_clause`, which holds the suite to each clause; and by each adapter's own tests, for the one step, with two connections to its store, since the suite's adapters answer at once, and for a keep that its store does not serve, whose deployment is kept whole or not at all, since only an adapter can make its store fail a keep part of the way through.
- **Change this file in the change that adds a crate to the context, or a rule of its own.**

## Map

- [`api/release-calls`](api/release-calls/AGENTS.md): `deploy`, `plan` and `deployment` as calls.
- [`application/deploying`](application/deploying/AGENTS.md): what releases' calls ask, to deploy and to read what was deployed; and what a start asks of releases, a workflow's live revision, and what a start or a run's step asks, a kept revision's checked graph.
- `ports/kept-deployments`: the port by which releases keeps the deployments of each space, whole, and the revisions that they made live, and reads back what is live, the space's workflows, retired ones among them, a revision by its digest, the live revision of one workflow and a deployment by its number; what its adapters share, a digest, a workflow's name and a deployment's number, each read as a store keeps it, and the lists of what differs, written and read back; the suite that each adapter passes; and, in its tests, `keeping.rs`, an adapter in memory that its callers' tests include by its path.
- [`infrastructure/releases-postgres`](infrastructure/releases-postgres/AGENTS.md): releases' tables in Postgres, the moves that make them, and the adapter of `ports/kept-deployments` and of access's `deployed-spaces`, with the rules of its own hub.
- [`infrastructure/releases-sqlite`](infrastructure/releases-sqlite/AGENTS.md): releases' tables in SQLite, the move that makes them, and the adapter of `ports/kept-deployments` and of access's `deployed-spaces`, with the rules of its own hub; and, in its tests, `kept.rs`, a revision and a deployment to keep, and `answer.rs`, how a call answered, which the Postgres adapter's tests include by their path.
- [`domain/deployments`](domain/deployments/AGENTS.md): what a deployment refuses, by its first two stages (deployments §3, §8), and what it makes: the revisions that it states made live over what is live in a space, with the changes that it makes and what differs in each (deployments §1, §5, §6), with the rules of its own hub; and, in its tests, `kept_texts.rs`, how a test writes a revision's texts and keeps it under the digest that they make, which other crates' tests include by its path.

## Language

Owns the words that [its page](../../../docs/spec/releases.md) lists, each as the page that it names defines it; among them a deployment's label, whose type releases' format states, while a run's label stays runs' word.

Reads from below: a space's name and the permissions `deploy`, `plan` and `read`, from access's format; a call in a space, a reply and a problem, and the reading of a call's body, from access's `requests`; what a document names, the check of a document and of a manifest alone, the lock file of manifests, the checked graph, its manifests, the document that the check read and a digest, from graphs' check; a workflow's name, a node's id, a kind with its version, a digest, a finding, an instant and a value's bound, from graphs' format; the refusal and its reasons, a change and what differs in it, a deployment read back, a plan's reply and labels, from releases' format.

What it never says, and what it says at a boundary instead, are its page's.

## Commands

```sh
cargo test --package kinegraph-kept-deployments  # what a store keeps as texts and as a number, a read's refusal as a keep's, and the port's suite, against an adapter that keeps to it and each fault
```
