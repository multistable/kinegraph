# Placement

How to decide where a piece of code goes, by examples. Each names the question that decides it. The skill's steps are row, context, layer; these show the cases where the answer is not plain.

## By the words it uses

| The code | The deciding word | Where |
|---|---|---|
| Checks that every edge of a document names a node that exists | node, edge, finding: graphs' | `contexts/graphs`, `domain` |
| Works out which nodes may fire from a run's state | firing, token, tag: runs' | `contexts/runs`, `domain` |
| Compares two revisions to show a plan | revision, plan, change: releases' | `contexts/releases`, `domain` |
| Checks a delivery's signature from an outside system | delivery, signature, sender: intake's | `contexts/intake`, `domain`; the key it needs comes through a port |
| Says whether a principal may deploy in a space | principal, permission, act, space: access' | `contexts/access`, `domain` |
| Evaluates an expression in a query language over a JSON value | none of kinegraph's | `mechanisms` |
| Embeds the web page's files in the program | none of kinegraph's | `utils` |
| The type that a run's record has when another program reads it | runs' words, published | `formats`, in runs' crate |

## When it uses two contexts

Code that needs words of two contexts goes in the higher of the two, which may use the lower:

- Starting a run of a workflow by its name needs the live revision (releases) and a run (runs). runs stands above releases, so the use case is runs', and it uses releases.
- A rehearsal drives the machine of runs with a held clock. rehearsals stands above runs, so the rehearsal is rehearsals', and it calls runs.

When the lower context seems to need the higher one, the design is upside down. Showing a deploy plan with the runs in flight needs runs, which stands above releases, so releases does not do it: the command line sends the results of a folder's scenarios as the deployment's evidence, and a reader asks runs for the runs in flight beside the plan (contexts §2).

## When no context fits

- **The word is a context's, and its page does not say it yet.** Add the word to the page in the same change; the page's owner reads it.
- **The concept is real, and no context's language holds it.** It may belong to a lower row: a mechanism, if it knows no word of kinegraph; plumbing, if it carries no policy.
- **None of these.** Stop, and say so in the change's description. A new context, or a word moved between two, is a change of the map, in a pull request of its own.

Never put code in a context for want of a better place, and never add a folder named for no context: the map refuses it.

## Where a helper goes

A helper that two places need stands in the lowest place that both may use. Two layers of one context share it in the lower layer; two contexts share it in the lower context, if its words are that context's, or else in a lower row. Two adapters of one port share it in the port's crate, or in a format's crate if its words are that format's, where it names nothing of a supplier's library, of its wrapper or of a table. A copy kept in each place drifts.

## The UI and the clients

The same question decides a folder of the UI or a module of a client: whose words does it show or call? A run's page may show a graph, since runs may use graphs; a graph's page never shows runs. A component that knows no context's words stands in the UI's own packages, which never import the app.
