# Releases

What is live, and how it got there: a workflow's revisions, the deployment that made one live, the plan shown before it, and the refusals of a deployment that cannot be made.

**What it may use:** graphs, whose checked graphs and manifests a revision holds, and access.

## Language

Owns, each word with the page that defines it:

| Word | Defined on |
|---|---|
| **revision** | [manifest](manifest.md) |
| **retired**, **prune**, **evidence**, **astray**, **label**, of a deployment | [deployments](deployments.md) |

Owns, defined here:

| Word | Meaning |
|---|---|
| **workflow** | what a document states, kept under a name in a space, with at most one of its revisions live at a time |
| **live** | of a revision: the one that a new run of its workflow starts from |
| **deployment** | the one act that makes revisions live, for every workflow of a space that it covers |
| **plan** | what a deployment would change, shown before it is made |
| **change** | one difference that a deployment makes, or that a plan shows it would: a workflow added, retired or changed, with what differs in it |
| **refusal** | a deployment that is not made, with why |

**Reads from below:** checked graphs, manifests and digests from graphs; spaces and permissions from access.

Never says, with what it says instead:

| Not said | Said |
|---|---|
| version, of a workflow | revision |

Nor does it say what the [deployments](deployments.md) page lists as never said, and it says what that page says instead.

**Translates at:** **lock file**: graphs' word, which a deployment reads. **refusal**: here a deployment that is not made; the machine refuses an emission and a message, and the check refuses a document, each in the plain sense; intake's word for a delivery that it does not take is rejected delivery. **version**: a kind has a version, a workflow a revision, and the engine an edition. **change**: here a difference that a deployment makes in what is live, which names a workflow and what differs in it; never a change to a running run.

## Laws

releases keeps D1 to D6 of the [deployments](deployments.md) page: a deployment is made whole or not at all, a workflow has one live revision at most, a digest names one revision, a plan is what is made, twice is once, and what is live fits together. For its own calls it keeps H1 to H4 of the [API](api.md) page.

## Why

**Why releases sits below runs.** A run starts from a live revision, and a call finds its callee's live revision when it fires. So runs asks releases, and releases never asks runs. See the [contexts](contexts.md) page.

**Why one deployment covers a whole space.** Workflows of one space call each other. Made live one at a time, a caller could reach a callee that no longer fits it. The alternative, a deployment for each workflow, was rejected for that reason.
