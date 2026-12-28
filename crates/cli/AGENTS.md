`crates/cli/` is the row `cli`: the program's leaves and the client of its HTTP API ([`crates/map.toml`](../map.toml)). The hubs above it hold for it too. Its words are its pages': a setting's, a layer's and a mode's are the [settings page](../../docs/spec/settings.md)'s, and a leaf's the [command line page](../../docs/spec/cli.md)'s.

## Rules

- **A leaf, a reason and a refusal are written as [`writing-clis`](../../.agents/skills/writing-clis/SKILL.md) says,** and the line as the command line page states it. What the census holds is that page's §14. Held by a reader.
- **A crate of the row imports its own row, `formats` and `utils` alone,** but for a crate that a line of `imports-also` in [`crates/map.toml`](../map.toml) names, with the contexts that it imports: `settings`, with access, `graphs`, with graphs, and `rehearsals`, with rehearsals. Held by the check `map`. That `settings` holds no leaf is held by a reader.
- **A setting is one row of `settings/src/table.rs`,** with the name, the variable and the option that settings §2 gives it, and the type that its value is read into, which says what it takes. A host takes the options from that table, and writes them nowhere else. Held by `each_setting_is_named_as_the_page_names_it`, and in the host by `serve_takes_the_options_of_the_settings_table`.
- **A start says every refusal that it finds,** not the first alone (settings §4), and judges a rule only over settings that were read. Held by `settings_with_several_faults_are_refused_with_every_one`.
- **A refusal names its setting as the file writes it, and the layer that gave it,** says the change to make, and never repeats the value that it refuses. Held by a reader.
- **What SQLite meets on a store is refused in one place, `store::refusal`, as the command line's reason and `why` for it** (command line §5); `migrate` and `served` answer nothing else of it, and `Opened::refusal` gives it for what a host meets on the store that it took. Held, that each fault has its refusal, by `each_fault_is_the_command_line_s_refusal_of_it`; that the two answer nothing else, by a reader; that `Opened::refusal` gives it with the store's own path, `:memory:` for a store in memory, by `what_a_host_meets_on_a_store_that_it_took_is_refused_with_its_own_path`.
- **`store::served` is the store that a server serves as it starts, by versions §3's table**, which says each row; what the page does not say, the crate's own doc says, of `served`, `migrate` and `Opened::further` ([`store/src/lib.rs`](store/src/lib.rs)). Held, the table, by `a_store_at_the_build_s_version_or_the_next_is_served_as_it_stands`, `a_server_in_development_makes_and_moves_a_store_that_is_older_or_not_there`, `a_server_in_production_refuses_a_store_that_is_older_or_not_there` and `a_store_newer_than_the_next_is_refused_in_either_mode`; the `memory` store, by `a_store_in_memory_is_made_anew_and_moved_by_every_move`; a further connection, by `a_further_connection_to_a_store_in_memory_reaches_the_same_database`, `two_stores_in_memory_are_two_databases` and `a_further_connection_to_a_file_s_store_reads_what_the_first_wrote`; a refused store in the journal that it was in, by `a_store_that_a_server_refuses_is_left_as_it_was`, `a_newer_store_in_the_rollback_journal_is_refused_with_its_bytes_unchanged` and `a_store_refused_as_it_is_held_is_neither_read_opened_nor_moved`; what holding is handed, by `holding_is_handed_no_store_that_is_newer_than_the_next_not_there_or_in_memory`, and what SQLite meets there, by `what_sqlite_meets_as_a_store_is_held_is_its_refusal`; that a further connection is given the store's settings, and that `migrate` and `served` share their making and moving, by a reader.
- **A crate of the row but `settings` and `store` is the package `kinegraph-cli-<folder>`,** since a folder here may bear a context's name, which the formats crates take. Held by a reader.
- **Change this file in the change that adds a crate to the row, or a rule of its own.**

## Map

- `client`: what a leaf that asks a server is told, judged in the command line's order (variables before `--help`, then server, space and credential), and what its description holds of it; its one call of the API, answered with the reply as JSON, a leaf's refusal or what no reason names; the caller's files that it reads and writes; the reasons of any call in a space; and the line of a leaf that it runs (command line §5, §6, §8, §10). Its calls are held against the library's test server, read by path.
- `dev`: `dev`, which serves a project's folder once the host has started its server: its passes, its record of the files and the workers' programs (project §5).
- `graphs`: `check`, which checks each document of the paths given beside its folder's lock file, asking no server (command line §8, document §7, manifest §5); and `kinds lock`, `kinds list` and `kinds show`, which write or judge a project's lock file from its workers' programs and read a folder's (project §4, §7). Its example `stand_in` is a worker's program for its tests.
- `init`: `init`, which writes a new project in Python or Rust that passes as it stands, its lock file held in the build for each language, asking no server and reaching no network (project §3).
- `log`: the program's log on standard error: the level that `--verbose` or `KINEGRAPH_LOG` gives, and the logger that writes the program's own records at it (command line §1, security §4).
- `project`: the project file, read strictly into its workers, and a worker's program, started, timed, ended and heard (project §2, §4).
- `rehearsals`: `test`, which holds each scenario of the paths given to the document that it names, checked beside that document's folder's lock file, and rehearses each that fits, asking no server (command line §8, scenario §1, §6). What this build does not carry out, and a fault of the program's own, it hands the program to say on standard error, since no reason names them.
- `releases`: `releases plan` and `releases deploy`, which check and rehearse a folder through `graphs` and `rehearsals`, then make one call of the context `releases` (API §7.2); and `releases deployment`, which reads one.
- `runs`: `runs start` and `runs read`, each one call of the context `runs` (API §7.1) through `client`, and `runs wait`, which asks `read` again, held, until the run ends. Their calls are held against their tests' own server, as the library's judges a worker's alone.
- `runtime`: the tree of a build's leaves, in its groups, the reader of an invocation's words against it, the lines that the tree answers itself (`describe`, the listing and the version) and of a leaf that ran (its result, whole, as a page of a list, cut or in the file of `--out`, as command line §10 bounds a line, and a refusal of its own; of a leaf that asks a server, the result passed through, and what it met, each with where it asked), the names of the six kinds that `describe` answers, the words of the pages that the host hands it, the `ready` event of a leaf that stays, the cut of a text the caller gave, the reader of a file that it names, as text or TOML, from the folder the program started in, of the files of the paths that a leaf is given, and of the one folder that it takes, and the writer of a line with its exit class and of an event (command line §1, §2, §5, §7, §10). The host reads its words and prints its lines and events through it.
- `settings`: a server's settings, read once as it starts (settings §1–§4): the table of settings, the file walked strictly, the listed credentials, the store and the runner, each with its rules, and the rules over several settings; and what a start does not take, handed to the program as its refusal (command line §5).
- `store`: a server's store, as its settings name it: reached, its version read; for `migrate`, made where missing and moved forward by the moves that a host hands it; as a server starts, served by versions §3's table, with a further connection to the one database for another context's adapter; or refused with the command line's reason (§5).

## Language

Owns:

- **client**, of a leaf: the server, the space and the credential that a leaf that asks a server is told, once for an invocation, through which it makes its one call (`crates/cli/client`). The plain sense, any caller of a server, is the [API page](../../docs/spec/api.md)'s.
- **kind**, of an error of the system: the one word of `cli_log::KINDS`, or `other`, by which a log line says it ([security](../../docs/spec/security.md) §4). Not a node's kind, which is [types](../../docs/spec/types.md)'s.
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
