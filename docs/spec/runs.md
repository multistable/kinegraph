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
| **held step** | [foundations](foundations.md) |
| **message** | [foundations](foundations.md) |
| **message edge** | [foundations](foundations.md) |
| **verdict** | [foundations](foundations.md) |
| **receipt** | [foundations](foundations.md) |
| **approval** | [foundations](foundations.md) |
| **input** | [document](document.md) |

Owns, defined here:

| Word | Meaning |
|---|---|
| **result** | what an attempt's work gave back |
| **wait** | what a run that is not final is open on: a job, a timer, a process, a called run, an approval or a held step |
| **answer** | what a person gives an approval |
| **label** | a name and value that a run carries for those who search for it |
| **worker** | a program that takes jobs and does their work |

**Reads from below:** checked graphs from graphs; live revisions from releases; spaces, principals and secret names from access.

**Translates at:** **token**: here what the machine took in on a port; access says credential for what a caller presents. **call**: a call node runs another workflow; a worker takes a job, and is never said to be called. **runner** and **host**: a runner carries out commands; a host is a program someone runs.

## Laws

runs keeps L1 to L13 and L17 of the [foundations](foundations.md), with T3 of the [types](types.md) page. L14, replacement, is the engine's as a whole: the recorded answers hold it.

## Why

**Why the machine is one function.** One function that takes an occurrence and gives the next state and commands can be run by every runner and replayed from a record. Three loops, one for each runner, would each order things their own way. See the [foundations](foundations.md).

**Why workers and approvals are runs', and no context of their own.** A worker is the far side of an attempt, and an approval is a wait that a person ends. Both use runs' words, and neither has a language of its own.
