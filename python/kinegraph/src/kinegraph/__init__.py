# SPDX-License-Identifier: Apache-2.0
"""The Python package of kinegraph: handlers, their worker, a client, and the models.

- `kinegraph.sdk`: what a kind's handler is written with, and the worker that carries it.
- `kinegraph.client`: a client of a space, and what it raises when a call of it is refused.
- `kinegraph.server`: how a worker or a client reaches its server.
- `kinegraph.formats`: the published language's models, written from the schemas.

A user imports from four paths. `kinegraph` gives what a handler is written with and the worker:
`effect`, `Effect`, `Example`, `Takes`, `StatedFailure`, `Job`, `NotAnEffect`, `Worker`,
`NotServed`, and `NotStarted`, which a worker or a client raises where what it is told would not
start it. `kinegraph.client` gives the client, the models of what it answers, and its refusals.
`kinegraph.sdk.temporal` gives `Worker`, a worker for the Temporal runner whose code names what it
is told of Temporal. The package loads it only where a `Worker` of its own is told `temporal`: it is
built with Temporal's library, which the extra `kinegraph[temporal]` installs.
`kinegraph.sdk.temporal.mounted` gives `mounted` and `Mounted`, with which the program of a mounted
process is written (temporal §6), and needs the same extra.
"""

from kinegraph.sdk.handlers import Effect, Example, Job, NotAnEffect, StatedFailure, Takes, effect
from kinegraph.sdk.worker import NotServed, Worker
from kinegraph.server import NotStarted

__all__ = [
    "Effect",
    "Example",
    "Job",
    "NotAnEffect",
    "NotServed",
    "NotStarted",
    "StatedFailure",
    "Takes",
    "Worker",
    "effect",
]
