# Contexts

How kinegraph is cut into parts: six bounded contexts, what each is about, which may use which, and where a word changes its meaning from one to another. A context is a part of the engine with a language of its own; its page says what it owns. Most words are stated on the specification's other pages, and a context's page links to them.

## 1. The six

| Context | Grade | What it is about |
|---|---|---|
| [graphs](graphs.md) | core | what a workflow's document says, and whether it is right |
| [releases](releases.md) | supporting | what is live, and how it got there |
| [runs](runs.md) | core | what happens when a graph runs |
| [rehearsals](rehearsals.md) | supporting | what would happen |
| [intake](intake.md) | supporting | what arrives from outside, and what it starts |
| [access](access.md) | generic | who is asking, in which space, and whether they may |

A *core* context is where the engine's value lies, a *supporting* one serves the core, and a *generic* one is a problem every system has.

## 2. The map

A context may use the contexts below it, and never one above it or beside it. Contexts on one line are strangers: neither uses the other.

```
intake | rehearsals
runs
releases
graphs
access
```

`cargo xtask map` holds this block to `contexts` and `strangers` in [`crates/map.toml`](../../crates/map.toml): the order from the top, and which contexts share a line. What the rest of this page says of the map is prose, and a reader holds it.

- **releases sits below runs.** Starting a run by its workflow's name needs the live revision, and so does a call, which finds its callee's live revision when it fires.
- **So releases shows neither runs nor rehearsals.** A deployment's plan is shown with the results of its scenarios and the runs in flight, and the command line and the UI put that view together from each context's API.
- **intake learns what to listen for from releases.** A trigger is a node of a graph. intake reads the changes that releases makes live, and keeps one registration for each live trigger.
- **Two contexts build their model on another's.** runs on graphs, since running a graph is its whole work; and rehearsals on runs, since a rehearsal drives the same machine. Each uses the lower context as the map allows; the page says so because the dependence is more than a call.

## 3. Where a word changes its meaning

A boundary stands where a word changes its meaning. Each row is a word that more than one part of the engine could use, and what each says.

| Word | Where its meaning changes | What is said |
|---|---|---|
| run | the real execution; what a test pretends | a **run** is real; a test performs a **rehearsal** |
| event | what an outside system sends; what the machine takes; what changed in a run, as a reader is told it | an outside system's **event** comes in a **delivery**; the machine takes an **occurrence**; a reader that keeps up with a run is answered with an **update** |
| delivery | a message handed to a waiting node; something that arrives from outside | a node receives a **message**; intake records a **delivery** |
| provider | an outside system whose catalogue defines kinds; an identity provider; a model's vendor | a **provider** defines kinds; access says **identity provider** in full; a node that asks a model says **model** |
| connection | an account at an outside system; a link to a database | a node names a **connection**; a database is a **store** |
| node | a step written in a graph; where work happens; what differs between two revisions | a **node** is the written thing; work is a **firing**; a **change** names a node |
| version | of a kind; of a workflow's document; of the engine's rules | **version**, **revision**, **edition** |
| token | what moves through a graph; what a caller presents to prove who it is | runs says **token**; access says **credential** |
| failure | of a text, a test, a deployment, a delivery, an attempt | **finding**, **difference**, **refusal**, **rejected delivery**, **failed attempt** |
| answer | written by a test's author; given back by work; given by a person | **stand-in**, **result**, and the **answer** to an approval |
| call | a graph that runs another; a worker asked to work | a **call** runs another workflow; a worker takes a **job** |
| host | a program that someone runs; what carries out the machine's commands | a **host** is a program; what carries out commands is a **runner** |
| port | a node's named output; a trait that an adapter implements | both stay: the first is the engine's word, the second the code's. Port and process are the two words with two senses inside one context, since a layer of each context's code bears their names, `ports` and `processes`. A context's page says which it means where both stand |

Each context keeps its own sense of a word it shares, and its page says where the sense changes. That one concept has one word is held by a reader, and by perch once a context has its language rule.

"Law" is the specification's own word, and no context's: each context page lists the laws that it keeps.

## 4. What is no context

| Not a context | Where it belongs |
|---|---|
| workers | the far side of an attempt, so runs |
| history and timelines | the reading side of a run, so runs |
| approvals | a wait that a person ends: the request, the answer and its expiry are runs' words |
| the catalogue of kinds | part of what a graph may say, so graphs |
| packs and providers | what the engine runs, not a language of it: a pack is a row of its own, and a provider is code outside the server, whose kinds have manifests like any other kind's |

## Why

**Why a boundary where a word changes meaning.** Two parts that use one word in one sense are one model, however they are split; a split there makes each part say less and the two talk more. Where a word's sense changes, one model would have to hold two meanings under one name, and a reader cannot tell which. The alternative, a part for each folder of code or each team, was rejected: it makes boundaries that the language crosses.

**Why a word has one meaning inside a context, and not one across the specification.** Inside a context, a word for two concepts would make its one model hold two meanings under one name. Across contexts, a word that two of them need in their own senses, such as event or refusal, is the plain word in each, and one meaning for all would leave one context with the plain word and give each other context a stranger one for its own concept. Each context's page says where a word it shares changes meaning, under "Translates at", and §3 shows every change in one table, so a reader who crosses a boundary knows which words to read again. The alternative, one meaning for each word of the whole specification, was rejected for that cost.

**Why six, and not more.** Each of the five in §4 was weighed as a context and uses the words of one that exists. A context is earned by a language of its own, never made by splitting one.

**Why a strict order.** A context that may use only what is below it can be read, built and tested from the bottom up, and a cycle cannot arise. The alternative, contexts that call each other through events in both directions, was rejected: it hides the order instead of removing it.

**Why the map is data.** The order is said once, in `crates/map.toml`, and `cargo xtask map` holds the crates, the Python package, the TypeScript folders and this page to it. A second statement of it that nothing checks would drift.
