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

  The libraries differ in ways more, which the example kind does not show, each for its reason:
  - a failure's details are of any type that serde writes, where Python's are a model;
  - Python's model of a manifest refuses a retry out of its bounds, which `graphs::Retry` does not hold, so that the check alone refuses it here;
  - where serde reads a value out of what it first took whole, as for a flattened struct and an internally tagged, adjacently tagged or untagged enum, a violation stands at the place that the reader reached and says that what it names was expected inside it, where Python's names the place inside, since serde gives none there;
  - the library installs no panic hook, as it installs no other state of the whole process, so a panic's message is written where the program's own hook writes it, where Python writes nothing of a crashed attempt;
  - a number that is not finite, which a handler gives, is written as null, as `serde_json` writes one, where Python's attempt crashes;
  - a failure's wait of 2^64 seconds or more settles as `attempt.crashed`, since the format does not read it back, where Python sends it;
  - a violation's `expected` and a crash's message are each language's own words, since nothing decides by either.

  Held by `the_example_kinds_lock_file_is_written_as_it_was_pinned`, and by the Python package's own pin.
- **One reader reads every configuration,** a deserializer of the crate's own over the JSON value, whose error keeps what serde expected and never the value, with `serde_path_to_error` for the position: an example as it is read back and an attempt's reading alike, so that what passes and what a violation says cannot differ. It reads as `serde_json` does, a key of an object among it, but for a number of no fraction, which it reads as the whole number (types §2.6). A violation names a place that the value has, or the key that a missing field is not at; where serde reads out of what it first took whole, that is the place that the reader reached, and a field missing anywhere inside is named as a field of that place, as the head of `crates/sdk/sdk/src/read.rs` says. Held by `what_serde_json_reads_the_library_reads_the_same`, `a_violation_is_where_the_fault_was_planted_and_holds_no_value` and `a_violation_says_what_is_true_of_the_place_that_the_reader_reached`.
- **No secret's value leaves an attempt** (foundations L17): `Effect::attempt` gives a `Withheld`, which withholding alone makes, so a worker can send nothing that was not withheld; it withholds in the fields of the body that the kind's code writes, the result, and a failure's error type, message and details. Held by `withholding_is_the_pages_rule_over_any_body_of_settle`, `no_value_of_four_characters_or_more_leaves_an_attempt` and `the_body_beside_its_result_is_as_it_was`.
- **This build's library does not hold a filled configuration to the kind's schema (worker §2):** it reads it into the type that the handler takes, so a keyword that the type does not hold, such as a bound that an attribute states, is not judged here. Shown by `a_configuration_is_held_to_what_its_type_reads_and_to_no_keyword_beyond`.
- **Every way that an attempt ends gives a body:** a secret not found, a configuration not read, a failure of a stated type, a panic anywhere in the kind's code, an output or details that serde cannot write, and a failure that the format does not read back each settle the attempt; a job not in form alone is refused. Held by the tests of `crates/sdk/sdk/tests/sdk/attempts.rs` and `crates/sdk/sdk/tests/sdk/secrets.rs`.
- **A worker's server is reached as the Python package's `server` reaches it,** by twin tests of the same names, `crates/sdk/sdk/tests/sdk/server/` and `python/kinegraph/tests/test_server*.py`, and the library installs nothing for the whole process. The head of `crates/sdk/sdk/src/server.rs` says the five ways in which the two differ, each for its reason. Held by the twin tests, and by `a_program_that_installed_another_default_provider_still_connects`.
- **Change this file in the change that adds a crate to the row, or a rule of its own.**

## Map

- `crates/sdk/sdk`: `kinegraph-sdk`, the library: `effect` and the kind that it makes, the marks of what a position takes, the failures that a kind states and that a handler gives back, the job, the library's part of an attempt, with its secrets and what it withholds, the worker that carries a program's kinds and gives their lock file, and the server that a worker is told and calls. Its `Job`, `kinegraph_sdk::Job`, is the job that a handler is handed; `runs::Job` is a job as `take` hands it out.

## Language

Reads from the [errors page](../../docs/spec/errors.md):

- **stated failure**: what a kind's manifest states in `failures` of one error type (errors §4), which the library writes as a `StatedFailure`: its error type, its description and the type of its details. A failure of a stated type that a handler gives back is a `Failed`, made by `StatedFailure::failed` or `failed_with`. The Python package makes the two one class, `StatedFailure`.

Reads from the [command line page](../../docs/spec/cli.md):

- **refusal**: what a call is answered with where not with its reply: a server's problem whole, or the program's own reason (command line §5). `Refused` holds one.

Owns:

- **handler**: the `async` function that does a kind's work, which `effect` makes a kind of; the pages call it "a kind's code". A `Worker` carries each kind. [`python/AGENTS.md`](../../python/AGENTS.md) reads it for the Python package's, an `async def`.
- **not an effect**: said of a kind whose manifest cannot be worked out; `NotAnEffect` says why, opening with the kind and naming what is refused and its mend.
- **not in form**: said of a job handed out whose read of a secret names no position of its configuration that holds null, which is not a job as worker §2 writes it; `NotInForm` refuses it, and nothing of it is filled. [`python/AGENTS.md`](../../python/AGENTS.md) reads it for the Python package, whose worker ends on it.
- **not started**: said of a worker that what it is told would refuse a leaf; `NotStarted` says why, by the command line's reason.
- **not carried**: said of a worker that gives no lock file, since a kind that it carries is not an effect or it carries two of one kind and version; `NotCarried` says which.
