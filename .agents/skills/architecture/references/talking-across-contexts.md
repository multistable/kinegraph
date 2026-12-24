# Talking across contexts

How one context uses another, and what crosses between them. The map says which may use which; this says how.

## What a context may import of a lower one

A context may import any layer of a lower context but its `infrastructure`, which only a host imports. Held by the check `map`.

The published language is `formats`, one crate for each context, in the same order as the map: what another program reads is defined there. A type that stays inside its context is defined in its context.

## Calls go down; news goes up by being read

A lower context never calls a higher one: it imports nothing of it. When a higher context must learn what happened below, it reads it: intake reads the changes that releases makes live, and keeps its registrations from them. Releases does not tell intake.

When a lower context seems to need a higher one's answer, one of these holds:

- **The decision belongs to the higher context.** Move it there.
- **A view needs both.** A reader asks each context for its part and lays the answers side by side: a screen computes nothing from them, and the command line composes only where a leaf's row says so (contexts §2, command line §8). Neither context composes the other.
- **The answer is the lower context's own, and it needs one fact that a higher context keeps.** The lower context states the fact as a port of its own ([layers](layers.md): a forbidden import earns one). The higher context implements the port in its `infrastructure`, and a host hands the adapter down, as it hands any adapter. So access answers who is asking, and asks its port in which spaces something was deployed. The lower context still imports nothing of the higher one.
- **The map is wrong.** That is a change of the map, in a pull request of its own, never an exception added for one call.

## Two contexts that build on another's model

Two pairs are declared on the [contexts page](../../../../docs/spec/contexts.md): runs builds on graphs, since running a graph is its whole work, and rehearsals on runs, since a rehearsal drives the same machine. Each still reaches the lower one as the map allows. Any other pair that builds on another's model is a change of the map.

## Strangers

intake and rehearsals stand on one line of the map: neither uses the other. A rehearsal says what arrives itself; intake takes what arrives from outside. Held by the check `map`.

## A word on both sides

Where a word stands in two contexts, each keeps its own sense, and §3 of the [contexts page](../../../../docs/spec/contexts.md) gathers what the contexts' pages name under "Translates at", with other shared words met so far. At the boundary, the code translates: a value of one context's word becomes a value of the other's, in the higher context. Inside a context, a word that the context owns has one meaning; a word that it reads from another context, and a plain word, are not bound by this. An owned word keeps a second sense inside its context only where its rows in §3 say so, as the rows for port and for process do. One concept with two words, or a second sense of an owned word that §3 does not name, is held by a reader.

## No shared kernel

There is no shared crate of types that every context uses. Ids that cross a boundary are part of the published language of the context that owns them. A type that two contexts both define is a sign that one of them owns it and the other should read it. Held by a reader.
