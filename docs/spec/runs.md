# Runs

What happens when a graph runs: the machine that applies occurrences to a run's state, the commands it asks for, the runners that carry them out, the workers that do a firing's work, and the people who answer an approval.

**What it may use:** releases, to start from a live revision; graphs, whose checked graph it runs; and access.

## Language

Owns, each word with the page that defines it:

| Word | Defined on |
|---|---|
| **run** | [foundations](foundations.md) |
| **firing** | [foundations](foundations.md) |
| **emission** | [foundations](foundations.md) |
| **token** | [foundations](foundations.md) |
| **payload** | [foundations](foundations.md) |
| **tag** | [foundations](foundations.md) |
| **phase** | [foundations](foundations.md) |
| **occurrence** | [foundations](foundations.md) |
| **command** | [foundations](foundations.md) |
| **key** | [foundations](foundations.md) |
| **snapshot** | [foundations](foundations.md) |
| **runner** | [foundations](foundations.md) |
| **edition** | [foundations](foundations.md) |
| **attempt** | [foundations](foundations.md) |
| **job** | [foundations](foundations.md) |
| **timer** | [foundations](foundations.md) |
| **held firing** | [foundations](foundations.md) |
| **message** | [foundations](foundations.md) |
| **message edge** | [foundations](foundations.md) |
| **verdict** | [foundations](foundations.md) |
| **receipt** | [foundations](foundations.md) |
| **approval** | [foundations](foundations.md) |
| **question** | [foundations](foundations.md) |
| **input** | [document](document.md) |
| **validate** | [types](types.md) |
| **pass** | [types](types.md) |
| **point of entry** | [types](types.md) |
| **violation** | [types](types.md) |
| **called run** | [kinds](kinds.md) |
| **start** | [starts](starts.md) |
| **label** | [starts](starts.md) |
| **window** | [kinds](kinds.md), and [document](document.md) §2 for a held firing's |
| **record** | [record](record.md) |
| **number**, of a record | [record](record.md) |
| **part**, of a record | [record](record.md) |
| **summary**, of a turn | [record](record.md) |
| **update** | [record](record.md) |
| **step**, of the machine | [machine](machine.md) |
| **turn** | [machine](machine.md) |
| **event**, of a process | [machine](machine.md) |
| **asked**, of a job or an approval | [machine](machine.md) |
| **reached**, of a firing | [machine](machine.md) |
| **handed out**, of an attempt | [worker](worker.md) |
| **beat** | [worker](worker.md) |
| **lost**, of an attempt | [worker](worker.md) |
| **ended**, of an attempt | [worker](worker.md) |
| **withheld**, of a secret's value | [worker](worker.md) |
| **recorded**, of an occurrence under the local runner | [local runner](local.md) |
| **recorded**, of an occurrence under the Temporal runner | [Temporal runner](temporal.md) |
| **taken**, of an occurrence under the local runner | [local runner](local.md) |
| **sole use**, of a store | [local runner](local.md) |
| **program**, of Temporal's | [Temporal runner](temporal.md) |
| **execution**, of a program of Temporal's | [Temporal runner](temporal.md) |
| **the server's queue** | [Temporal runner](temporal.md) |
| **piece**, of a snapshot | [Temporal runner](temporal.md) |
| **drained**, of an execution | [Temporal runner](temporal.md) |
| **kept back**, of a command | [Temporal runner](temporal.md) |

Owns, defined here:

| Word | Meaning |
|---|---|
| **result** | what an attempt's work gave back |
| **failure** | the value that an attempt settles with where its work did not succeed: an error, and whether another attempt could help |
| **answer** | what a person gives an approval or a held firing |
| **host** | a program that someone runs |
| **worker** | a program that takes jobs and does their work |
| **arrival** | whatever reaches a run with an id of its sender's making: a message or an emission |

**Reads from below:** checked graphs from graphs; live revisions from releases; spaces, principals and secret names from access.

Never says what these pages list as never said, and says what they say instead: the [foundations](foundations.md), [machine](machine.md), [worker](worker.md), [record](record.md), [starts](starts.md) and [Temporal runner](temporal.md) pages.

**Translates at:** **wait**: a kind of node, a timer, on the [kinds](kinds.md) page; runs owns no other word "wait". **result**: here what an attempt gave back; an expression's result on the [types](types.md) page is the plain word. **token**: here what the machine took in on a port, and, of a model, what its service counts of what the model was given and of what it gave back (`input_tokens` and `output_tokens`); access says credential for what a caller presents. **call**: a call node runs another workflow; a worker takes a job, and is never said to be called. **runner** and **host**: a runner carries out commands; a host is a program someone runs. **program**: a host and a worker are programs that someone runs; a *program of Temporal's* is what Temporal calls a workflow, and the [Temporal runner](temporal.md) page always says it so, as it always says *Temporal namespace* whole. **live**: here of a run, one that has not ended; releases says it of a revision, the one that a new run of its workflow starts from. **label**: here a run's label, a name with a text, by which runs are found ([starts](starts.md) §1), said whole where a node's `label` stands beside it; a node's `label` is graphs', a short name for people. **port**: here a node's named output, graphs' word; the layer `ports` of runs' code, and its traits, are the code's ([contexts](contexts.md) §3).

## Laws

runs keeps L1 to L13 and L17 of the [foundations](foundations.md), with T3 and T6 of the [types](types.md) page, S1 of the [starts](starts.md) page, R1 to R4 of the [record](record.md) page, E1 to E4 of the [Temporal runner](temporal.md) page, J1 to J3 of the [local runner](local.md) page, and X1 and X2 of the [errors](errors.md) page. L14 is the engine's as a whole, stated in the foundations. For its own calls it keeps H1 to H4 of the [API](api.md) page, as each context that takes a request does, and H5, since `follow` is runs' call.

## Why

**Why the machine is one function.** One function that takes an occurrence and gives the next state and commands can be run by every runner and replayed from the occurrences that were kept. Three loops, one for each runner, would each order things their own way. See the [foundations](foundations.md).

**Why workers and approvals are runs', and no context of their own.** A worker is the far side of an attempt, and an approval is a wait that a person ends. Both use runs' words, and neither has a language of its own.
