# SPDX-License-Identifier: Apache-2.0
"""The published language's models, each written from its schema in `contracts/schemas/`.

- `kinegraph.formats.runs`: the worker's calls, and a client's calls `start`, `read` and `message`.
- `kinegraph.formats.graphs`: a kind's manifest, and the lock file that holds a project's.
- `kinegraph.formats.access`: the form of a space's name, which the schemas state as a pattern.
- `kinegraph.formats.describe`: the description of the program.
- `kinegraph.formats.problem`: the body of a reply that refuses.
- `kinegraph.formats.model`: the models' base, with its one writer, and their bounds.

A folder here is named for a context of `crates/map.toml`, and the rest stand below them.
"""
