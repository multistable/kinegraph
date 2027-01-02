# Versions

What carries a version, what each version promises, and how a server is replaced by a newer one while its runs are live.

Every promise on this page holds from the first release on. Before that release anything on these pages may change, and a build may refuse a file or a store that another build made.

## 1. What carries a version

| What | Where its version is written | Stated by |
|---|---|---|
| the API | in each address, as `/v1` | [API](api.md) §9 |
| the worker's calls, and the provider's | `protocol`, in each call | [worker](worker.md) §3, [providers](providers.md) §6 |
| a document | `kinegraph` | [document](document.md) §1 |
| a manifest | `manifest` | [manifest](manifest.md) §1 |
| a lock file | `lock` | manifest §5 |
| a project file | `project` | [project](project.md) §2 |
| a scenario | `scenario` | [scenario](scenario.md) §1 |
| a script | `script` | [agent](agent.md) §3 |
| a kind | in its name, as `shop.refund@1` | manifest §6 |
| the engine's rules, and a snapshot | the *edition*, in a run's state and in its record | [machine](machine.md) §1 |
| the store | the *store's version*, in the store | §3 |
| the line that the command line prints | `format_version` | [command line](cli.md) §3 |
| the program | its own, which `kinegraph describe` says | §4 |
| the skills that a build carries | `metadata.version`, in each skill's `SKILL.md` | [project](project.md) §6 |

Each is `1` today, apart from a kind's version, which is its author's; the program's, which is its skills' too; and the store's, which is its build's (§3).

Two things carry none. A revision is named by the digest of what was deployed ([deployments](deployments.md) §1). The file of [settings](settings.md) is read strictly, so a key that a build does not know is refused (§1 there).

## 2. What each promises

**What was right stays right.** Every version here promises that, and three pages say it of their own: the API changes by adding alone (API §9), a kind's version keeps what a document relies on (manifest §6), and a kind's types keep fitting ([types](types.md) §2.7). This section says it of the rest.

**A file that was right is read the same by every later build.** A document, a manifest, a lock file, a scenario, a script and a project file are files that an author keeps, and a revision keeps a document with its manifests as they were deployed (deployments §1). Each build that starts a run from a revision reads them again. So a file that a release took as right, each later build takes as right, with the same meaning, and a document and a manifest with the same digest (document §1, manifest §5). Under one version of a format, a build adds only what a file may leave out. An older build refuses a file that uses what was added, as a field that it does not take (document §7), and never reads past it. A format takes a new version where a file of the old one would otherwise be read differently, and a build goes on reading every version before its newest.

**The file of settings is read the same by every later build too:** a file that a release took as right, each later build takes as right, with the same meaning; a build adds only settings that a file may leave out, and an older build refuses a file that names one of them (settings §1).

**A protocol's version says what a call means.** A protocol takes a new version where a call would otherwise mean something else. Under one version, what crosses changes by adding alone: a member that either side may leave out; a word that a member of what a worker or a provider sends may take; and, in what a server writes, a word of a set that its page does not call closed (below). A worker or a provider reads past a member that it does not know in what a server writes, and a server refuses one that it does not take in what they send ([API](api.md) §1). A server speaks every version that a release before it spoke, and a worker or a provider speaks one. So a worker goes on working with each later server. One that is newer than its server may carry a version that the server does not speak, and is refused with `version_unspoken` and the versions that it does (API §4). What a worker is handed over a runner's own queues is no call and carries no `protocol` (worker §5), so it changes by adding alone.

**The command line's line changes as a protocol does:** under one version by adding alone, and its reader reads past what it does not know ([command line](cli.md) §3).

**A set of words in what a server or the program writes may gain a word.** Under the version of what writes it (§1), the API's, the line's or a protocol's, a reply, a line and an event may hold a word that an earlier build did not write, a *later word*, in any set that its page does not call closed. A reader takes such a word as a name and reads on: it never refuses the reply, the line or the event for it. A *later case* is a case that a later build adds to a union, under the same version of what writes it: of a tagged union ([types](types.md) §2.1), a case whose tag is a later word; of another, one that the union's page leaves to a later build. A reader takes of a later case what every case of the union holds, and reads on. Where a reader acts on a set's words, or waits on one, the set's page says what it does with a word that it does not know. A page that says how many words a set has, or that they are all there are, says so of its own build. A page calls a set closed only where a reader takes another set's unknown word by it, or where nothing beside the word tells a reader what to do and a wrong guess cannot be undone. A closed set gains no word under the version of what writes it. What a client, a worker or a provider sends is read as a file is: where a page states the words that a member takes, the build that receives it refuses a word that is none of them, as it refuses a member that it does not take ([API](api.md) §1). A text that a page holds to no list is no such word, as a result's `model.reply` is none (worker §3), and a failure, its error type and its details, is judged as the errors page says (errors §3.4, §4).

**An edition fixes what the machine answers, and how a state is written.** For a state and an occurrence, an edition gives one next state and one list of commands ([foundations](foundations.md), L1), and the [machine](machine.md) page states edition `1`. Where a build would answer otherwise for any state and occurrence, it does so under a new edition. That holds of a fault that is mended too: the runs that keep the old edition keep its fault. A run takes its edition at its first step, the newest that the build which takes that step carries, and keeps it to its end (machine §1). A build carries every edition from `1` on. So a run goes on under each later build, however long it waits, and what it recorded gives its state again (L2).

**The store's version** is the next section's.

## 3. The store's version

**The store has one version,** a whole number that is kept in the store. It says how everything in the store is written: each context's tables, and what is in them.

**`kinegraph migrate` moves a store forward.** It reads the settings as a start does (settings §1), and reaches the store that they name. Where there is no store, it makes one at its build's version: the file of a `sqlite` store, or, for a `postgres` store, the schema where the database has none of that name, and the tables in it. Where the store is older, it moves it to its build's version, through each version between. Each of those moves is made whole or not at all. So a `migrate` that is stopped leaves a store at a version and the next one goes on from it, and two that run at once move the store once. A move that is begun and not made leaves the store at the version before it. Where the cause is one that the row of `not_moved` names, `migrate`, or a server in development that does what it would, is refused as `store_refused`, with `not_moved` as its `why`; a move that fails for another cause is answered as that cause is at any stage (command line §5). Where the store is at its build's version, it does nothing. It never moves a store back, and it refuses one that is newer than its build. It refuses a `memory` store too, which no other invocation reaches. It says the version that it found and the version that it left.

**A server reads the store's version as it starts,** and not again:

| The store | A server in production | A server in development |
|---|---|---|
| is at the server's version | serves | serves |
| is at the next version | serves | serves |
| is older, or is not there | refuses to start | does what `migrate` would, and serves |
| is newer than the next | refuses to start | refuses to start |

A refusal says the store's version, the server's, and what to do: `kinegraph migrate`, or a newer build. It is the store's refusal and not the settings': `config check`, which reaches no store, does not make it (settings §1). A `memory` store is made anew at each start, and has no version to read.

**Two builds serve one store side by side.** A build serves a store at its own version and at the next. What a build of the next version writes there, it reads; what it writes, that build reads; and the same holds of what the two send each other through a runner ([Temporal runner](temporal.md) §7). So a store may be moved while servers of the version before still run, which is how a server is replaced while its runs are live (§5).

No build serves a store that is two versions past its own, and a server that is running does not find out that its store was moved. So it is for whoever runs the servers to move a store no further than one version past the oldest build that still runs.

## 4. The program, and its build

**A release has one version.** The program, its image, its chart and its packages carry it. `kinegraph describe` says the program's version, the store's version that it is at, and the editions that it carries ([command line](cli.md) §7).

**A build is one building of the server's code.** A runner that tells builds apart is told the build as a text: the Temporal runner tells it to Temporal (Temporal runner §7). The settings give that text (settings §2), and where they give none it is the program's version. A build that is no release shares its version with others, so whoever runs one gives it a text of its own, such as its commit.

## 5. Replacing a server

A server is replaced in this order: the store, then the servers, then the workers and the clients. A worker and a client may be older than their server and not newer (§2, API §9).

**Under the local runner one server serves.** It is stopped, the store is moved with the new build's `migrate`, and the new build is started. It goes on as a server does after any stop: from each live run's last snapshot and the occurrences after it, under the run's own edition (L2, [local runner](local.md) §6). While no server runs, nothing is answered, and a start that is sent again with its key counts once ([starts](starts.md) §3).

**Under the Temporal runner the old build and the new serve side by side:**

1. The store is moved with the new build's `migrate`. The old build's servers go on serving it (§3).
2. Servers of the new build are started beside the old ones, and the new build is made current (Temporal runner §7). From then on each run's first execution, and each next one, begins on the new build.
3. The old build's servers stay for as long as an execution that began on the old build lives. An execution lasts a day and then continues as new once it has drained (Temporal runner §7). So that is a day, and as much longer as the open jobs of its last executions take.
4. The old build's servers are stopped.

While both serve, either may answer a request (§3). The store is not moved again until the old build's servers are stopped.

**There is no way back.** `migrate` moves no store back. A run that began under the new build may keep an edition that the old one does not carry, and a deployment that the new build took may hold a file that the old one refuses. A fault of a new build is mended by a newer one.

## 6. Laws

Each law names what holds it, as [foundations](foundations.md) §4 says a cell does.

| # | Law | Held by |
|---|---|---|
| U1 | **What was right stays right.** Each build takes every file that a release took as right, with the same meaning, and a document and a manifest with the same digest, and moves every store that a release made to its own version with nothing lost | the versions' suite, which keeps files of each format and a store with live runs from each release, and gives them to the build |
| U2 | **An edition answers as it did.** For each state and occurrence that a release answered under an edition, the build answers the same under that edition | the answers that each release recorded, which the build gives again |
| U3 | **Side by side, nothing is lost.** With the release before and the build serving one store in the order of §5, and runs live throughout, every run that was live goes on to its end, and each attempt is started once | the versions' suite, on a `sqlite` store under the local runner, and on a `postgres` store with a Temporal server |

## 7. Words

| Word | Meaning |
|---|---|
| **release** | a version of kinegraph that is given out: its program, its image, its chart and its packages |
| **build** | one building of the server's code, and the text that names it |
| **store's version** | the whole number, kept in the store, that says how the store is written |
| **side by side**, of two builds | serving one store at once |
| **replace**, of a server | to put a newer build in its stead |
| **later word** | a word that a later build adds, under the same version of what writes it, to a set that its page does not call closed (§2) |
| **later case** | a case that a later build adds, under the same version of what writes it, to a union, of which a reader takes what every case holds (§2) |

Never said, with what is said instead:

| Not said | Said |
|---|---|
| version, alone | whose it is: the API's, a format's, a protocol's, a kind's, the store's or the program's. The engine's rules have an *edition*, and a workflow has *revisions* |
| migration | a move of the store. `migrate` is the leaf's name ([command line](cli.md) §8) |
| upgrade, downgrade, rollback | a server is replaced, and there is no way back |
| schema version | the store's version. A *schema* states a type, and it is also the part of a Postgres database that holds the store's tables |

## Why

**Why the promises start at the first release.** Until then the pages themselves change. A promise to go on reading what an unfinished build wrote would keep its mistakes.

**Why a file that was right stays right.** A revision is read again by every build that starts a run from it. If a later build could refuse it, a deployment that was made would stop being one, and nobody would have deployed anything.

**Why a mended fault is a new edition.** A run goes on from what it recorded, and what it recorded was answered by the rules as they were. Rules that answered otherwise the second time would give a state that the run never had.

**Why no edition is dropped.** A run waits for as long as what it waits for is open (foundations §2.6), so no day comes after which an edition is surely unused. An edition that is kept is code that no longer changes.

**Why the store has one version.** Whoever runs a server moves one store and reads one number. A version for each context would make them hold a table of numbers, and would let two contexts be at versions that no build was tried with.

**Why a server in production moves no store.** Several servers start at once, and a store that is moved cannot be moved back. So the move is one invocation of `migrate`, which whoever runs the servers makes once, and a start changes nothing that a stop does not undo. In development one person starts one server, and a start with nothing must work (settings §5).

**Why a build serves the store of the next version.** A server with live runs is replaced while it serves, so for a while two builds serve one store. If the old build could not read what the new one writes, the runs that it still carries would stop with it.

**Why there is no way back.** A way back would have to undo what the new build wrote: runs under a newer edition, and files with newer members. Each would need a rule of its own, and none would be tried as often as the way forward.
