# Intake

What arrives from outside, and what it starts: the registrations it keeps for live triggers, the subscriptions it keeps at an outside system, and each delivery that comes in, which it checks and either starts or answers a run with, or rejects.

**What it may use:** runs, to start or answer a run, and to have a provider's upkeep done as a job; releases, whose live triggers it registers; graphs; and access. rehearsals is a stranger to it.

## Language

Owns, each word with the page that defines it:

| Word | Defined on |
|---|---|
| **slug** | [starts](starts.md) |
| **door** | [starts](starts.md) |
| **upkeep** | [providers](providers.md) |
| **hand in** | [providers](providers.md) |

Owns, defined here:

| Word | Meaning |
|---|---|
| **registration** | what intake keeps for one live trigger, so that a delivery finds it |
| **subscription** | what a provider sets at an outside system so that the system sends a trigger's events |
| **delivery** | one arrival from outside that a registration is found for and whose sender is proven. It holds an event, unless what was sent cannot be read as one |
| **sender** | who made a delivery |
| **signature** | what proves a delivery came from its sender |
| **duplicate** | a delivery whose key names a run that an earlier start made |
| **rejected delivery** | a delivery that intake takes no further, with why |

**Reads from below:** the [event of a trigger](document.md) and [provider](graphs.md), graphs' words; changes of live revisions from releases; runs' start, message and verdict; graphs' types of an event; access's secret names, to check a signature, and its connection, which is part of what names a subscription.

Never says what the [starts](starts.md) and [providers](providers.md) pages list as never said, and says what they say instead.

**Translates at:** **event**: intake delivers it; graphs says its type; the machine never takes an event, only an occurrence. **delivery**: here an arrival from outside; a node receives a message. **verdict**: a delivery whose start is not refused has the start's verdict, `started` or `duplicate`; any other has intake's own, `rejected`. **duplicate**: here a delivery whose key names a run that an earlier start made; runs says it of an arrival whose id was taken before, and gives the verdict `duplicate` to a start whose key names a run.

## Laws

intake keeps S2 and S3 of the [starts](starts.md) page: no request becomes a delivery before its sender is proven, and every delivery has one verdict. S1, a key and one run, is runs'. It keeps V2 and V3 of the [providers](providers.md) page: a removal stays owed, and an event that is handed in twice starts once. For its own calls, and at the door, it keeps H1 to H4 of the [API](api.md) page.

## Why

**Why intake reads releases' changes.** A trigger is a node of a live graph. A list of what to listen for kept apart from the graphs would drift from them; read from the changes that releases makes, it follows them.

**Why a duplicate is intake's word.** An outside system may send the same delivery twice. intake answers that once; L4 of the [foundations](foundations.md) holds the machine to the same rule for an occurrence.
