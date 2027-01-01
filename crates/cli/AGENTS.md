`crates/cli/` is the row `cli`: the program's leaves and the client of its HTTP API ([`crates/map.toml`](../map.toml)). The hubs above it hold for it too. Its words are its pages': a setting's, a layer's and a mode's are the [settings page](../../docs/spec/settings.md)'s, and a leaf's the [command line page](../../docs/spec/cli.md)'s.

## Rules

- **A leaf, a reason and a refusal are written as [`writing-clis`](../../.agents/skills/writing-clis/SKILL.md) says,** and the line as the command line page states it. What the census holds is that page's §14. Held by a reader.
- **A crate of the row imports its own row, `formats` and `utils` alone,** but for a crate that a line of `imports-also` in [`crates/map.toml`](../map.toml) names, with the contexts that it imports: `settings`, with access, `graphs`, with graphs, and `rehearsals`, with rehearsals. Held by the check `map`. That `settings` holds no leaf is held by a reader.
- **A crate of the row but `settings` and `store` is the package `kinegraph-cli-<folder>`,** since a folder here may bear a context's name, which the formats crates take. Held by a reader.
- **Change this file in the change that adds a crate to the row, or a rule of its own.**

## Map

- `client`: what a leaf that asks a server is told, judged in the command line's order (variables before `--help`, then server, space and credential), and what its description holds of it; its one call of the API, answered with the reply as JSON, a leaf's refusal or what no reason names; the caller's files that it reads and writes; the reasons of any call in a space; and the line of a leaf that it runs (command line §5, §6, §8, §10). Its calls are held against the library's test server, read by path.
- `convert`: `convert`, which writes the file of this format that a document of the old format becomes, or a scenario beside its converted document, and names what may mean something else and what is left, asking no server and reaching no network (converting §1–§6).
- `dev`: `dev`, which serves a project's folder once the host has started its server: its passes, its record of the files and the workers' programs (project §5).
- `graphs`: `check`, which checks each document of the paths given beside its folder's lock file, asking no server (command line §8, document §7, manifest §5); and `kinds lock`, `kinds list` and `kinds show`, which write or judge a project's lock file from its workers' programs and read a folder's (project §4, §7); and, for `convert`, the nodes of one document that the check passes. Its example `stand_in` is a worker's program for its tests.
- `init`: `init`, which writes a new project in Python or Rust that passes as it stands, its lock file held in the build for each language, asking no server and reaching no network (project §3).
- `log`: the program's log on standard error: the level that `--verbose` or `KINEGRAPH_LOG` gives, and the logger that writes the program's own records at it (command line §1, security §4).
- `project`: the names of a project's files, each stated once; a folder's lock file, read as text, and that of a document's own folder, read once for each folder; the project file, read strictly into its workers; and a worker's program, started, timed, ended and heard (project §1, §2, §4, manifest §5).
- `rehearsals`: `test`, which holds each scenario of the paths given to the document that it names, checked beside that document's folder's lock file, and rehearses each that fits, asking no server (command line §8, scenario §1, §6). What this build does not carry out, and a fault of the program's own, it hands the program to say on standard error, since no reason names them.
- `releases`: `releases plan` and `releases deploy`, which check and rehearse a folder through `graphs` and `rehearsals`, then make one call of the context `releases` (API §7.2); and `releases deployment`, which reads one.
- `runs`: `runs start`, `runs read` and `runs message`, each one call of the context `runs` (API §7.1) through `client`, and `runs wait`, which asks `read` again, held, until the run ends. Their calls are held against their tests' own server, as the library's judges a worker's alone.
- `runtime`: the tree of a build's leaves, in its groups, the reader of an invocation's words against it, the lines that the tree answers itself (`describe`, the listing and the version) and of a leaf that ran (its result, whole, as a page of a list, in part, cut or in the file of `--out`, as command line §10 bounds a line, and a refusal of its own; of a leaf that asks a server, the result passed through, and what it met, each with where it asked), the names of the six kinds that `describe` answers, the words of the pages that the host hands it, the `ready` event of a leaf that stays, the cut of a text the caller gave, and of a text that an event holds to its longest start that fits, the reader of a file that it names, as text or TOML, from the folder the program started in, of the files of the paths that a leaf is given, and of the one folder that it takes, and the writer of a line with its exit class and of an event (command line §1, §2, §5, §7, §10). The host reads its words and prints its lines and events through it.
- [`settings`](settings/AGENTS.md): a server's settings, read once as it starts (settings §1–§4): the table of settings, the file walked strictly, the identity providers and the listed credentials, the store and the runner, each with its rules, and the rules over several settings; what a worker's program is told so that it serves that runner (worker §5); and what a start does not take, handed to the program as its refusal (command line §5).
- [`store`](store/AGENTS.md): a server's store, in SQLite or in Postgres, as its settings name it: reached, its version read; for `migrate`, made where missing and moved forward by the moves that a host hands it; as a server starts, served by versions §3's table; or refused with the command line's reason (§5).

## Language

Owns:

- **client**, of a leaf: the server, the space and the credential that a leaf that asks a server is told, once for an invocation, through which it makes its one call (`crates/cli/client`). The plain sense, any caller of a server, is the [API page](../../docs/spec/api.md)'s.
- **kind**, of an error of the system: the one word of `cli_log::KINDS`, or `other`, by which a log line says it ([security](../../docs/spec/security.md) §4); of `dev`'s watcher, also `watch_limit_reached`, its own. Not a node's kind, which is [types](../../docs/spec/types.md)'s.
- **record**, of `dev`: what `dev` keeps of how the files under a project's folder stand between two looks, by which it judges whether a change came (project §5). Not a run's record, which is [record](../../docs/spec/record.md)'s.
- **pass**, of `dev`: one making of the lock file, check, deployment and start of the workers' programs, or of the check and the deployment alone where a change asks for no more (project §5). Not a scenario's pass, which is [scenario](../../docs/spec/scenario.md)'s, nor a value's, which is [types](../../docs/spec/types.md)'.
- **unread**, of a row of a page's table of words: of a form that the runtime's reader of the pages does not know, which `unread` names by its page and the row, as it names a page with no table of words. `settings::Unread` is another: why a settings file is not read. Not another hub's unread.

Reads from the [command line page](../../docs/spec/cli.md), §15:

- **leaf**: one thing that the program does, named by its path in the tree.
- **invocation**: one running of the program: its name, and the words that it is given.
- **tree**: the leaves of a build, in their order.
- **option**: a word of an invocation that opens with `--`.
- **switch**: an option that takes no value.
- **listing**: what the program answers where it is given no word but `--human` or `--verbose`, or the first words of paths.
- **first words**, of a path: its leading words, short of the whole path; the tree's first words are the first word of each path.
- **description**: what `describe` returns: of the program, of a leaf, or of a name's senses.
- **name**, of `describe`: the words that `describe` is asked for, of one of the six kinds of §7; `Names` is its plural, and no word of its own.
- **path**, of a leaf: the words that name it in the tree, such as `runs start`.
- **line**: the one JSON object that the program prints for an invocation that asks for it.
- **reason**: the fixed name of why a refusal was given: the program's own, or a server's, which the program carries whole.
- **next action**: an invocation that may follow a line, written so that it runs as it is.
- **session**, of a caller: the invocations that one `KINEGRAPH_SESSION` names.
- **census**: the test that runs every leaf and provokes every reason.
