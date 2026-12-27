`crates/cli/` is the row `cli`: the program's leaves, and the client of its HTTP API ([`crates/map.toml`](../map.toml)). The hubs above it hold for it too. Its words are its pages': a setting's, a layer's and a mode's are the [settings page](../../docs/spec/settings.md)'s, and a leaf's the [command line page](../../docs/spec/cli.md)'s.

## Rules

- **A leaf, a reason and a refusal are written as [`writing-clis`](../../.agents/skills/writing-clis/SKILL.md) says,** and the line as the command line page states it. What the census holds is that page's §14. Held by a reader.
- **A crate of the row imports its own row, `formats` and `utils` alone,** but for a crate that a line of `imports-also` in [`crates/map.toml`](../map.toml) names, with the contexts that it imports: `settings`, with access, and `graphs`, with graphs. Held by the check `map`. That `settings` holds no leaf is held by a reader.
- **A setting is one row of `settings/src/table.rs`,** with the name, the variable and the option that settings §2 gives it, and the type that its value is read into, which says what it takes. A host takes the options from that table, and writes them nowhere else. Held by `each_setting_is_named_as_the_page_names_it`, and in the host by `serve_takes_the_options_of_the_settings_table`.
- **A start says every refusal that it finds,** not the first alone (settings §4), and judges a rule only over settings that were read. Held by `settings_with_several_faults_are_refused_with_every_one`.
- **A refusal names its setting as the file writes it, and the layer that gave it,** says the change to make, and never repeats the value that it refuses. Held by a reader.
- **What SQLite meets on a store is refused in one place, `store::refusal`, as the command line's reason and `why` for it** (command line §5); `migrate` and `served` answer nothing else of it, and `Opened::refusal` gives it for what a host meets on the store that it took. Held, that each fault has its refusal, by `each_fault_is_the_command_line_s_refusal_of_it`; that the two answer nothing else, by a reader; that `Opened::refusal` gives it with the store's own path, `:memory:` for a store in memory, by `what_a_host_meets_on_a_store_that_it_took_is_refused_with_its_own_path`.
- **`store::served` is the store that a server serves as it starts, by versions §3's table**, which says each row; what the page does not say: a `memory` store is made anew at each start and moved by every move, and a store that is refused at its first reading, by `served` or by `migrate` as newer, is refused through a connection that is given its busy time alone, so that it stays in the journal that it was in; one that changes between that reading and the next is judged by the next, after its settings are given. Held, the table, by `a_store_at_the_build_s_version_or_the_next_is_served_as_it_stands`, `a_server_in_development_makes_and_moves_a_store_that_is_older_or_not_there`, `a_server_in_production_refuses_a_store_that_is_older_or_not_there` and `a_store_newer_than_the_next_is_refused_in_either_mode`; the `memory` store, by `a_store_in_memory_is_made_anew_and_moved_by_every_move`; that `Opened::further` reaches the one database that `served` opened, a `memory` store's shared by its name with the connections of the process, with the busy time that the store was served with, a file's further connection reading back the settings that the first reads back, and that two stores in memory are two, by `a_further_connection_to_a_store_in_memory_reaches_the_same_database`, `two_stores_in_memory_are_two_databases` and `a_further_connection_to_a_file_s_store_reads_what_the_first_wrote`; that the further connection is given those settings, and does not hold them as the bundled SQLite's defaults or as the file's journal, by a reader; a refused store in the journal that it was in, by `a_store_that_a_server_refuses_is_left_as_it_was` and `a_newer_store_in_the_rollback_journal_is_refused_with_its_bytes_unchanged`; that `migrate` and `served` share their making and moving by private functions, by a reader.
- **A crate of the row but `settings` and `store` is the package `kinegraph-cli-<folder>`,** since a folder here may bear a context's name, which the formats crates take. Held by a reader.
- **Change this file in the change that adds a crate to the row, or a rule of its own.**

## Map

- `client`: what a leaf that asks a server is told, judged in the command line's order (the variables before `--help`, then the server, the space and the credential), its one call of the API, answered with the reply as JSON or a refusal as a leaf says one, the caller's files that it reads and writes, the reasons that any call in a space may answer, and the line that the program makes of a leaf that it runs (command line §5, §6, §8, §10). Its calls are held against the library's test server, read by its path.
- `graphs`: the leaf `check`, which takes the documents of the paths that it is given and checks each beside the lock file of its own folder, asking no server (command line §8, document §7, manifest §5).
- `runs`: the leaves `runs start` and `runs read`, each one call of the context `runs` (API §7.1) through `client`, and `runs wait`, which asks `read` again, held, until the run has ended. Their calls are held against a server of their tests' own, since the library's judges a worker's calls alone.
- `runtime`: the tree of a build's leaves, in its groups, the reader of an invocation's words against it, the lines of what the tree answers itself (`describe`, the listing and the version) and of a leaf that ran (its result and a refusal of its own; for a leaf that asks a server, the result that it passed through, or its cut where the whole would be past the bound or nest deeper than anything read, the file that `--out` wrote, and what it met, each with where it asked), the names of the six kinds that `describe` answers, the words read from the pages that the host hands it, the `ready` event of a leaf that stays, the cut of a text that the caller gave, the reader of a file that it names, from the folder that the program was started in, and the files that a leaf takes of the paths that it is given, and the writer of a line with its exit class and of an event (command line §1, §2, §5, §7, §10). The host reads its words, and prints its lines and events, through it.
- `settings`: a server's settings, read once as it starts (settings §1 to §4): the table of the settings read, the file walked strictly, the listed credentials, the store and the runner, each with its rules, and the rules that rest on more than one setting; and what a start does not take, handed to the program as its refusal (command line §5).
- `store`: a server's store, as its settings name it: reached and its version read; for `migrate`, made where it is missing and moved forward by the moves that a host hands it; as a server starts, served by versions §3's table, with a further connection to the one database for another context's adapter; or refused with the reason that the command line gives (command line §5).

## Language

Owns:

- **client**, of a leaf: the server, the space and the credential that a leaf that asks a server is told, once for an invocation, through which it makes its one call (`crates/cli/client`). The plain sense, any caller of a server, is the [API page](../../docs/spec/api.md)'s.
- **unread**, of a row of a page's table of words: of a form that the runtime's reader of the pages does not know, which `unread` names by its page and the row, as it names a page with no table of words. `settings::Unread` is another thing: why a settings file is not read. Not another hub's unread.

Reads from the [command line page](../../docs/spec/cli.md):

- **leaf**: one thing that the program does, named by its path in the tree (§15).
- **invocation**: one running of the program: its name, and the words that it is given (§15).
- **tree**: the leaves of a build, in their order (§15).
- **option**: a word of an invocation that opens with `--` (§15).
- **switch**: an option that takes no value (§15).
- **listing**: what the program answers where it is given no word but `--human` or `--verbose`, or the first words of paths (§15).
- **first words**, of a path: its leading words, short of the whole path; the tree's first words are the first word of each path (§15).
- **description**: what `describe` returns: of the program, of a leaf, or of a name's senses (§15).
- **name**, of `describe`: the words that `describe` is asked for, of one of the six kinds of §7; `Names` is its plural, and no word of its own (§15).
- **path**, of a leaf: the words that name it in the tree, such as `runs start` (§15).
- **line**: the one JSON object that the program prints for an invocation that asks for it (§15).
- **reason**: the fixed name of why a refusal was given: the program's own, or a server's, which the program carries whole (§15).
- **next action**: an invocation that may follow a line, written so that it runs as it is (§15).
- **session**, of a caller: the invocations that one `KINEGRAPH_SESSION` names (§15).
- **census**: the test that runs every leaf and provokes every reason (§15).
