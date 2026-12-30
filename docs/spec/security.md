# Security

What guards a server and where each guard is stated, how a server is reached, where a run's content lies, what the program says of itself in its log, and a server in its metrics, and what a server leaves to whoever runs it.

Most of what guards a server is stated on the page of what is guarded, and §1 says where. This page states what no other page owns: how a server is reached (§2), where a run's content lies and what is never kept (§3), what a log line holds (§4), the server's metrics (§5), and copies of the store (§6).

## 1. Where each guard is stated

| What is guarded | By | Stated by |
|---|---|---|
| who may ask | a credential, judged at every request, a role in a space, and a permission. A stream closes when its credential would be refused as expired | [principals](principals.md) §2, §3, §4, [API](api.md) §6 and H5 |
| one space from another | a request for a space that is not its principal's is answered as it would be were the space empty | principals §4, [API](api.md) §3 |
| a person's session | a cookie that no script reads and that is sent over TLS alone, and the origin rule | principals §2.2, API §3 |
| the door | the sender is proven before the body is read, and a signed request has an age | [starts](starts.md) §4.2, §4.3 |
| what a server is told as it starts | no setting holds a secret, and a start refuses settings that would open the server | [settings](settings.md) §4 and C2, principals §6 |
| a secret's value | the machine holds its name alone. The value is read from a file where the work is done, in the folder of the work's space, and withheld from what comes back. A worker is trusted by every space whose jobs it takes | [foundations](foundations.md) L17, [worker](worker.md) §2 |
| what a worker is shown | what its jobs hold, and nothing else | principals §3, worker §2 |
| where a kind of kinegraph's own sends a request | to public addresses alone | [pack](pack.md) §2 |
| who did what | each act that changed something is kept | principals §5 |
| what a refusal tells | a violation never carries the value, and a request with no good credential learns nothing of any space but, at the door, whether a slug is live, which methods its trigger takes, and, by the step of its proof that fails, how its trigger proves a sender | [types](types.md) §2.5, API §3, starts §4.2, §4.3 |
| how long a run's content is kept | a time for each space, and a delete | [record](record.md) §5 |

## 2. How a server is reached

**A server speaks plain HTTP where it listens.** TLS ends in front of it, at what whoever runs the server puts there. A credential that is sent in the clear can be read on its way, so a server in production is reached over TLS alone. Nothing in the server sees whether it is. The one thing that a start refuses is an identity provider for people where the server's own address is not `https`, a server in development on its own machine apart (principals §6).

**A server believes nothing that stands in front of it.** It reads no header that was added to a request on its way: not who sent it, and not which scheme was spoken. Who asks is the credential's to say (principals §2), and where the server is reached is the settings' (`address`, API §3).

**What a server reaches, it verifies.** It verifies the database by its certificate and its name, and a server in production refuses settings that turn that off (settings §2, §4). It verifies Temporal likewise, where the settings have it speak TLS to Temporal. It reads an identity provider's keys at an `https` address or on its own machine (principals §6).

## 3. Where a run's content lies

A run's *content* is its input, its payloads, the configurations of its firings and of the jobs that its processes asked for, the state that its processes keep, its messages, its output, what its approvals asked and what was answered, the message and the details of each error, and what its starter chose for it: its key and its labels. It lies in three places:

| Where | What lies there | Until |
|---|---|---|
| the store | the record, in which every payload is whole (record §4); the start, but for its `started`, which the next row holds; and its key, in each delivery that started or found it (starts §4.3) | the record's time is up, or the record is deleted (record §5) |
| the store, while the run is live | what the run's runner keeps of it there to go on from: its last snapshot; under the Temporal runner also the pieces of one that is being written and the start's `started` ([Temporal runner](temporal.md) §1, §8); and under the local runner its occurrences since, the `started` among them until a snapshot passes it ([local runner](local.md) §1, §5) | the run has ended |
| Temporal, under the Temporal runner | every occurrence, and what each job was given and gave back, in the histories of the run's programs ([Temporal runner](temporal.md) §1) | the run has ended, and then the time is up for which the Temporal namespace keeps a program that has ended. Whoever runs the Temporal namespace sets that time |
| a worker | what its jobs hold, while it does them | the worker is done with them. What it writes down of them is its author's matter |

**When a record is removed, the store keeps none of the run's content** (record §5), whether its time was up or it was deleted.

**The body of a rejected delivery is content of no run.** intake keeps it so that what the sender got wrong can be seen, and keeps it for the time that its space's records are kept (starts §4.3).

**The engine encrypts nothing that it keeps.** Whoever runs the store encrypts it where it lies, with the store's own means, and the same holds of what Temporal keeps: the runner hands Temporal each payload as it is.

**A delete removes what the store keeps, and not what Temporal keeps.** Under the Temporal runner, Temporal still keeps what it kept, until its own time for the run's programs is up. Whoever must be able to say that a run's data is gone sets that time to suit.

**What is never kept, anywhere:**

- a secret's value (L17). What must not lie in the clear is read as a secret ([document](document.md) §4), and is then in no state, no record and nothing that Temporal keeps of a program (Temporal runner §7). A secret that a node's item for a kind reads is handed to the job of that kind that its process asks for, and to no turn of the process ([worker](worker.md) §2);
- a password: kinegraph has none (principals §2.2);
- a credential as it is presented. A listed credential is known by its SHA-256 (principals §2.3), a signed one is judged and dropped, and a session is the browser's cookie, of which a server keeps none (principals §2.2).

## 4. What a log line holds

The program writes its log on its standard error, one JSON object a line, whichever leaf runs: a server's log is `serve`'s ([command line](cli.md) §1). A line holds three members, in this order: `at`, the instant, written as the engine writes one (types §2.6); `level`; and `text`, what happened, in which the names that the line holds stand. Its texts are escaped as those of the command line's line are (command line §10). The log holds the program's own lines alone: what a library that the program uses would write of itself is not written.

**A log line holds names, and never content.** It may hold:

- the instant, a level, which is `error`, `warn`, `info` or `debug` ([command line](cli.md) §1), and what happened, as a text that holds no content;
- names that the engine made, that a document's author wrote, or that the settings trust: a space, a workflow, a trigger's slug, a revision's digest, a run's id, a node's id, a port, a kind, a deployment's number, and a principal's name, which an identity provider that the settings trust gave, or the settings themselves. A name is written once the server has found what it names. Until then, what a request names is its sender's text, and a request that is refused before then is written without it: a space in which its principal has no role (API §3), a space and a slug at the door that no live trigger has (starts §4.3), and anything else that it names and that is not in the space;
- the route that a request named. Of a call that is its context and the call's name (API §1). Of any other route it is the method and the address as the API page writes them (API §2, §7.4, §7.5), with each part in braces left as it is written there. The door is written by its address alone, whatever method its trigger takes. A request whose address names no route is written with none;
- a key of the machine's or a tag (machine §4), written as its SHA-256 in lower-case hexadecimal, as an id that is given to Temporal is written (Temporal runner §4). Either may hold an id that came from outside the run, so neither is written as it is;
- a status, a reason (API §4), the rule of a finding (types §3), and an error type where [errors](errors.md) §3 names it or the [pack](pack.md) or [agent](agent.md) page states it. Any other error type came from outside the engine, for a kind that is not kinegraph's own or for an upkeep: a log does not hold it, and the record shows a firing's;
- a count, a size and a duration;
- the path of a file that the invocation names or reads, as it was given or as the system resolves it, and a place in such a file: a pointer, or a line and a column, with the path that an expression at that place reads, as its author wrote it;
- the kind of an error that the system gave, as a word, and never the system's own text.

It never holds:

- a run's content (§3): the key and the labels of its start among it, which its starter chose and which may name a person;
- the body of a request or of a reply, and the value of a header;
- the text of an expression, or what one gave;
- the name and the build that a worker gave of itself (worker §3). The record shows both to those who may read the run;
- a credential, or a secret's value.

The same holds of a span of a trace (worker §2) and of a metric (§5): each holds what a log line may hold, and nothing else. This is said of what kinegraph writes. A Rust worker that serves Temporal runs Temporal's own library in its process, and that library gives its spans a failure's message and its type, and a result's bytes; they are written only where the worker's program installs a subscriber that takes them.

A worker's log is its author's. The library of a worker writes to it the run, the node and the tag that a job names (worker §2), the tag as its SHA-256, and nothing else of the job.

## 5. Metrics

**`GET /metrics` answers the server's metrics,** in the text format that Prometheus reads. It asks a credential that is for every space, with a role that holds `read` (principals §3): the metrics speak of every space. Any other credential is `forbidden` (API §4), with the permission `read`, and with the role where the credential is for every space: a credential for some spaces is told no role.

The metrics count what the server did and what it holds: requests by route and status, runs by status, jobs that wait and that are open, and how long each took. Each name opens with `kinegraph_`. A label holds one of the names that a log line may hold (§4), and neither a run's id, nor a key, nor a principal's name: the values that a label takes are few.

Where several servers serve, each answers for itself. A metric's name is no part of what a version promises ([versions](versions.md) §2): a release may change one.

## 6. Copies of the store

**The engine makes no copy of its store.** Whoever runs a server copies the store with the store's own means. A copy holds what the store holds (§3), and is guarded as the store is.

**A store that is put back to an earlier instant has lost what it learned since.** Under the local runner the runs go on from that instant: what was done since may be asked for again, each attempt under the key that it had ([machine](machine.md) §4), and a start that came since is gone, with its key. Under the Temporal runner, Temporal went on and the store did not, and kinegraph does not bring the two together: a run that started since has a program and no start, and a run that ended since stays in the store as it was. So under the Temporal runner a store is put back to its newest instant, and to no earlier one.

## 7. Laws

Each law names what holds it, as [foundations](foundations.md) §4 says a cell does.

| # | Law | Held by |
|---|---|---|
| K1 | **A log holds no content.** Nothing of a run's content, no body of a request, no credential and no secret's value is in a log line, a span or a metric; no key, tag, worker's name or type of a kind's own error as it was given; and no name that a request gave of what the server did not find | the security suite, which runs workflows and sends requests in which each of those holds a planted mark, under the local runner and under the Temporal runner, and looks for every mark in every log line, span and metric; and the [command line](cli.md)'s census (§14 there), which runs every leaf at `debug` with a planted mark in each part of a run's content that the leaf reads or rehearses, and reads standard error for it |
| K2 | **What is removed is gone from the store.** After a record's time is up, and after it is deleted, the store holds none of the run's content | the security suite, which plants a mark in each part of a run's content, under each runner and with a delivery that started the run, removes the record in each of the two ways, and looks for the mark in the store |

## 8. Words

These are the security page's own words, and no context's. Every other word of this page is the one that its context's page defines, or, for the program's own words, the page of the program that states it ([contexts](contexts.md) §3).

| Word | Meaning |
|---|---|
| **content**, of a run | its input, its payloads, the configurations of its firings and of the jobs that its processes asked for, the state that its processes keep, its messages, its output, what its approvals asked and what was answered, the message and the details of each error, and what its starter chose for it: its key and its labels |
| **in front of** a server | between a sender and the server's listener, on the request's way |

## Why

**Why TLS ends in front of the server.** A certificate is issued, renewed and replaced by whoever runs the server, with tools that they have for everything else that they run. A server that spoke TLS would hold a key, and would have to be told again each time that the key changed.

**Why a server reads no added header.** A header says what whoever wrote it wants said. A server could believe one only where it knew that nothing but its own proxy could reach it, and it knows no such thing. It needs none: the credential says who asks.

**Why the engine encrypts nothing.** The store encrypts everything that lies in it at once, under keys that whoever runs it already keeps. A key of the engine's own would be one more secret, kept by a program whose settings hold none (settings, C2).

**Why a log holds no message of an error.** A message is free text from outside the engine. It often quotes the very value that it complains of, so a log that held messages would hold payloads. The record keeps the message, for those who may read the run.

**Why the metrics ask a credential.** They say which spaces a server has and how much each does, which no principal of one space may learn of another (principals §4).

**Why a delete does not reach into Temporal.** Temporal forgets a program that has ended when its own time is up, and that time is set once, for the Temporal namespace. A second way to forget would have to find every program that a run ever had, and would be one more thing that can half happen.
