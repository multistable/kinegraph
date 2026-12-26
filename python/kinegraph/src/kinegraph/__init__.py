# SPDX-License-Identifier: Apache-2.0
"""The Python package of kinegraph: handlers, the worker that carries them, and the models.

`kinegraph.handlers` holds what an author writes a handler with, and the package gives each of its
names: `effect`, `Effect`, `Example`, `Takes`, `StatedFailure`, `Job` and `NotAnEffect`.
`kinegraph.manifested` holds how `effect` works out a kind's manifest, and the package gives none
of its names but `NotAnEffect`; `kinegraph.placed` holds how the place of a configuration that its
model refuses is read, and the package gives none of its names. `kinegraph.worker` holds the
program that carries the handlers, which writes their lock file or takes their jobs, and the
package gives `Worker` and `NotServed`; `kinegraph.serving` holds the worker's loop, and
`NotServed` with it. `kinegraph.server` holds how a worker or a client reaches its server, and the
package gives `NotStarted`.

The rest are models written from a schema: `kinegraph.describe` holds the description of the
program, `kinegraph.problem` a server's problem, `kinegraph.runs` the worker's calls, and
`kinegraph.graphs` a manifest and the lock file. `kinegraph.model` holds their base and its writer.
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
