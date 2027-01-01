`python/` is the uv workspace of the Python packages: `kinegraph`, with what a handler is written with, and the models that the schemas give. The root hub holds for it too.

## Rules

- **One file sets the rules of all Python,** [`python/pyproject.toml`](pyproject.toml), and the checks of `packaging/` read it too. A package's own manifest, such as `python/kinegraph/pyproject.toml`, says what the package is, and sets no rule. Held by a reader.
- **A part imports only what is below it,** in the one order of `[tool.importlinter]`, five lists: the package's four folders, `sdk` and `client` strangers above `server`, above `formats`, then each folder's own, with the six contexts in `formats` as `crates/map.toml` lists them. A module or a folder that no line of its list names is refused, at the package's top and inside each of its four folders: name a new one on its line in the change that adds it. Held by the check `imports`; that the six contexts in `python/kinegraph/src/kinegraph/formats` stand as `crates/map.toml` lists them, and that each of its folders names one of them, by the check `map`.
- **Every name has its type:** pyright reads the packages and their tests as strict, and neither `Any` nor `cast` is imported. Held by the check `pyright` and by `ruff/TID251`.
- **Every family of ruff's rules is on,** and each exception stands in the settings with its reason. Held by the check `ruff`.
- **A model is written from its schema, never by hand,** by the generator that its head names: `describe.py`, `problem.py`, `runs/calls.py`, `runs/start.py`, `runs/read.py` and `graphs/manifest.py` of `python/kinegraph/src/kinegraph/formats/`. Held by the checks `models`, `worker-models`, `manifest-models`, `problem-models`, `start-models` and `read-models`, and by each model's test, which runs its check over a copy with a fault planted, through `python/kinegraph/tests/aids/generated.py`.
- **A model writes a body and reads a reply; its schema judges a body that another wrote,** as a model takes text for a number and reads null as left out. Held by a reader.
- **What a filled configuration is held to is said once for both libraries,** in [`crates/sdk/AGENTS.md`](../crates/sdk/AGENTS.md), with the tests of each that hold it.
- **A test file mirrors its module,** under `python/kinegraph/`: `tests/<folder>/test_<module>.py` for `src/kinegraph/<folder>/<module>.py`, and `test_<folder>.py` for a folder's own `__init__.py`; where a file would pass the size limit, more files `test_<module>_<behaviour>.py` stand beside it while its folder has room, and when it has none, the module's files stand together in a folder named after it, as `tests/sdk/worker/`. A module that one other alone runs is held through that one's files: `serving.py`, the loop that `Worker` runs, in `tests/sdk/worker/`, and `received.py`, which `Server.call` alone reads with, in the twin tests of `tests/server/`; `carried.py`, which both workers run, through each one's folder. Held by a reader.
- **What more than one test file reads is written once, in a file of its own in `tests/aids/`,** which a test imports by its module's name from any folder of the tests, as the settings `pythonpath` and `extraPaths` name the folder; a fixture that more than one test file takes stands once in `kinegraph/conftest.py`, where pytest finds it for every test file; a test file holds what it alone reads. Held by a reader.
- **A test ends within 4 seconds, and a warning fails it.** Held by the settings `timeout` and `filterwarnings` in `[tool.pytest.ini_options]`.
- **The code is read as Python 3.11,** the oldest that the packages support. Held by the setting `pythonVersion` in `[tool.pyright]`.
- **The example kind, `shop.refund@1`, has a twin in the Rust library,** and [`crates/sdk/AGENTS.md`](../crates/sdk/AGENTS.md) says what the two share and where their pinned lock files differ. Held by a reader.
- **Change this file in the change that adds a package, or a rule that is Python's alone.**

## Map

- `python/pyproject.toml`: the workspace, the lower bound of each tool, and every rule.
- `python/uv.lock`: the version of each tool and dependency.
- `python/kinegraph/`: the package, its four folders in `src/kinegraph/`, as its docstring lists them, its tests in `tests/`, their shared fixtures in `conftest.py`, and in `tests/aids/` what else they share: the test server that they serve, with a server's problem and its header, the problem `unavailable`, two shared replies, and `FIRST_WAIT`, the first wait of the quick pace that the fixture `quick` sets for a worker and a client, in `desk.py`, the generator's check of a model's copy in `generated.py`, the run that the client's clauses read, a record of it, and their client, in `clauses.py`, in `jobs.py` the jobs, replies and calls of the worker's tests, and `served`, which runs a worker against the test server until it is refused for good, with `PACED_WAIT`, every wait in the tests of a beat asked again, in `temporal.py` the activity in an `ActivityEnvironment` and stand-ins for Temporal's client, its worker and a loop's clock, in `packing.py` the program of a mounted process, whose configuration names the work that it does, in `histories.py` the history that a test writes for it, over which Temporal's `Replayer` runs it with no server, in `settings.py` the variables of the Temporal runner's worker, its address's form, and `told`, which tells it, in `programs.py` how a program is written and run in its own process, with its environment and a hidden module, the schemas and their judge, which finds `pattern` as the engine does, in `schemas.py`, and in `shop.py` the shop whose kinds the tests write, with `briefly`, the work of `shop.brief@1`, of 0.3 seconds, `ENDED`, when it ended, and `quits`, the work of `shop.quit@1`, which cancels itself.
- `python/kinegraph/release/read.py`: the release reads the program's answer with it, by the Python that the built wheel is installed in; `pyright` reads it with the source.
- `python/kinegraph/src/kinegraph/sdk/manifested.py`: how `kinegraph.sdk.handlers` works out a kind's manifest, and the violation of a configuration that its model refuses, whose place it cuts to what the configuration holds. No name of it is the package's own but `NotAnEffect`, which `kinegraph.sdk.handlers` gives.
- `python/kinegraph/src/kinegraph/sdk/placed.py`: the place that a violation names, read by walking the model's core schema along pydantic's `loc`; what it does not know, or cannot follow, ends the walk above, as its head says.
- `python/kinegraph/src/kinegraph/sdk/serving.py`: the worker's loop, once `Worker.run` has started it, and what the loop needs. No name of it is the package's own but `NotServed`, which `kinegraph.sdk.worker` gives.
- `python/kinegraph/src/kinegraph/sdk/carried.py`: what both workers share.
- `python/kinegraph/src/kinegraph/sdk/temporal/`: the Temporal runner's worker, with the extra `kinegraph[temporal]`, which `worker.py` loads.
- `python/kinegraph/src/kinegraph/sdk/temporal/mounted.py`: what the program of a mounted process is written with (temporal §6), which a user imports from there. Temporal's library imports it again in its sandbox for each program that a worker loads, and all of `kinegraph` that it reads: it passes nothing through, and reads no clock, file or variable.
- `python/kinegraph/src/kinegraph/formats/access/space.py`: the form of a space's name (principals §1).
- `python/kinegraph/src/kinegraph/server/__init__.py`: how a worker and a client reach their server: what each is told, each call, how long a refused call waits before it is asked again, and for how long a client asks. It stands below `sdk` and `client`, so that the worker's loop and the client write each body and each wait the same way.
- `python/kinegraph/src/kinegraph/client/refusals.py`: the exception that a client raises for each class and each reason of `contracts/reasons.json`, and for the program's own three, `server_unverified`, `server_unreachable` and `reply_unread`, whose titles `server/__init__.py` gives, written by hand.
- `python/kinegraph/src/kinegraph/server/credential.py`: a credential, read and judged (command line §5).
- `python/kinegraph/src/kinegraph/server/received.py`: how a reply of HTTP/1.1 is read from a connection. It knows no word of kinegraph.
- `python/kinegraph/src/kinegraph/client/runs.py`: `Runs`, the client of a space's runs. Each law that its head lists is held by a test of `python/kinegraph/tests/client/test_runs.py`, or of `python/kinegraph/tests/client/test_runs_asking.py`, for how long a refused call is asked again.
- `python/kinegraph/src/kinegraph/sdk/secret.py`: how a worker's library finds a secret's value in its file, puts it at its position and withholds it from what an attempt settles (worker §2).
- `python/kinegraph/src/kinegraph/formats/runs/calls.py`: the worker's calls, whose `Job` is a job as `take` hands it out. The package's own `Job`, `kinegraph.Job` of `sdk/handlers.py`, is the job that a handler is handed.

## Language

Reads from the [Rust library's hub](../crates/sdk/AGENTS.md):

- **handler**: here the `async def` that does a kind's work. A `Worker` takes each decorated handler under `handlers`.
- **not in form**: the library's own judging raises `NotInForm`.
- **not started**: here `NotStarted` of `kinegraph.server`, which `Worker.run` and `Runs.told` raise, but for a folder of secrets that cannot be named, as the Rust worker's head lists; here it is said of a client too, which the Rust library has none of.

Reads from the [API](../docs/spec/api.md) and [command line](../docs/spec/cli.md) pages:

- **refusal**: what a call met where the server did not answer it with the call's reply: a server's problem, or the program's own reason where no problem came (API §4, command line §5). `kinegraph.server.Met` carries one, and a client raises it as a `Refusal`.

Reads from the [Rust library's worker hub](../crates/sdk/sdk/src/worker/AGENTS.md):

- **not served**: here `NotServed` of `serving.py`, with which `run()` ends.
- **slot**: here as there, of the `max_jobs` that `Worker` takes; a slot counts until the attempt's work has ended, which cancelled work may run on to, as the Rust worker's head lists.

Owns:

- **client**: `Runs`, the client of one space's runs.
- **asking seconds**: how long a client asks a refused call again, `ASKING_SECONDS` of `kinegraph.server`, whose docstring says from when they count.

## Commands

Put `target/tools/bin` first on your `PATH`, so that `uv` is the pinned one.

```sh
cargo xtask verify --member python  # every check of the member
uv run --directory python --locked pytest kinegraph/tests/formats/test_describe.py  # one file's tests
uv run --directory python --locked ruff format  # lays the files out
uv run --directory python --locked ruff rule T201  # what a rule asks, and why
uv run --directory python --locked datamodel-codegen [--profile <name>]  # writes models again
```
