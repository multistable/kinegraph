# Layers

How to choose between two layers, and when a port is earned. The skill's table says what each layer holds; this says how to tell.

## The questions, from the bottom

1. **Can it be stated with no clock, no network, no environment and no random source, as a function of what it is given?** `domain`. A decision belongs here even when one caller uses it; the time is passed in, never read.
2. **Is it a trait that the layers above call, and that something outside implements?** `ports`, with the suite that every implementation passes.
3. **Does it speak to one supplier, such as a database driver, a vendor's client or a file system?** `infrastructure`. It is the only way in for that supplier: no other layer names the supplier's library.
4. **Does it do one thing that a caller asks, by applying the domain's decisions and calling ports?** `application`.
5. **Does it coordinate over time, keep state between events, and wake on a timer or a message?** `processes`.
6. **Does it turn a request from outside into a call, and the answer into a response?** `api`.

## Telling two apart

- **`domain` against `application`.** If the code would need a port to run, the part that needs it is `application`; what it decides is `domain`. A use case that holds an `if` the domain could state is moved down.
- **`application` against `processes`.** A use case runs and returns. A process lasts: it keeps state, and is woken again. A process calls use cases; it does not repeat them.
- **`api` against `application`.** An adapter that decides anything, beyond reading its transport, has a use case in it. Move the decision down, and keep the adapter thin.
- **`infrastructure` against `ports`.** The trait is a port, and stands where its callers can see it; the implementation is infrastructure, and only a host wires it in.

## When a port is earned

A port is a trait, and a trait costs a second place to read. It is earned when one of these holds:

- **A forbidden import:** the caller may not import the supplier, as a domain may not import a database driver.
- **Two real implementations:** two stores, two runners, a real one and one that a rehearsal drives.
- **Something slow, random or outside:** a clock, a source of ids, the network, so that a test can stand in for it.

A port is passed as one value, not as a set of loose functions. Its suite is written once, and every implementation passes it. The context's hub says why each port exists, when the context has a hub.

## A context's own data

Each context keeps its own data: its own tables and its own migrations, in its own `infrastructure`. No context reads another's tables; it asks the other's application instead.

## What a layer folder holds

A layer of a context is a folder of crates, `crates/contexts/<context>/<layer>/<crate>`. A layer has a folder only once it has code, and a context has only the layers it needs: a context with no supplier has no `infrastructure`. Held by the check `map`, which also refuses a crate at no place of the map.
