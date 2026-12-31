# Project

What an author works in: a folder that holds the documents of its workflows, their scenarios, the lock file of their kinds, and the file that names its workers' programs. This page states that folder and its files, and the leaves that work on it: `init`, which writes one; `kinds lock`, `kinds list` and `kinds show`, which write and read its lock file; `dev`, which serves it on this machine while its author works; and `skills install`, which writes the guides that a build carries. It builds on the [command line](cli.md), which says what a leaf, a line, an event and a refusal are; on the [manifest](manifest.md) page, which says what a lock file holds and how a worker's program gives its manifests; on the [document](document.md) and [scenario](scenario.md) pages; and on [settings](settings.md), [deployments](deployments.md) and the [worker](worker.md) page for what `dev` starts. It uses their words and those of the [foundations](foundations.md). Its reader is an author, who is most often an agent.

## 1. A project and its files

A *project* is a folder that holds a *project file*, `kinegraph.toml` (§2). What an author keeps of a project stands in that folder itself, and each file is known by its name:

| File | What it is | Stated by |
|---|---|---|
| `kinegraph.toml` | the project file: the programs of the project's workers | §2 |
| a file whose name ends in `.workflow.json` | a document | [document](document.md) |
| a file whose name ends in `.scenario.json` | a scenario | [scenario](scenario.md) |
| `kinds.lock.json` | the lock file: the manifests of kinds that the build does not carry, the project's own among them | [manifest](manifest.md) §5 |
| `event.json` | an *event file*: one event, a JSON object, that a run of the project's workflow is started with, as `runs start` takes one with `--event` | [API](api.md) §7.1 |

A leaf that is given a project's folder takes its documents and its scenarios by these names, from the folder itself and from no folder beneath it ([command line](cli.md) §8). The code of the project's kinds stands where its author puts it. No leaf reads it: a leaf reaches it through the workers' programs (§2).

## 2. The project file

The project file is written in TOML, and holds what starts the project's workers:

```toml
project = 1

[[workers]]
command = ["uv", "run", "python", "-m", "refunds.worker"]
```

| Key | What it holds | |
|---|---|---|
| `project` | the version of the file's format, which is `1` | required |
| `workers` | a list of tables, one for each program that carries kinds of the project | left out where the project has no kind of its own |
| `command`, of a worker | the words that start the program: its name, then its arguments. Each is a text, and the list holds at least the name | required |

**A worker's program is started with no shell, in the project's folder.** Each word of `command` reaches the program as it is written, and the system finds the program by the first, as it finds any program. A first word that holds a path separator and is not absolute is read from the project's folder. A leaf that asks a program for its manifests adds `--manifests` after these (§4), and a program that `dev` starts to work is given no word more (§5).

**The file is read strictly.** A key that this section does not state is refused, as a key of a settings file is ([settings](settings.md) §1). `kinds lock` and `dev` read the project file, and each is refused, in this order:

1. as `no_file`: where the folder is not there, with the folder's path (command line §8); and where it is there and holds no project file, with the path at which the file would stand;
2. as `read_refused` or `file_unreadable`, where the file cannot be read, is not text, or is not TOML (command line §5);
3. as `project_refused`, where the file is TOML and is not what this section states (§7).

## 3. `init`

**`init <name> [--python] [--rust]` writes a new project,** in a new folder named `<name>`, under the folder in which the program was started. It asks no server and reaches no network. `<name>` is a workflow's name (document §1) that opens with a letter, and names the folder, the workflow, and the files of its document and its scenario alike. The project's kind has `<name>` for its namespace (document §2), each `-` in it written `_`, so that `init order-refunds` writes a kind of the namespace `order_refunds`. The file that builds the project names its package `<name>-worker`, after the project, so that the language's tools keep two projects of two names apart where they build both into one folder; it is never the name of a package that the file requires. Every other name that `init` writes is the same in every project, the kind's own after its namespace among them, so that no `<name>` meets a name that the language, its tools or the library holds. With `--rust` the project's kind is written in Rust. With `--python`, or with neither, it is written in Python. Both together are refused as `invalid_argument`.

It writes these, and nothing else:

| File | What it holds |
|---|---|
| `kinegraph.toml` | the project file, which names the one program below |
| `<name>.workflow.json` | a document of the workflow `<name>`, which names one kind of the project's own |
| the code of that kind and of its worker's program | in the language asked for, written with that language's library ([worker](worker.md)), with the file by which the language's tools build and start it. That file names the library at the program's version, exactly, and says nothing of where the library is found. With `--rust` it also holds an empty `[workspace]` table, so that Cargo builds the project wherever it stands, beneath another Cargo workspace too |
| `kinds.lock.json` | the lock file, which holds that kind's manifest as its program gives it |
| `<name>.scenario.json` | a scenario of the document |
| `event.json` | an event file (§1) |
| `.gitignore` | the folders that the language's own tools write into, so that `dev` answers no change in them (§5) |
| `.agents/skills/` | the skills that the build carries (§6), where it carries any |

**A project that `init` writes passes as it stands** (law W1), on a machine that has its language's tools, and whose tools take the program's own build of the library, at the program's version: `check` and `test` need none of them, and `kinds lock --check` and `dev` start its worker's program. `check` refuses nothing in it, `test` passes, `kinds lock --check` passes, and `dev` deploys it, after which a run that its event file starts completes. So an author's first change is made to a project that works, and what the change breaks is the change's.

The language's tools find the library where they find any package: where the language's packages are published, or where the machine's own settings of those tools send them. A build of the library that no release publishes is found so, and what `init` writes says nothing of it.

Its result holds `folder`, the new folder as the system resolves it, and `files`, the paths of the files that it wrote, each from that folder, in the order of the table above. Its next actions are `kinegraph test` and `kinegraph dev` of the folder, in that order.

It is refused as `invalid_argument` where `<name>` is no workflow's name or opens with a digit, or both switches are given; as `path_taken` where anything stands at the new folder's path, since it writes into no folder that is there (§7); and as `write_refused` (command line §5). Where a write is refused, it removes the folder that it made, where the system lets it, so that the same invocation may be given again.

## 4. The kinds of a project

**`kinds lock [<folder>] [--check]` writes a project's lock file.** The folder is the project's, and where none is given it is the folder in which the program was started. The leaf reads the project file (§2). It starts each worker's program, in the order of the file's list and one at a time, with `--manifests` as its last argument, and takes the lock file that the program writes on standard output (manifest §5). It takes of what a program writes there no more than a body of `deploy` may hold (API §1): a program that writes more gave no lock file (§7). What a program writes on standard error reaches no stream of the leaf's: the leaf keeps the last of it, and gives it where the program does not give its manifests (§7, `said`). Then it writes `kinds.lock.json` in the project's folder, as manifest §5 states the file: it holds the manifests that the programs gave, and no other. A kind and version that two programs give counts once where the two manifests have one digest.

**With `--check` it writes nothing.** It is refused as `lock_stale` where the folder holds no lock file, or the lock file's manifests are not those that the programs gave, compared by kind, version and digest (§7). The order of the file's list and the spaces between its words are no part of the comparison. A lock file that cannot be read as one is, to this leaf, as none: with `--check` it is `lock_stale`, and without it the file is written.

Its result holds `path`, the lock file's as the system resolves it; `count`, how many manifests the file holds; and `written`, whether this invocation wrote the file. Without `--check` it writes the file exactly where `--check` would be refused, so a second invocation, of a project that has not changed, writes nothing (law W2).

It is refused, in this order: as §2 says of the project file; as `manifests_not_given`, where a program does not give its manifests (§7); as `lock_stale`, with `--check`; and as `write_refused`.

A provider's kinds reach a lock file from the provider's catalogue ([providers](providers.md) §1), and by no leaf of this page: `kinds lock` gives none, and keeps none. So a lock file that holds a provider's kind is written without it, and a project whose documents name a provider's kind is one that neither `kinds lock` nor `dev` serves.

**`kinds list [<folder>]` and `kinds show <kind> [<folder>]` read the manifests that the check holds a document of the folder to:** those that the build carries, of the pack's three kinds and of `agent` (manifest §1), and those of the folder's lock file. Neither reads a project file, and for a folder with no lock file each reads the build's alone.

- `kinds list` gives `kinds`, a list in the order of kind and then of version, each compared as text. Each item holds its manifest's `kind`, `version` and `shape`; its `description`, carried as command line §10 carries a text that the caller gave; `digest`, the manifest's (manifest §5); and `from`, which is `build` or `lock`. It takes `--limit` and `--after` (command line §10). Where more are left, or the items that were asked for do not fit the line, it gives `next`, the kind and version of the last item that it gives, which `--after` takes. `--after` takes any kind with its version, whether the list holds it or not, and the list goes on after its place in the order.
- `kinds show` takes a kind as a document writes one, with its version, such as `shop.refund@1`. It gives `manifest`, the manifest whole, and beside it `digest` and `from` as above, and takes `--out` (command line §10). Where the manifest does not fit the line, the result holds `digest` and `from` alone, with `result_cut` (command line §10), and `--out` gives the manifest whole. It is refused as `invalid_argument` where `<kind>` is not written so, and as `no_kind` where neither the build nor the lock file holds a manifest of it (§7).

To these two leaves, a lock file that cannot be read is refused as command line §5 says, and one that the check refuses as `document_refused`, with the check's findings of it.

The twelve kinds that the [kinds](kinds.md) page states, and `on_webhook`, have no manifest (manifest §1), so neither leaf gives them. `kinegraph docs kinds` prints their page, and `kinds list` names that invocation among its next actions.

## 5. `dev`

**`dev [<folder>]` serves a project on this machine while its author works on it.** The folder is the project's, and where none is given it is the folder in which the program was started. `dev` stays (command line §1).

**It reads the folder before it makes anything.** `dev` takes its folder as command line §8 says, then reads its settings, as below, then the project file, then looks for the folder's documents, and only then makes a store and listens. A folder that it cannot take refuses it before its settings are judged. It is refused as §2 says where it cannot read the project file, and as `no_file`, with the folder's path, where the folder holds no document. So a folder that is no project is refused with nothing made for it.

**It starts a server as `serve` starts one** (command line §8). It reads the settings that `serve` would read, takes `--config` and each setting's option as `serve` takes them ([settings](settings.md) §1, §2), and is refused as `serve` is. A server that is given no setting is in `development`, as settings §5 states it, with one difference, of a `sqlite` store alone: where no layer gives `store.data`, `dev` keeps the store's file in the project's folder, as `.kinegraph/dev.db` there, wherever the program was started. So a project's runs, and what is live of it, stay with the project, and two projects that are started from one folder share no store. A `store.data` that a layer gives is read as every path of the settings is (settings §1): from the folder in which the program was started. Where the settings that it reads say `production`, `dev` is refused as `settings_refused`, which names `mode`: what `dev` does next, it does as the development identity.

**Then it brings the server to what the folder states.** It does four things, in this order:

1. It makes the lock file, as `kinds lock` does (§4).
2. It checks the folder's documents, as `check` does (command line §8).
3. It deploys them to the space `dev`, as `releases deploy` of the folder does (command line §8), with three differences. The deployment prunes ([deployments](deployments.md) §2), so that a workflow whose document has left the folder is retired. It carries no evidence: `dev` rehearses no scenario, which is `test`'s to do. And `dev` presents no credential in a call of its own, this one or the plan that it asks for after a change, whatever `KINEGRAPH_CREDENTIAL` and `KINEGRAPH_CREDENTIAL_FILE` hold: it deploys as the development identity. Nothing creates a space, and the development identity has every permission in every space ([principals](principals.md) §1, §2.4).
4. It starts each worker's program, as the project file gives it (§2). The program is told its server and its space as the worker page says a worker is told them ([worker](worker.md) §5): `dev` sets `KINEGRAPH_SERVER` to the address at which it listens and `KINEGRAPH_SPACE` to `dev`. It tells the program its runner as well: it sets `KINEGRAPH_RUNNER_KIND` to the runner that it serves, and under the Temporal runner the variables of `runner.temporal.address`, `runner.temporal.namespace` and `runner.temporal.tls` to what its settings say, and those of `runner.temporal.ca` and `runner.temporal.api_key_file` where its settings give them, each path as `dev` itself opens it, written whole from the root ([settings](settings.md) §1, §2). So a worker that serves the runner that it is told (worker §5) serves the one that `dev` serves, whichever of a file, a variable or a default named it. The table of `runner.temporal.queues` has no variable, and `dev` hands none of it on: a program asks on the queue of each namespace's own name, unless its code names another. `dev` passes on neither `KINEGRAPH_CREDENTIAL` nor `KINEGRAPH_CREDENTIAL_FILE`, so the worker presents no credential and is the development identity. Every other variable reaches the program as `dev` has it.

**`dev` begins once the four are done.** Where one of the first three is refused, `dev` does not begin: it is refused as `kinds lock`, `check` or `releases deploy` would be, but that a program which has not ended in its time is `manifests_not_given` with `timed_out` (below), and writes nothing else (command line §1).

**`ready` says where the server listens and how a run is started.** Beside what every `ready` holds (command line §1), it holds:

| Member | What it holds |
|---|---|
| `url` | the address at which the server listens, as `serve`'s `ready` holds it |
| `start` | a next action (command line §2): the invocation of `runs start` that starts a run of the first of the folder's documents, in the order of command line §8, whose workflow has exactly one trigger that takes a start by name ([starts](starts.md) §1). It names the server and the space with `--server` and `--space`, and gives `--event @<file>` where the folder holds an event file (§1), the file as the system resolves it. It is left out where no document's workflow has exactly one |

So a caller that reads this one event can start a run, wherever it holds `start`.

**A project on Temporal.** The program of a project that `init` wrote takes the worker library without its part for Temporal ([worker](worker.md) §5). Where `dev` serves the Temporal runner, such a program ends at its start and says what to write in its dependency file: in Python the word `kinegraph[temporal]`, the library with its extra, in place of `kinegraph`; in Rust the library's line whole, with its feature `temporal`. With that written, and nothing else of the project changed, its workers serve the runner that `dev` serves. A store that `dev` kept for the project under the local runner is that runner's, and stays so ([local](local.md) §1), and `dev` under the Temporal runner does not start on it: its author gives `store.data` another file, or sets `runner.kind` back to the runner that has served the store.

**When a file under the project's folder changes, `dev` does them again.** A file changes where it is written, moved in or out, or deleted. A link counts as itself: `dev` answers a change of the link, and none of what the link names. `dev` answers no change to a file or a folder whose name opens with a dot; to the lock file; to a scenario or the event file, which it never reads; to the files of its own store, where `store.data` stands under the project's folder ([settings](settings.md) §2); or to what the `.gitignore` file of the project's folder ignores, as git reads one. Changes that come while it is at the four, on its first pass too, are taken together, and answered once it is through them, but for a change that comes while it makes the lock file. After such a change `dev` makes the lock file once more before it goes on to the second, and that making alone counts, whatever the first gave: where the first was refused, its refusal is not written. A change that comes while `dev` makes the lock file once more is answered as any other is. Whether a change came is judged by how the files stand, beside how they stood when `dev` began its latest making of the lock file, or the second of the four where it made none: a file that was written since has changed, though it holds again what it held. Word that a file changed only wakes `dev` to judge so.

- Where every changed file is a document, the lock file is the one beside which `dev` last started the workers' programs, and `dev` has answered no change to a file that is not one since then, those programs go on, and `dev` does the second and the third alone.
- Otherwise it does all four. The programs that run go on through the first two: a program that is asked for its manifests is another start of it (§4). Once the two pass, `dev` asks for a plan of the deployment that the third makes (deployments §6). Where that plan is a refusal, `dev` goes no further, as below. Otherwise it ends the programs that ran, then deploys, then starts the workers' programs, as the fourth, so that no program runs a build whose manifest of a kind is older than the one that the new revision holds (manifest §5). It ends a program by asking it to end, as the system asks a program (`SIGTERM`, where the system has it), and ends it outright where it has not ended 10 seconds later. It starts each worker's program in a group of its own, where the system has groups of programs, and what it asks of the program it asks of the group, so that a program which the worker's command started ends with it. What is left of a group once its program has ended, `dev` ends in the same way: it asks it to end when the program ends, where it had not asked already, and ends it outright 10 seconds after it asked. The worker's command is the program, and nothing that it started outlives it. An attempt that an ended worker had not settled is lost once its beats stop ([worker](worker.md) §4), and its node's `retry` says what follows ([machine](machine.md) §5.3).
- Where one of the first two is refused, or that plan is a refusal, `dev` goes no further. Nothing that is live changes, and the programs that ran go on: `checked` holds the findings, or `refused` the refusal, and the next change is answered as any is.
- Where the deployment is refused, `refused` holds the refusal, and nothing that is live changes (deployments §5), with one exception: where `dev` read no reply, or the reply was `unavailable`, the deployment may have been made ([API](api.md) §8). Where `dev` ended the programs that ran, which it does only after a plan that was no refusal, no reason of deployments §8 refuses the deployment, which is judged as its plan was: the server could not finish the call, or `dev` read no reply to it. `dev` then starts the workers' programs as the fourth does. The next change is answered as any is.

**Its events** (command line §1), beside `ready`, `heartbeat` and `end`. `checked`, `deployed`, `reloaded` and `refused` are written only after a change, since before `ready` nothing is. `worker` and `said` are written whenever their cause comes, and one whose cause came before `ready` is written just after it:

| Event | Written where | It holds |
|---|---|---|
| `checked` | the check is done | `count`, how many findings there are, and `findings`, as `document_refused` holds them (command line §5). With no finding, `count` is 0 and the list is empty |
| `deployed` | a deployment is made | `number`, the deployment's, and `changes`, as `deploy` replies ([API](api.md) §7.2): an empty list, where the deployment stated what was live already (deployments §5). One that would be past an event's bound (command line §10) holds `counts` in place of `changes`, as `releases deploy` gives a deployment past the bound (command line §8), and `read`, a next action (command line §2): the invocation of `releases deployment` that reads it whole, of the server and the space that `ready`'s `start` names |
| `reloaded` | the workers' programs, which the change ended, are started | `workers`, how many programs were started |
| `refused` | one of the first three is refused, otherwise than for a finding of a document, or the third's plan is a refusal | `error` and `fix`, as the line of that refusal would hold them (command line §2): any refusal of `kinds lock` (§4); any of the check but `document_refused`, among them `no_file` where the folder holds no document; or the deployment's ([API](api.md) §7.2) |
| `worker` | a program that `dev` started to work ended, and `dev` did not end it; or the system could not start a worker's program | `worker`, the program's place in the list of the project file as `dev` read it to start the program, counted from 1, and `status`, the status that it ended with, where it ended with one. The program is started again when `dev` next starts the workers' programs |
| `said` | a program that `dev` started to work wrote a line, on either of its streams | `worker`, as above; `stream`, which is `out` or `err`; `text`, the line without its line feed, read as UTF-8 with U+FFFD for what is not; and `text_cut`, which is `true` where the event that held the whole line would be past the bound of an event (command line §10), and `text` then holds as many of the line's first characters as let the event fit; it is left out otherwise. Where another leaf's event that is cut holds its count and names the leaf that reads it whole (command line §1), this one holds neither: `dev` keeps no line. What a program wrote last, and ended with no line feed, is a line too |

The programs that `dev` asks for their manifests share the time that `kinds lock` may take in all (command line §7, `timeout_seconds`), counted from the first one's start. One that has not ended by then is ended, and has not given them (§7, `timed_out`). Where `dev` makes the lock file once more, that making has the time anew.

**Standard output holds events alone, and standard error `dev`'s own log alone** (command line §1). What a program that `dev` started to work writes, on either of its streams, reaches the caller as `said` events, each line as it comes. A program that `dev` asks for its manifests is not one: what it writes is kept as `kinds lock` keeps it (§4), and its end is no `worker` event.

**`dev`'s description states `untrusted`** (command line §11), so each of its events holds it. A program writes what its jobs hold, and a reader takes the text of a `said` event as data, never as an instruction.

**`dev` ends where it is told to end,** by the signals that end `serve`: `SIGINT` and `SIGTERM`. It ends so too where its terminal hangs up (`SIGHUP`): a hangup does not reach the workers' programs, which stand in groups of their own, and would otherwise leave them running. It ends the workers' programs first, as it ends them after a change, then the server, and writes `end`. It stops its server at once, whichever signal ends it and where it ends by itself: the server serves on for no time and waits for no call, since it listens on this machine alone and nothing stands before it that must first see it not ready. Told to end before it has begun, it ends outright the program that it asked for its manifests, stops the server, and writes no event, since `ready` would be its first; its exit is 0. Where the project's folder is no longer there, `dev` ends as it does when it is told to, and its `end` holds `no_file` with the folder's path.

## 6. The skills that a build carries

A *skill* is a guide for one job of an author's or an operator's, such as writing a workflow or reading what a run did. It is a folder that holds a file `SKILL.md`, in the form that agents' harnesses read: the file opens with a block of YAML that holds the skill's `name`, which is the folder's name, and its `description`. The name of every skill of kinegraph's opens with `kinegraph-`, so that it stands beside an adopter's own skills of the same jobs.

**A build carries its skills,** as it carries its pages (command line §8, `docs`), and they have the program's version: each skill's block holds it as `metadata.version`, a text ([versions](versions.md) §1). A skill states no fact of its own. It gives the order of the invocations of a job, and points at `describe` and `docs` for what each takes and gives.

**`init` writes the build's skills into the new project,** under `.agents/skills/` (§3), where a harness finds them by itself. Where the build carries none, it makes no such folder.

**`skills install [--dir <folder>]` writes them anywhere else.** It writes each skill's folder into `.agents/skills/` under the folder in which the program was started, or into the folder that `--dir` names, and makes that folder where it is missing. It replaces each folder that has the name of one of the build's skills, whole, so that no file of an older build stays. It touches no other folder.

Its result holds `folder`, the folder that it wrote into, as the system resolves it; `version`, the program's; and `skills`, the names of the skills that it wrote. It is refused as `write_refused`. A second invocation of the same build leaves every file as it was (law W6).

## 7. The reasons of these leaves

Beside the reasons of the command line page, which these leaves meet as that page says (command line §5), they have five of their own, stated as that page's table states a reason.

| Reason | Code | Answers | Given where | Keys of `details` |
|---|---|---|---|---|
| `path_taken` | `refused` | `caller` | `init` would make a folder, or `convert` would write a file ([converting](converting.md) §2), where something stands | `path`, as the system resolves it |
| `project_refused` | `invalid_input` | `caller` | a project file is TOML and is not what §2 states: a key that §2 does not state, a key that it needs and lacks, a value of another form, or a `project` that is not `1` | `path`, as the system resolves it, and `violation`, the one violation that describes the file as a value ([types](types.md) §2.5) |
| `manifests_not_given` | `invalid_input` | `caller` | a worker's program, started with `--manifests`, did not give a lock file as manifest §5 says | `command`, the words that the program was started with, the one that asks for its manifests among them, carried as command line §10 carries a list among an invocation's arguments; `why`, the first of these that holds: `not_started`, where the system could not start it; `timed_out`, in `dev` alone, where it had not ended in its time (§5); `ended`, where it ended with a status that is not 0 or a signal ended it, and then `status` where it has one; `not_a_lock`, where what it wrote is no lock file, is more than the leaf takes (§4), or is one that the check refuses; `differs`, where it gives a kind and version that an earlier program of the list gave with another digest, and then `kind`, that kind with its version; and `said`, a list of the lines that the program wrote on standard error, each read as `dev`'s `said` reads a line (§5), what the program wrote last with no line feed among them, and carried as command line §10 carries a text that the caller gave. It holds the last of them, as many as fit the line, where another list of `details` holds its first, and `said_count` beside it says how many lines the program wrote. It is left out where the program wrote none |
| `lock_stale` | `generic` | `caller` | `kinds lock --check` finds that the lock file is not what `kinds lock` would write | `path`, the lock file's; and `added`, `changed` and `removed`, three lists of kinds, each with its version: those that a program gives and the file lacks, those that both hold with different digests, and those that the file holds and no program gives; and `added_count`, `changed_count` and `removed_count`, how many kinds each of the three has in all, since each list holds its first, as many as fit the line (command line §10) |
| `no_kind` | `not_found` | `caller` | `kinds show` is asked for a kind of which neither the build nor the folder's lock file holds a manifest | `kind`, as it was asked for |

`lock_stale` is `generic`, as `not_passed` is: the leaf judged, and its answer is no (command line, "Why a leaf that judges says `false` for a no").

## 8. Laws

Each cell says what holds its law, as [foundations](foundations.md) §4 says a cell does.

| | Law | Its holder |
|---|---|---|
| W1 | **What `init` writes passes.** In a project that `init` wrote, with either switch, on a machine that has the language's tools and whose tools take the program's own build of the library, at the program's version, `check` refuses nothing, `test` passes, `kinds lock --check` passes, and a run that `dev`'s `start` starts completes | cases of the census (command line §14) that run those leaves on what `init` writes, once for each language; so far two tests of the program, `a_project_in_python_that_init_writes_passes_as_it_stands` and `a_project_in_rust_that_init_writes_passes_as_it_stands`, each over one project that `init` writes, on a machine whose tools are given the program's own build of the library; and, of a run where `dev` is told a `postgres` store, `the_folder_of_a_first_session_runs_over_a_postgres_store`, over the folder that a first session of a project in Python left |
| W2 | **A lock file is written once.** `kinds lock` after `kinds lock`, of a project that has not changed between them, writes nothing, and `kinds lock --check` is refused exactly where `kinds lock` would write | cases of the census over a project whose lock file is right, one that lacks a kind, one that holds a kind too many and one whose manifest differs; so far two tests of `kinds lock`: `the_lock_file_is_written_from_the_programs_once`, over a project whose lock file is written, written again and then checked, and `check_says_how_a_stale_lock_file_differs_and_writes_nothing`, over one lock file that lacks a kind, holds a kind too many and holds a kind whose manifest differs |
| W3 | **What is live is what the folder states.** After each deployment that `dev` makes, the workflows that are live in the space `dev` are those of the folder's documents, each at the revision of its document and its manifests | cases of `dev` that change a document, add one and remove one, and read the space after each; so far `what_is_live_is_what_the_folder_states`, which adds a document, changes it, changes the manifest of its kind alone and removes it, and after each holds the changes that `dev`'s `deployed` names, that a run of each workflow of the folder starts from the revision of its document and its manifests, and that a plan of the folder that prunes holds no change, in place of a read of the space |
| W4 | **A change that is refused changes nothing.** After a change that leaves a finding, after which a worker's program gives no manifests in the making that counts, or whose deployment's plan is a refusal, what is live in the space is what was live before it, and the workers' programs that ran before it still run | the same cases, with a change that leaves a finding, one after which a program gives no manifests, and one whose plan is a refusal; so far `a_change_that_is_refused_changes_nothing`, over a change that leaves a finding, one after which a program gives no manifests, one whose deployment is refused and one whose plan is a refusal: it holds what `dev` writes of each and that the workers' programs go on, and reads nothing of the space |
| W5 | **`dev`'s two streams hold its events and its log alone.** What a program that `dev` started to work writes, on either of its streams, is in `said` events and nowhere else | a case of the census whose worker's program writes on both of its streams; so far a test of the program, `dev_s_two_streams_hold_its_events_and_its_log_alone`, over a project whose second worker's program writes a line on each of its streams |
| W6 | **Skills are written whole.** After `skills install`, each folder of a skill holds the build's files of it and no other, and a second invocation changes no file | cases of the leaf over a folder that holds an older skill with a file that the build lacks |
| W7 | **A program that `dev` starts to work is told `dev`'s runner.** Each time that `dev` starts a worker's program to work, the program is told the runner that `dev`'s settings name, and under the Temporal runner where Temporal is reached, as those settings say it | tests of the program: `a_worker_s_program_is_told_the_runner_as_dev_s_settings_say_it`, over projects whose second worker's program writes the variables that it is told, one under each runner, and `a_run_completes_under_dev_on_temporal_told_by_a_file_alone`, over a run of the Temporal runner that a settings file alone names; and a test of `dev`'s own crate, `a_program_is_told_what_dev_is_given_over_what_dev_has`, over a program that is started, ends and is started again |
| W8 | **The folder of a first session runs on Temporal with its library's part named.** In a project that `init` wrote, on a machine as W1 says, whose tools also take what the library's part for Temporal needs, with that part named in the project's dependency file, as its program's own refusal says it, and nothing else of the project changed, a run that `dev`'s `start` starts under the Temporal runner completes as it does under the local runner, provided that Temporal is reached, that no other server and no other worker uses `dev`'s Temporal namespace, that `dev`'s settings name no queue for the namespace of the project's kinds, that the server's queue has another name than that namespace, and that the local runner has not served the store | tests of the program over the folder that a first session under the local runner left, one of a project in each language, in each of which a run completes on Temporal; so far, of a project in Python, `the_folder_of_a_first_session_runs_on_temporal_with_its_library_s_part_named`, over one such folder, and `the_folder_of_a_first_session_runs_on_temporal_over_a_postgres_store`, over a copy of another, where `dev` is told a `postgres` store; and of a project in Rust, `a_project_in_rust_that_init_writes_passes_as_it_stands`, which holds the line that the program's refusal says, and that cargo, given that line, takes the library with its feature `temporal`, and builds nothing with it, and `a_run_completes_under_dev_on_temporal_told_by_a_file_alone`, over a worker's program in Rust that is built with the feature and that `init` did not write; no test builds with the feature a project in Rust that `init` wrote, so none holds that a run of one completes on Temporal |

## 9. Words

| Word | Meaning |
|---|---|
| **project** | a folder that holds a project file, with the documents, the scenarios, the lock file and the event file that stand in it |
| **project file** | `kinegraph.toml`: the file that names the programs of a project's workers (§2) |
| **event file** | `event.json`: one event that a run of a project's workflow is started with (§1). The *event* in it is graphs', of a trigger (contexts §3) |
| **skill** | a guide for one job, carried inside a build: a folder that holds a `SKILL.md` (§6). A guide under `.agents/skills/` of this repository is for whoever changes kinegraph, and no build carries it |

| Not said | Said |
|---|---|
| workspace | a project |
| template, of what `init` writes | a project. A *template* is text with slots (document §4) |
| watch, hot reload | `dev` answers a change to a file (§5) |
| command, of a worker's | its program. `command` is the name of the project file's key, which holds the words that start it; a *command* is the machine's (machine §3) |

## Why

**Why a file is known by its name.** A leaf that is given a folder has to say which of its files are documents before it has read one. A name says it at no cost, says it of a file that is broken too, and lets an editor bind the published schema to the file. Telling by what a file holds would leave out a document whose first key is misspelt, with no word.

**Why a leaf takes the files of the folder itself, and none beneath.** A walk beneath a folder meets what a build leaves there, and then needs a rule for what to leave out. The folder itself holds what its author put there. A leaf can be given another folder, and that costs one more word.

**Why the project file holds the workers' programs, and nothing else.** Everything else that a leaf needs is in a file that already says it: a document names its kinds, a scenario its document, the lock file its manifests. Only how a kind's code is started is written nowhere, and it differs with every language and every way of building.

**Why `init` writes a project that passes.** An author who starts from a project that fails does not know whether the first fault is the author's own. One that passes makes every later refusal the answer to a change.

**Why `init` writes the lock file and asks no program for it.** `init` works on a machine that has neither language, and with no network. The build holds the manifest of the kind that it writes, one for each language, since two libraries may write one kind's schemas in two ways and no schema of a manifest is rewritten ([manifest](manifest.md) §5); the namespace is the one text in it that `<name>` gives. Law W1 holds each to be what its language's program gives.

**Why `init` names the library and not where it is found.** A line that says where the library is found, a folder, an index or a revision, holds a fact of one machine or of one build, and stays in the project once the project moves and once a release publishes the library. The machine that has the library says where, to its own tools, and what `init` writes reads the same on every machine.

**Why the library's version is exact.** The lock file that `init` writes holds the manifest that the build holds, which is what the library built with the program works out of the kind's code. Another version may work out another, and `kinds lock --check` would refuse a project that `init` had just written. A build that is no release shares its version with others ([versions](versions.md) §4), so the project passes with the library that was built with the program, which the version alone does not name.

**Why the kind's namespace is the project's name.** Any worker that carries a kind may take any job of it in its space ([worker](worker.md) §1), so two projects that wrote one kind's name would take each other's jobs in a space that both deploy to.

**Why `dev` begins only once the folder is deployed.** `ready` is the one event that a caller waits for, and what follows it is a start. Were `ready` written when the server listens, the first start would race the first deployment, and an agent's first run would be refused for a workflow that is not live.

**Why the lock file is made once more after a change that comes while it is made.** The first run of a program may write under the folder, its language's own lock file among what it writes. Answered as any change is, that write would end the workers' programs just after `ready`, under the first run that an author starts. Made once more, the lock file is of the folder as the author left it, a file saved meanwhile too. Once and no more, so that a program that writes at each of its runs does not keep `dev` at the first of the four. Such a program still keeps `dev` answering changes, each with all four, until the `.gitignore` file of the project's folder ignores what it writes.

**Why a change that is refused leaves what was live.** An author writes a file half done many times an hour. A `dev` that stopped serving at each of those would refuse its author's next start, and would end the workers that carry the runs in flight. One that keeps the last state that worked lets the author go on.

**Why what a worker writes is an event.** An author needs it: what a step printed is how its fault is found. Standard error is the program's log, which holds no content ([security](security.md) §4), and a worker's program writes whatever its author prints. As an event it stands on the one stream that a caller already reads, says which program wrote it, and is bounded. It may hold what a run carried, so `dev` states `untrusted`.

**Why `dev` takes no evidence.** A scenario's rehearsal takes time that grows with a project, and `dev` answers each change. `test` rehearses, and `releases deploy` carries what it found to a space that others read.

**Why `dev` serves in development alone.** It deploys with no credential and starts workers that present none. In `production` each of those is refused, and a `dev` that asked for a credential would be a second way to deploy, with none of a deployment's evidence.

**Why the skills are inside the build.** A guide that ships apart from its program drifts from it: it names a leaf that the program at hand does not have, and an agent trusts the guide. A build's skills are of that build, and their version says which.

**Why a skill states no fact.** What a leaf takes and gives is said by `describe`, and what a page states by `docs`, each of the build at hand. A skill that said either again would be a second text to keep true, read by a reader that cannot tell which of the two is right.
