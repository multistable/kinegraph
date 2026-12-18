# Rehearsals

What would happen: a scenario runs a graph on the same machine as a run, with stand-ins for the world outside and a clock that it holds, and says how what happened differs from what was expected.

**What it may use:** runs, whose machine a rehearsal drives; releases and graphs; and access. intake is a stranger to it.

## Language

Owns, each word with the page that defines it:

| Word | Defined on |
|---|---|
| **rehearsal** | [foundations](foundations.md) |

Owns, defined here:

| Word | Meaning |
|---|---|
| **scenario** | a graph, its input, what arrives and when, the stand-ins, and what is expected |
| **stand-in** | the answer that a scenario gives in place of the world: a result of an attempt, a message, a person's answer |
| **held clock** | the time of a rehearsal, which moves only when the scenario says |
| **expectation** | what a scenario says must happen |
| **difference** | a way in which what happened is not what was expected |

**Reads from below:** runs' machine and its words; graphs' checked graphs; a live revision from releases, where a scenario names one.

Never says, with what it says instead:

| Not said | Said |
|---|---|
| test run | rehearsal |

**Translates at:** **run**: a run is real; a rehearsal pretends, on the same machine. **failure**: a rehearsal reports a difference, never a failed run.

## Laws

rehearsals keeps no law of its own. L13 of the [foundations](foundations.md) holds its runner to the others.

## Why

**Why a rehearsal drives the same machine.** A rehearsal that ran its own loop could pass while a run fails. On the one machine, what a rehearsal shows is what a run does, apart from what the stand-ins answer.

**Why rehearsals and intake are strangers.** A rehearsal says what arrives itself, and intake takes what arrives from outside. Neither has a reason to ask the other.
