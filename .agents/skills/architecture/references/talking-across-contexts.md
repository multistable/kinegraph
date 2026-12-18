# Talking across contexts

How one context uses another, and what crosses between them. The map says which may use which; this says how.

## Only the published language crosses

A context reaches a lower one through that one's `application` alone: it calls a use case, and is given back a value of the lower context's published language. It never imports the lower one's `domain`, `ports`, `infrastructure` or `processes`. Stores, ports and runners stay inside the context that owns them.

The published language is `formats`, one crate for each context, in the same order as the map. A type that crosses a boundary, or that another program reads, is defined there, with a version. A type that stays inside its context is defined in its context.

## Calls go down; news goes up by being read

A lower context never calls a higher one. When a higher context must learn what happened below, it reads it: intake reads the changes that releases makes live, and keeps its registrations from them. Releases does not tell intake.

When a lower context seems to need a higher one's answer, one of these holds:

- **The decision belongs to the higher context.** Move it there.
- **A view needs both.** The command line or the UI puts the view together from each context's API. Neither context composes the other.
- **The map is wrong.** That is a change of the map, in a pull request of its own, never an exception added for one call.

## Two contexts that build on another's model

Two pairs are declared on the [contexts page](../../../../docs/spec/contexts.md): runs builds on graphs, since running a graph is its whole work, and rehearsals on runs, since a rehearsal drives the same machine. Each still reaches the lower one as the map allows. Any other pair that builds on another's model is a change of the map.

## Strangers

intake and rehearsals stand on one line of the map: neither uses the other. A rehearsal says what arrives itself; intake takes what arrives from outside. Held by the check `map`.

## A word on both sides

Where a word stands in two contexts, each keeps its own sense, and each context's page says where the sense changes under "Translates at". At the boundary, the code translates: a value of one context's word becomes a value of the other's, in the higher context's `application`. One concept with two words, or one word for two concepts in one context, is held by a reader.

## No shared kernel

There is no shared crate of types that every context uses. Ids that cross a boundary are part of the published language of the context that owns them. A type that two contexts both define is a sign that one of them owns it and the other should read it.
