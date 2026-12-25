# Access

Who is asking, in which space, and whether they may: every other context asks it, and none builds its model on it.

Its contract is [principals and what they may do](principals.md): how a server knows a principal, the four roles and their permissions, and what is kept of who did what.

**What it may use:** nothing: it is at the bottom of the map.

## Language

Owns, each word with the page that defines it:

| Word | Defined on |
|---|---|
| **signed credential** | [principals](principals.md) |
| **session** | [principals](principals.md) |
| **listed credential** | [principals](principals.md) |
| **development identity** | [principals](principals.md) |
| **check**, of a credential | [principals](principals.md) |

Owns, defined here:

| Word | Meaning |
|---|---|
| **space** | the part of a server in which workflows, runs and secrets are kept apart from others' |
| **principal** | who is asking: a person or a program |
| **credential** | what a principal presents to prove who it is |
| **identity provider** | an outside system that says who a principal is |
| **role** | a named set of permissions |
| **permission** | leave to do one act |
| **act** | one thing that a principal asks to do |
| **secret name** | the name of a secret; the value is never in a state, a command or a record |
| **connection** | the name of an account at an outside system, which a node names |

**Reads from below:** nothing.

Never says, with what it says instead:

| Not said | Said |
|---|---|
| token, of what a caller presents | credential |

Nor does it say what the [principals](principals.md) page lists as never said, and it says what that page says instead.

**Translates at:** **token**: runs' word; access says credential. **provider**: graphs' word for code whose kinds an outside system's catalogue defines; access says identity provider in full. **check**: graphs' word for what turns a document into a checked graph, or refuses it, and what refuses a manifest or a lock file, each with findings, and gives the findings of a scenario's file that it cannot parse; access's checks are those that a server makes of a credential, each by its name. **session**: the command line's word, said in full as **session, of a caller**, for the invocations that one `KINEGRAPH_SESSION` names; access's session is what a person has after signing in.

## Laws

access keeps three, A1 to A3, which its contract states with their holders ([principals](principals.md) §7): a space is closed, no permission means no change, and an act names its principal. L17 of the [foundations](foundations.md), no secret value, is runs', and access gives runs names alone. For its own calls it keeps H1 to H4 of the [API](api.md) page.

## Why

**Why access is generic.** Every system has principals and permissions. kinegraph's own models are built on graphs and runs, and access is asked, never modelled on.

**Why names and not values.** A secret's value that entered a state would be kept in every record and snapshot of it. A name can be resolved where the work is done, and never kept.
