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
- **So releases shows neither runs nor rehearsals.** A deployment's plan is shown with the results of its scenarios and the runs in flight. The command line puts the results together: where it is given a folder, it rehearses the folder's scenarios before it asks `plan` or `deploy`, unless `releases deploy` is given the evidence with `--evidence` ([command line](cli.md) §8), and sends the results as the deployment's evidence, which releases keeps and does not read. The runs in flight are runs' to give: a reader asks runs' `find` for them beside the plan. A screen lays out the replies of calls, side by side, and computes no status, no count and no difference of its own.
- **intake learns what to listen for from releases.** A trigger is a node of a graph. intake reads the changes that releases makes live, and keeps one registration for each live trigger.
- **Two contexts build their model on another's.** runs on graphs, since running a graph is its whole work; and rehearsals on runs, since a rehearsal drives the same machine. Each uses the lower context as the map allows; the page says so because the dependence is more than a call.

## 3. Where a word changes its meaning

A boundary stands where a word changes its meaning. Inside a context, a word that the context owns has one meaning; a word that it reads from another context, and a plain word, are not bound by this. An owned word keeps a second sense inside its context only where its rows here say so, as the rows for port and for process do.

Each word whose change of meaning a context's page states under "Translates at" has its rows here, one for each sense that the page names. The other rows are shared words met so far, and a word joins when a context's page names it under "Translates at". The table is no list of every word that two parts use. Each row is one meaning of a word in one part, or the word that the part says where another might use the shared one.

| Word | Part | What it means there |
|---|---|---|
| agent | the program, on the [agent](agent.md) page | a process whose work is a model's: the kind `agent`, and a node of it |
| agent | the repository, in [`AGENTS.md`](../../AGENTS.md), and the [command line](cli.md), [API](api.md), [document](document.md) and [types](types.md) pages | the plain sense: a program that a model drives, such as one that reads the program's line or a server's problem, or one that works in this repository |
| answer | runs | what a person gives an approval or a held firing |
| answer | runs | not said of what an attempt's work gives back: its **result** |
| answer | rehearsals | the plain sense: what a stand-in gives in place of a node's work: how an attempt ends, or what a process or a called run emits ([scenario](scenario.md) §2). A message and the answer to an approval or a held firing are arrivals (scenario §3) |
| answer | the program, on the [API](api.md) and [command line](cli.md) pages | not said of what a server gives back: its **reply** |
| answers | the program, on the [command line](cli.md) page | `answers`, the name of a field of a refusal: who can clear it, `caller` or `server` (§2 there). Never what a person gives, which is runs' **answer** |
| arrival | runs | whatever reaches a run with an id of its sender's making: a message or an emission |
| arrival | rehearsals | what a scenario has reach the run at a stated time: a message, a person's answer or a request to stop |
| asked | runs | **asked**, of a job or an approval: one that a turn of a process asked for |
| asked | runs | the record's field `asked`: what an approval asks a person, its title and its context, and a question's `answer_schema`, of an approval node's approval and of an asked approval alike. Both senses stay inside runs, since the record and `find` name the field so. A page of runs says which it means where both stand |
| call | graphs | a node that runs another workflow, and emits what that run emits and how it ended |
| call | runs | not said of a worker: a worker takes a **job**, and is never said to be called |
| call | the program, on the [API](api.md) page | a named request to one context. A worker makes three |
| change | releases | one difference that a deployment makes, or that a plan shows it would: a workflow added, retired or changed, with what differs in it. Never a change to a running run |
| change | the repository, in [`AGENTS.md`](../../AGENTS.md) | what a pull request makes to the tree, which `cargo xtask verify` judges and a reader reads |
| check | graphs | what turns a document into a checked graph, or refuses it, and what refuses a manifest or a lock file, each with findings, and gives the findings of a scenario's file that it cannot parse |
| check | access, on the [principals](principals.md) page | one of the things that a server verifies of a credential, each by its name: those of a signed credential, and `listed` |
| check | the tools, in [`tools/AGENTS.md`](../../tools/AGENTS.md) | a command that a change to a member owes: a section of `members.toml` |
| check | the program, on the [command line](cli.md) page | **check, of `doctor`**: one thing that `doctor` looks at, by its `id` (command line §8) |
| code | the program, on the [command line](cli.md) page | a refusal's kind: one of seven, which sets the exit class |
| code | the program, on the [API](api.md) page | how a problem writes a reason's class: which of six kinds the reason is |
| command | runs | something the machine asks a runner to do |
| command | the program, on the [command line](cli.md) page | not said of one thing that the program does: a **leaf**. `command` is the name of the line's field that holds an invocation |
| configuration | graphs | what a node gives its kind, under `with` |
| configuration | the program, on the [settings](settings.md) page | not said of a server: its **settings** |
| connection | access | the name of an account at an outside system, which a node names |
| connection | the program, on the [settings](settings.md) page | not said of where a server keeps what it keeps: its **store** |
| delivery | intake | one arrival from outside that a registration is found for and whose sender is proven. It holds an event, unless what was sent cannot be read as one |
| delivery | runs | not said of what a node receives: a **message** |
| delivery | rehearsals | not said of what a scenario sends: an **arrival** |
| duplicate | runs | an arrival whose id was taken before |
| duplicate | runs | the verdict of a start whose key names a run |
| duplicate | intake | a delivery whose key names a run that an earlier start made |
| event | graphs | **event, of a trigger**: what is delivered to a trigger, and starts a run. graphs says what type it has, and intake delivers it |
| event | runs | **event, of a process**: what one turn takes (machine §5.4) |
| event | runs | not said of what the machine takes: an **occurrence** |
| event | the program, on the [API](api.md) page | not said of what a reader that keeps up with a run is told, as in "event stream": what is said instead is the API page's (§11) |
| event | the program, on the [command line](cli.md) page | **event, of a leaf that stays**: one JSON object that such a leaf writes, on a line of its own (command line §1) |
| failure | runs | the value that an attempt settles with where its work did not succeed: an error, and whether another attempt could help. The attempt is a **failed attempt** |
| failure | graphs | not said of a document that is not right: the check reports **findings** |
| failure | releases | not said of a deployment that is not made: a **refusal** |
| failure | rehearsals | not said of a scenario: a rehearsal reports a **difference**, never a failed run |
| failure | intake | not said of a delivery that intake takes no further: a **rejected delivery** |
| finding | graphs | what the check reports of a document, a manifest or a lock file that it refuses, or of a scenario's file that it cannot parse: where, and what is wrong, in the form that the [types](types.md) page states (§3) |
| finding | the repository, in [`AGENTS.md`](../../AGENTS.md) | the report of one fault in the tree, which `verify` makes, and so does a reader |
| held | runs | of a firing whose job ran out of attempts, and which waits for a person: a **held firing** |
| held | the program, on the [API](api.md) page | of a request or a stream that a server keeps open, which the setting `held` bounds (§6) |
| held | rehearsals | of a rehearsal's time, which no clock moves: the **held clock** |
| host | runs | a program that someone runs |
| host | runs | not said of what carries out the machine's commands: a **runner** |
| job | runs | a firing's work, one turn of a process, work of a kind that a process asked for, or a provider's upkeep, as a worker is asked to do it; or the work of a mounted process |
| job | GitHub Actions, as [`tools/AGENTS.md`](../../tools/AGENTS.md) names it | a job of a workflow of `.github/workflows/`. CI runs one for each member |
| key | runs | the name that a command or a start carries, so that carrying it out twice counts once |
| key | intake | **key, of a subscription**: the name of one subscription, made from its space, kind, connection and configuration, so that upkeep that asks for it twice keeps one |
| key | graphs | a name in a JSON object, which a path reads |
| key | access | an identity provider's key, which signs a credential |
| label | graphs | a node's `label`: a short name for people (document §2) |
| label | runs | **a run's label**, said whole where both stand: a name with a text, which a run carries and by which runs are found (starts §1) |
| label | releases | **a deployment's label**, said whole where both stand: a name with a text, in the form of a run's, which a deployment carries for a reader (deployments §2) |
| layer | the workspace, in [`crates/AGENTS.md`](../../crates/AGENTS.md) | one of a context's six folders, from `api` down to `domain` |
| layer | the program, on the [settings](settings.md) page | one of the five places that a setting's value comes from |
| live | releases | of a revision: the one that a new run of its workflow starts from |
| live | runs | of a run: one that has not ended |
| lock file | graphs | the file in which a project keeps the manifests of its kinds, which a deployment reads |
| lock file | the tools, in [`tools/AGENTS.md`](../../tools/AGENTS.md) | the file that locks a member's dependencies: it is committed, and the checks run with `--locked` |
| map | graphs | a node that emits one token for each item of a list |
| map | the workspace, in [`crates/AGENTS.md`](../../crates/AGENTS.md) | `crates/map.toml`: the rows, the contexts and the layers, and what may import what, which the check `map` holds |
| namespace | graphs | the part of a kind's name before its first dot, which says whose kind it is |
| namespace | runs, on the [Temporal runner](temporal.md) page | not said alone of Temporal's: **Temporal namespace**, said whole, is the part of a Temporal server that a kinegraph server works in |
| node | graphs | a step written in a graph: always the written thing |
| node | runs | not said of the work at a node: a **firing** |
| node | releases | not said of what differs between two revisions: a **change**, which names each node that differs |
| pass | runs | a value passes a schema when every keyword of the schema is true of it |
| pass | rehearsals | **pass, of a scenario**: its rehearsal stopped as `ended` or as `waiting`, and found no difference |
| pass | the tools, in [`tools/AGENTS.md`](../../tools/AGENTS.md) | what a check comes to when it judged and found no fault. A failed tool is neither a pass nor a finding |
| port | graphs | a named output of a node: the engine's word |
| port | the code's layers, in the [architecture](../../.agents/skills/architecture/SKILL.md) skill | a trait that the layers above call, and that something outside implements, an adapter of `infrastructure` or a runner of `processes`: the code's word. Both senses stay inside a context, since a layer of each context's code is named `ports`. A context's page says which it means where both stand |
| process | graphs | a node that stays open while its work waits for events, such as a message of its own or a timer |
| process | the code's layers, in the [architecture](../../.agents/skills/architecture/SKILL.md) skill | the layer `processes`: long coordination that keeps state across events. Both senses stay inside a context, since a layer of each context's code is named `processes` |
| program | runs | a program that someone runs: a host or a worker |
| program | runs, on the [Temporal runner](temporal.md) page | **a program of Temporal's**, always said so: what Temporal calls a workflow |
| provider | graphs | code whose kinds an outside system's catalogue defines, which serves that system and runs outside the server |
| provider | access | not said alone: an **identity provider**, said in full, is an outside system that says who a principal is |
| provider | the program, on the [pack](pack.md) page | not said of a model's vendor: **the model's service** |
| record | runs | what a reader is shown of a run |
| record | a read of a change, in [`REVIEW.md`](../../REVIEW.md) | the one line that a read leaves as a comment on the pull request, the newest of which `land` reads |
| refusal | releases | a deployment that is not made, with why |
| refusal | runs | the plain sense: the machine refuses an emission by the first refusal of law 5 that applies, and a message by its verdict, which is never raised, and which the record keeps unless the run has ended (foundations §2.5) |
| refusal | graphs | the plain sense: the check refuses a document, a manifest or a lock file, with findings |
| refusal | intake | not said of a delivery that intake takes no further: a **rejected delivery** |
| refusal | the program, on the [API](api.md) page | a request that is not done, whose body is a **problem** |
| refusal | the program, on the [command line](cli.md) page | a line whose `ok` is `false`: the program did not do what was asked, or judged a no |
| release | releases | the context's name alone: what is live, and how it got there. What makes a revision live is a **deployment** |
| release | the program, on the [versions](versions.md) page | a version of kinegraph that is given out: its program, its image, its chart and its packages |
| result | runs | what an attempt's work gave back |
| result | graphs, on the [types](types.md) page | the plain word: what an expression gives |
| result | the program, on the [command line](cli.md) page | `result`, the name of a field of the line and of a description, never what an attempt's work gave back |
| rule | graphs, on the [types](types.md) page | **rule, of a finding**: the name of what the check found, one of a list that is generated for every client |
| rule | the tools, in [`tools/AGENTS.md`](../../tools/AGENTS.md) | a norm that code is held to, which a tool or a reader holds |
| rule | every page, where it stands alone | the plain sense: what a page says must hold, as in "the rules of §2.2" |
| run | runs | one real execution of a workflow |
| run | rehearsals | the run that a rehearsal pretends, on the same machine: said alone on the [scenario](scenario.md) page, and **rehearsed run** where it is told from a real one |
| run | runs, on the [Temporal runner](temporal.md) page | not said of Temporal's run: an **execution**, one stretch of a program of Temporal's |
| run | GitHub Actions, as [`tools/AGENTS.md`](../../tools/AGENTS.md) names it | a run of CI, green only when every job succeeded |
| run | the tools, in [`tools/AGENTS.md`](../../tools/AGENTS.md) | one running of one command of the tool, such as `cargo xtask verify` |
| script | the program, on the [agent](agent.md) page | a file of replies that stand where a model's service is, on a server in `development` |
| script | the [command line](cli.md), [principals](principals.md) and [security](security.md) pages | the plain sense: a program that someone wrote to run other programs, or one that a page runs in a browser |
| session | access | what a person has after signing in ([principals](principals.md) §2.2) |
| session | the program, on the [command line](cli.md) page | **session, of a caller**: the invocations that one `KINEGRAPH_SESSION` names |
| step | runs | **step**, of the machine: one call of the machine, with one occurrence taken in and everything that it makes ready fired |
| step | runs | a step of a start's judging: one of the five by whose order a start is settled (starts §2), named in a refusal's `step`. Both senses stay inside runs, since the API's `start_refused` names the member so. A page of runs says which it means where both stand |
| token | runs | what the machine took in on a port |
| token | runs | of a model: what a model's service counts of what the model was given and of what it gave back, in a turn's `model` and a firing's `turn_totals` (worker §3, record §2.2). Both senses stay inside runs, since a result and the record name the members `input_tokens` and `output_tokens`. A page of runs says which it means where both stand |
| token | the program, on the [agent](agent.md) page | of a model, as runs says it: what a turn's `input_tokens` and `output_tokens` count, and what a bound on tokens bounds |
| token | access | not said of what a caller presents: a **credential** |
| token | the program, on the [pack](pack.md) page | **token, of a bearer**: what `bearer` holds, the read of a secret whose value a request carries after the word `Bearer`, as HTTP names it (pack §5) |
| tool | the program, on the [agent](agent.md) page | a kind that an agent's node names, so that its model may ask for work of that kind |
| tool | the tools, in [`tools/AGENTS.md`](../../tools/AGENTS.md) | a program that judges the repository: the tool behind `cargo xtask`, and each pinned tool |
| tool | the [API](api.md), [bounds](bounds.md), [security](security.md), [scenario](scenario.md) and [Temporal runner](temporal.md) pages | the plain sense: a program that someone uses for a task, such as one that reads a problem, one that finds a file, or one of Temporal's own |
| type | graphs | what a value may be |
| type | graphs | said whole, **error type**: the fixed name of a way of failing. Both senses stay inside graphs, since a type alone is never an error's |
| verdict | runs | what was decided about something that arrived: a message, a start, or a worker's `beat` or `settle` |
| verdict | intake | a delivery's verdict: a start's, `started` or `duplicate`, or `rejected` |
| verdict | the tools, in [`tools/AGENTS.md`](../../tools/AGENTS.md) | what `ci-ok` says of a whole run of CI |
| verdict | a read of a change, in [`REVIEW.md`](../../REVIEW.md) | what each finding gets: fixed, declined with its reason, or deferred with where it went |
| version | graphs | **version, of a kind**: what follows `@` in a kind's name |
| version | releases | not said of a workflow: a workflow has **revisions** |
| version | runs | not said of the engine's rules: they have an **edition** |
| version | the program, on the [versions](versions.md) page | never said alone: whose version it is, as versions §7 says |
| wait | graphs, on the [kinds](kinds.md) page | `wait`, a kind of node: a timer, which settles once |
| wait | runs | the plain sense alone: runs owns no other word "wait" |
| window | runs | how long a wait for a person lasts: an approval's, which the [kinds](kinds.md) page states, or a held firing's, which `hold_seconds` states ([document](document.md) §2) |
| window | the program, on the [agent](agent.md) page | **window, of an agent**: the time that `window_seconds` states, counted from when the agent's first turn settles. The turn that takes its end closes the firing |
| workflow | releases | what a document states, kept under a name in a space, with at most one of its revisions live at a time |
| workflow | runs, on the [Temporal runner](temporal.md) page | not said of Temporal's workflow: **a program of Temporal's** |
| workflow | GitHub Actions, as [`tools/AGENTS.md`](../../tools/AGENTS.md) names it | a file of `.github/workflows/` |

Temporal's own words are listed in §12 of the [Temporal runner](temporal.md) page, with how each is said; among them are Temporal namespace and worker deployment, each said whole, and update, history, queue and worker.

Each context keeps its own sense of a word it shares. That one concept has one word is held by a reader, and by perch once a context has its language rule.

"Law" is the specification's own word, and no context's: each context page lists the laws that it keeps. The program's own words, and its own senses of call and refusal (the rows above), are stated in the Words sections of its pages: the [API](api.md), [command line](cli.md), [project](project.md), [settings](settings.md), [versions](versions.md), [bounds](bounds.md), [security](security.md), [pack](pack.md), [agent](agent.md) and [converting](converting.md) pages.

Each page that keeps a table headed `| Not said | Said |` is a context's own page, one of the program's pages named above, or a page that a context's page names under "Never says". That is held by the check `words`.

## 4. What is no context

| Not a context | Where it belongs |
|---|---|
| workers | the far side of an attempt, so runs |
| a run's record, read by its instants | the reading side of a run, so runs |
| approvals | a wait that a person ends: the request, the answer and its expiry are runs' words |
| the catalogue of kinds | part of what a graph may say, so graphs |
| packs and providers | what the engine runs, not a language of it: a pack is a row of its own, and a provider is code outside the server, whose kinds have manifests, as every kind that is not kinegraph's own has |
| the command line | a row of the workspace ([`crates/AGENTS.md`](../../crates/AGENTS.md)): its leaves adapt an invocation to a call or to a context's own code, and compose calls where a leaf says so; it owns no word of a context |

## Why

**Why a boundary where a word changes meaning.** Two parts that use one word in one sense are one model, however they are split; a split there makes each part say less and the two talk more. Where a word's sense changes, one model would have to hold two meanings under one name, and a reader cannot tell which. The alternative, a part for each folder of code or each team, was rejected: it makes boundaries that the language crosses.

**Why a word that a context owns has one meaning inside it, and not one across the specification.** Inside a context, a word for two concepts would make its one model hold two meanings under one name. Across contexts, a word that two of them need in their own senses, such as event or arrival, is the natural word in each, and one meaning for all would leave one context with the natural word and give each other context a stranger one for its own concept. §3 gathers in one table what the contexts' pages name under "Translates at", with other shared words met so far, so that a reader who crosses a boundary finds them in one place. The alternative, one meaning for each word of the whole specification, was rejected for that cost.

**Why six, and not more.** Each of the first five in §4 was weighed as a context and uses the words of one that exists. A context is earned by a language of its own, never made by splitting one.

**Why a strict order.** A context that may use only what is below it can be read, built and tested from the bottom up, and a cycle cannot arise. The alternative, contexts that call each other through events in both directions, was rejected: it hides the order instead of removing it.

**Why the map is data.** The order is said once, in `crates/map.toml`, and `cargo xtask map` holds the crates, the Python package, the TypeScript folders and this page to it. A second statement of it that nothing checks would drift.
