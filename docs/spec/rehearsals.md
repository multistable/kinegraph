# Rehearsals

What would happen: a scenario runs a graph on the same machine as a run, with stand-ins for the work of its nodes, with what arrives at stated times and with a clock that it holds, and says how what happened differs from what was expected.

**What it may use:** runs, whose machine a rehearsal drives; releases and graphs; and access. intake is a stranger to it.

The [scenario](scenario.md) page states the file, and what a rehearsal does with it.

## Language

Owns, each word with the page that defines it:

| Word | Defined on |
|---|---|
| **rehearsal** | [foundations](foundations.md) |
| **arrival**, of a scenario | [scenario](scenario.md) |
| **due** | [scenario](scenario.md) |
| **pass**, of a scenario | [scenario](scenario.md) |

Owns, defined here:

| Word | Meaning |
|---|---|
| **scenario** | a graph, its input, what arrives and when, the stand-ins, and what is expected |
| **stand-in** | the answer that a scenario gives in place of a node's work: how an attempt ends, or what a process or a called run emits (scenario §2). A message and the answer to an approval or a held firing are arrivals (scenario §3) |
| **held clock** | the time of a rehearsal, which no clock moves: it goes to the next instant at which something is due |
| **expectation** | what a scenario says must happen |
| **difference** | a way in which what happened is not what was expected |

**Reads from below:** runs' machine and its words, and the calls by which a run is steered; graphs' checked graphs, with the manifests of the kinds that they name; and releases' revision, which a rehearsed run names by its digest.

Never says what the [scenario](scenario.md) page lists as never said, and says what it says instead.

**Translates at:** **run**: a run is real; a rehearsal pretends, on the same machine. **failure**: a rehearsal reports a difference, never a failed run. **arrival**: in the foundations, whatever reaches a run with an id of its sender's making, a message or an emission; here, what a scenario has reach the run at a stated time, a person's answer and a request to stop among them.

## Laws

rehearsals keeps N1 and N2 of the [scenario](scenario.md) page. L13 of the [foundations](foundations.md) holds its runner to the others.

## Why

**Why a rehearsal drives the same machine.** A rehearsal that ran its own loop could pass while a run fails. On the one machine, what a rehearsal shows is what a run does, apart from what the stand-ins answer.

**Why rehearsals and intake are strangers.** A rehearsal says what arrives itself, and intake takes what arrives from outside. Neither has a reason to ask the other.
