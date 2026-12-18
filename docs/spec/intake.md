# Intake

What arrives from outside, and what it starts: the registrations it keeps for live triggers, the subscriptions it keeps at a provider, and each delivery that comes in, which it checks and either starts or answers a run with, or rejects.

**What it may use:** runs, to start or answer a run; releases, whose live triggers it registers; graphs; and access. rehearsals is a stranger to it.

## Language

Owns, each word with the page that defines it:

| Word | Defined on |
|---|---|
| **event, of a trigger** | [document](document.md) |
| **provider** | [graphs](graphs.md) |

Owns, defined here:

| Word | Meaning |
|---|---|
| **registration** | what intake keeps for one live trigger, so that a delivery finds it |
| **subscription** | a registration that a provider keeps for intake at an outside system |
| **delivery** | one arrival from outside, holding an event |
| **sender** | who made a delivery |
| **signature** | what proves a delivery came from its sender |
| **duplicate** | a delivery that intake has already taken |
| **rejected delivery** | a delivery that intake takes no further, with why |

**Reads from below:** changes of live revisions from releases; runs' start and message; graphs' types of an event; access's secret names, to check a signature.

**Translates at:** **event**: intake delivers it; graphs says its type; the machine never takes an event, only an occurrence. **delivery**: here an arrival from outside; a node receives a message.

## Laws

intake keeps no law of the [foundations](foundations.md) or the [types](types.md) page yet. Its own laws arrive with its contract page.

## Why

**Why intake reads releases' changes.** A trigger is a node of a live graph. A list of what to listen for kept apart from the graphs would drift from them; read from the changes that releases makes, it follows them.

**Why a duplicate is intake's word.** An outside system may send the same delivery twice. intake answers that once; L4 of the [foundations](foundations.md) holds the machine to the same rule for an occurrence.
