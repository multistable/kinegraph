# Releases

What is live, and how it got there: a workflow's revisions, the deployment that made one live, the plan shown before it, and the refusals of a deployment that cannot be made.

**What it may use:** graphs, whose checked graphs and manifests a revision holds, and access.

## Language

Owns, each word with the page that defines it:

| Word | Defined on |
|---|---|
| **revision** | [manifest](manifest.md) |
| **lock file** | [manifest](manifest.md) |

Owns, defined here:

| Word | Meaning |
|---|---|
| **workflow** | a named thing that a space keeps, of which one revision at a time is live |
| **live** | of a revision: the one that a new run of its workflow starts from |
| **deployment** | the one act that makes revisions live, for every workflow of a space that it covers |
| **plan** | what a deployment would change, shown before it is made |
| **change** | one difference that a plan shows: a workflow added, removed, or a node that differs |
| **refusal** | a deployment that is not made, with why |

**Reads from below:** checked graphs, manifests and digests from graphs; spaces and permissions from access.

Never says, with what it says instead:

| Not said | Said |
|---|---|
| version, of a workflow | revision |

**Translates at:** **version**: a kind has a version, a workflow a revision, and the engine an edition. **change**: here a difference in a plan, which names a node; never a change to a running run.

## Laws

releases keeps no law of the [foundations](foundations.md) or the [types](types.md) page yet. Its own laws arrive with its contract page.

## Why

**Why releases sits below runs.** A run starts from a live revision, and a call finds its callee's live revision when it fires. So runs asks releases, and releases never asks runs. See the [contexts](contexts.md) page.

**Why one deployment covers a whole space.** Workflows of one space call each other. Made live one at a time, a caller could reach a callee that no longer fits it. The alternative, a deployment for each workflow, was rejected for that reason.
