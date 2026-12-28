# Layers

How to choose between two layers, and when a port is earned. The skill's table says what each layer holds; this says how to tell.

## The questions, from the bottom

1. **Can it be stated with no clock, no network, no environment and no random source, as a function of what it is given?** `domain`. A decision belongs here even when one caller uses it; the time is passed in, never read.
2. **Is it a trait that the layers above call, and that something outside implements?** `ports`, with the suite that every implementation passes.
3. **Does it speak to one supplier, such as a database, a vendor's client or a file system?** `infrastructure`. It is its context's only way in to that supplier: no other layer of the context names the supplier's library, and the layers above reach the supplier through a port. A context's tables, queries and moves stand in its adapter. Where several contexts each keep their own tables in one database, the supplier's library is named once, by a crate of `utils` that holds what every connection to that database shares, its settings and how its version is kept and moved, and knows no context's tables, as `crates/utils/sqlite` is for SQLite and `crates/utils/postgres` for Postgres. Three may read that crate: an adapter, for its own context's tables; a crate of the `cli` row that opens a store as the settings say, reads its version and moves it, by the moves that a host hands it; and a host, which hands the connection on to each adapter. No other layer of a context reads it. A supplier's library that the dependency policy lists (`deny.toml`) is refused in every crate that its line does not name, which is held by `a_dependency_is_held_to_the_policy`. That a line names no crate but one that may reach its supplier, that a supplier with no library to list, as a file system is, is reached through its adapter alone, and that none but those three reads the crate that names a shared database's library, are held by a reader.
4. **Does it do one thing that a caller asks, by applying the domain's decisions and calling ports?** `application`.
5. **Does it coordinate over time, keep state between events, and wake on a timer or a message?** `processes`.
6. **Does it turn a request from outside into a call, and what the call gives back into a reply?** `api`.

## Telling two apart

- **`domain` against `application`.** If the code would need a port to run, the part that needs it is `application`; what it decides is `domain`. A use case that holds an `if` the domain could state is moved down.
- **`application` against `processes`.** A use case runs and returns. A process lasts: it keeps state, and is woken again. A process calls use cases; it does not repeat them.
- **`api` against `application`.** An adapter that decides anything, beyond reading its transport, has a use case in it. Move the decision down, and keep the adapter thin.
- **`infrastructure` against `ports`.** The trait is a port, and stands where its callers can see it; the implementation is an adapter of `infrastructure`, which only a host wires in, or a runner of `processes`.

## When a port is earned

A port is a trait, and a trait costs a second place to read. It is earned when one of these holds:

- **A forbidden import:** the caller may not import the supplier's library, as a domain may not import a database's.
- **Two real implementations:** two stores, two runners, a real one and one that a rehearsal drives.
- **Something slow, random or outside:** a clock, a source of ids, the network, so that a test can stand in for it.

A port is passed as one value, not as a set of loose functions. Its suite is written once, and every implementation passes it, in its own tests. One whose source can fail to answer also holds there what it answers then, since only it can make its source stop. Both are held by a reader. The context's hub says why each port exists, when the context has a hub.

## What a layer folder holds

A layer of a context is a folder of crates, `crates/contexts/<context>/<layer>/<crate>`. A layer has a folder only once it has code, and a context has only the layers it needs: a context with no supplier has no `infrastructure`. Held by the check `map`, which also refuses a crate at no place of the map.
