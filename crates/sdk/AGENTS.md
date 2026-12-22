`crates/sdk/` is the row `sdk`: what a kind's work is written with in Rust ([`crates/map.toml`](../map.toml)). [`crates/AGENTS.md`](../AGENTS.md) holds for it too. Its words are the pages': a manifest's and a lock file's are the [manifest page](../../docs/spec/manifest.md)'s, a failure's the [errors page](../../docs/spec/errors.md)'s, and a job's the [worker page](../../docs/spec/worker.md)'s. The Python package writes the same kinds, and the last rule says what the two share.

## Rules

- **A crate of the row imports `formats` alone,** so that a kind's author takes no part of the engine with the library. A dependency of tests alone is not read. Held by the check `map`.
- **A manifest is worked out of a handler's types, never written by hand** (manifest §5): the configuration's schema is the one schemars writes of the type that the handler takes, as serde reads it, the port `main`'s of the type that it gives, as serde writes it, and a failure's details' as they are written. What no code says, the kind, the description and the examples, is stated beside the handler, as an argument; no macro reads it out of the code. Held by `the_example_kind_states_what_its_code_says` and `a_failure_is_stated_with_the_schema_of_its_details`.
- **What no manifest can state is refused where the manifest is worked out, with its reason,** which opens with the kind and names the type, the field or the error type that is refused, and the mend: a kind not written as a node writes it, its name of 128 characters at most and its version of 64; an empty description; a timeout of no second; no example; a configuration that is not an exact object; a field with no description, at any depth, but a property that serde writes for an enum's representation, which an author cannot document, and the one field of an internally tagged enum's every variant of fields, which its schema does not tell from an adjacently tagged enum's content (`crates/sdk/sdk/src/described.rs` says which shapes are serde's); a mark that `takes` does not write; an error type of no form, of another namespace, stated twice or undescribed; and an example that JSON cannot write, that its type does not read back, that is written as no object, or that holds `$expr`. Held by `a_kind_or_a_failure_that_no_manifest_states_is_refused`, `a_type_or_an_example_that_no_manifest_states_is_refused`, `a_field_with_no_description_is_refused_at_any_depth`, `a_field_is_asked_its_description_in_each_representation_of_an_enum` and `a_configuration_that_serde_writes_as_no_object_is_refused`; that a reason names its mend, by a reader.
- **A manifest that the library gives is not thereby one that the check takes,** and the library does not judge it again: the check judges it at the first lock, as it judges any, among other things a retry out of its bounds, the details' schema of a type that is not an object, an error type of the engine's, a mark of `template` or `secret` where no text stands, and an example that fails its own schema. Held by a reader.
- **The crate's tests hold every manifest and lock file that they make to the schemas of `contracts/schemas/` and to the check,** `kinegraph-check`, which they depend on alone. A manifest that passes the schema and not the check would be refused at the first lock. Held by a reader.
- **The example kind, `shop.refund@1`, is the Python package's twin, and the two pin their lock files,** `crates/sdk/sdk/tests/sdk/refund.lock.json` and `python/kinegraph/tests/refund.lock.json`. The two state one kind, and each library writes it as its own types say. The pins differ in three ways, each for its reason:
  - an example's `with` is the configuration written whole, as serde writes it, where Python's holds the fields given alone, so that Rust's holds `"note": ""`;
  - a schema holds the format of an integer that its type gives, such as `uint32`, which schemars writes and Pydantic does not;
  - a schema's keys stand in the order that each generator writes them.

  The libraries differ in two ways more, which the example kind does not show: a failure's details are of any type that serde writes, where Python's are a model; and Python's model of a manifest refuses a retry out of its bounds, which `graphs::Retry` does not hold, so that the check alone refuses it here.

  Held by `the_example_kinds_lock_file_is_written_as_it_was_pinned`, and by the Python package's own pin.
- **One reader reads every configuration,** a deserializer of the crate's own over the JSON value, whose error keeps what serde expected and never the value, with `serde_path_to_error` for the position: an example's read-back and an attempt's reading alike, so that what passes and what a violation says cannot differ. Held by `what_serde_json_reads_the_library_reads_the_same` and `a_violation_is_where_the_fault_was_planted_and_holds_no_value`.
- **No secret's value leaves an attempt** (foundations L17): `Effect::attempt` gives a `Withheld`, which withholding alone makes, so a worker can send nothing that was not withheld; it reads the body's `result` and `failure` alone. Held by `withholding_is_the_pages_rule_over_any_body`, `no_value_of_four_characters_or_more_leaves_an_attempt` and `the_body_beside_its_result_is_as_it_was`.
- **Every way that an attempt ends gives a body:** a secret not found, a configuration not read, a stated failure, a panic, and an output or details that serde cannot write each settle the attempt; a job not in form alone is refused. Held by the tests of `crates/sdk/sdk/tests/sdk/attempts.rs` and `crates/sdk/sdk/tests/sdk/secrets.rs`.
- **Change this file in the change that adds a crate to the row, or a rule of its own.**

## Map

- `crates/sdk/sdk`: `kinegraph-sdk`, the library: `effect` and the kind that it makes, the marks of what a position takes, the failures that a kind states and that a handler gives back, the job, the library's part of an attempt, with its secrets and what it withholds, and the worker that carries a program's kinds and gives their lock file.

## Language

Reads from the [errors page](../../docs/spec/errors.md):

- **stated failure**: a failure of a kind's own code, of an error type that the kind states (errors §4). The library splits it in two: `StatedFailure` is what the kind states of it, its error type, its description and the type of its details, and `Failed` is one that a handler gives back, made by `StatedFailure::failed` or `failed_with`. The Python package makes the two one class, `StatedFailure`.

Owns:

- **handler**: the `async` function that does a kind's work, which `effect` makes a kind of; the pages call it "a kind's code", and [`python/AGENTS.md`](../../python/AGENTS.md) says it of the Python package's in the same sense. A `Worker` carries each kind.
- **not an effect**: said of a kind whose manifest cannot be worked out; `NotAnEffect` says why, opening with the kind and naming what is refused and its mend.
- **not in form**: said of a job handed out whose read of a secret names no position of its configuration that holds null, which is not a job as worker §2 writes it; `NotInForm` refuses it, and nothing of it is filled. The Python package says it in the same sense.
- **not carried**: said of a worker that gives no lock file, since a kind that it carries is not an effect or it carries two of one kind and version; `NotCarried` says which.
