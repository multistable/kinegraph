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
- **A worker's server is reached as the Python package's `server` reaches it, and the two hold one set of twin tests,** `crates/sdk/sdk/tests/sdk/server/{calls,told,reached,read_past,desk_judges}.rs` and `python/kinegraph/tests/test_server*.py`, by the same names: what a worker is told and the order of its refusals, the call's request, a problem carried whole, `Retry-After` read as seconds alone, the program's own three reasons, the bound of 60 seconds beyond the hold, and the credential read again for each call. The library installs nothing for the whole process: its TLS takes ring's provider by name, and no runtime is made. The two differ in five ways, each for its reason:
  - hyper refuses a reply's head whole, so a reply whose length is no number, or which has more than 100 headers, is `reply_unread` with no status, where Python's gives the status that it read;
  - hyper refuses a head once it has read 64 KiB of it without its end, so a head of a little more that comes in one piece may be read, where Python's reader refuses a line past 64 KiB exactly;
  - why a connection failed is said in io's, rustls's and hyper's words;
  - the certificates that verify a server are the machine's, or those that `SSL_CERT_FILE` and `SSL_CERT_DIR` name among the variables that `Server::told` is given, and a server's own certificate is taken only where it says that it is no authority;
  - a space that the code names is a Rust text, so the Python package's refusal of one that UTF-8 does not write has no twin.

  Held by the twin tests, and by `a_program_that_installed_another_default_provider_still_connects`.
- **Change this file in the change that adds a crate to the row, or a rule of its own.**

## Map

- `crates/sdk/sdk`: `kinegraph-sdk`, the library: `effect` and the kind that it makes, the marks of what a position takes, the failures that a kind states and that a handler gives back, the job, the worker that carries a program's kinds and gives their lock file, and the server that a worker is told and calls. Its `Job`, `kinegraph_sdk::Job`, is the job that a handler is handed; `runs::Job` is a job as `take` hands it out.

## Language

Reads from the [errors page](../../docs/spec/errors.md):

- **stated failure**: a failure of a kind's own code, of an error type that the kind states (errors §4). The library splits it in two: `StatedFailure` is what the kind states of it, its error type, its description and the type of its details, and `Failed` is one that a handler gives back, made by `StatedFailure::failed` or `failed_with`. The Python package makes the two one class, `StatedFailure`.

Reads from the [command line page](../../docs/spec/cli.md):

- **refusal**: what a call is answered with where it is not answered with its reply: a server's problem whole, or the program's own reason, `server_unreachable`, `server_unverified` or `reply_unread` (command line §5). `Refused` holds one, and its class says what the caller may do.

Owns:

- **handler**: the `async` function that does a kind's work, which `effect` makes a kind of; the pages call it "a kind's code", and [`python/AGENTS.md`](../../python/AGENTS.md) says it of the Python package's in the same sense. A `Worker` carries each kind.
- **not an effect**: said of a kind whose manifest cannot be worked out; `NotAnEffect` says why, opening with the kind and naming what is refused and its mend.
- **not started**: said of a worker that what it is told would refuse a leaf; `NotStarted` says why, by the command line's reason, as the Python package's does.
- **not carried**: said of a worker that gives no lock file, since a kind that it carries is not an effect or it carries two of one kind and version; `NotCarried` says which.
