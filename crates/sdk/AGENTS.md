`crates/sdk/` is the row `sdk`: what a kind's work is written with in Rust ([`crates/map.toml`](../map.toml)). [`crates/AGENTS.md`](../AGENTS.md) holds for it too. Its words are the pages': a manifest's and a lock file's are the [manifest page](../../docs/spec/manifest.md)'s, a failure's the [errors page](../../docs/spec/errors.md)'s, and a job's the [worker page](../../docs/spec/worker.md)'s. The Python package writes the same kinds, and its hub, [`python/AGENTS.md`](../../python/AGENTS.md), says what the two share.

## Rules

- **A crate of the row imports `formats` alone,** so that a kind's author takes no part of the engine with the library. A dependency of tests alone is not read. Held by the check `map`.
- **A manifest is worked out of a handler's types, never written by hand** (manifest §5): the configuration's schema is the one schemars writes of the type that the handler takes, as serde reads it, the port `main`'s of the type that it gives, as serde writes it, and a failure's details' as they are written. What no code says, the kind, the description and the examples, is stated beside the handler, as an argument; no macro reads it out of the code. Held by `the_example_kind_states_what_its_code_says` and `a_failure_is_stated_with_the_schema_of_its_details`.
- **What no manifest can state is refused where the manifest is worked out, with its reason,** which names the kind, the type, the field or the error type that is refused, and the mend. Held by `a_kind_or_a_failure_that_no_manifest_states_is_refused` and `a_type_or_an_example_that_no_manifest_states_is_refused`; that a reason names its mend, by a reader.
- **The crate's tests hold every manifest and lock file that they make to the schemas of `contracts/schemas/` and to the check,** `kinegraph-check`, which they depend on alone. A manifest that passes the schema and not the check would be refused at the first lock. Held by a reader.
- **The example kind, `shop.refund@1`, is the Python package's twin,** and its lock file is pinned byte for byte in `tests/sdk/refund.lock.json`. Held by `the_example_kinds_lock_file_is_written_as_it_was_pinned`.
- **Change this file in the change that adds a crate to the row, or a rule of its own.**

## Map

- `crates/sdk/sdk`: `kinegraph-sdk`, the library: `effect` and the kind that it makes, the marks of what a position takes, the failures that a kind states and that a handler gives back, the job, and the worker that carries a program's kinds and gives their lock file.

## Language

Reads from the [errors page](../../docs/spec/errors.md):

- **stated failure**: a failure of a kind's own code, of an error type that the kind states (errors §4). The library splits it in two: `StatedFailure` is what the kind states of it, its error type, its description and the type of its details, and `Failed` is one that a handler gives back, made by `StatedFailure::failed` or `failed_with`. The Python package makes the two one class, `StatedFailure`.

Owns:

- **handler**: the `async` function that does a kind's work, which `effect` makes a kind of; the pages call it "a kind's code", and [`python/AGENTS.md`](../../python/AGENTS.md) says it of the Python package's in the same sense. A `Worker` carries each kind.
- **not an effect**: said of a kind whose manifest cannot be worked out, or would not be one that the check takes; `NotAnEffect` says why, naming what is refused and its mend.
- **not carried**: said of a worker that gives no lock file, since a kind that it carries is not an effect or it carries two of one kind and version; `NotCarried` says which.
