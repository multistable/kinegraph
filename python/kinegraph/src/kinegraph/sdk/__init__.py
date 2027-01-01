# SPDX-License-Identifier: Apache-2.0
"""What a kind's handler is written with, and the worker that carries it.

- `kinegraph.sdk.worker`: the program that carries the handlers, writes their lock file, and serves
  the runner that it is told.
- `kinegraph.sdk.temporal`: how the Temporal runner is served, and a program whose code names what
  it is told of Temporal; and in its `mounted`, what the program of a mounted process is written
  with. It is built with the extra `kinegraph[temporal]`, and `worker` alone loads it, only where it
  is told `temporal`.
- `kinegraph.sdk.serving`: the worker's loop of calls and attempts, for the local runner.
- `kinegraph.sdk.carried`: what the two workers share, as its head lists.
- `kinegraph.sdk.handlers`: `effect`, and what a handler states and is given.
- `kinegraph.sdk.manifested`: how a kind's manifest is worked out of a handler's models.
- `kinegraph.sdk.placed`: the place in a configuration that pydantic's error names.
- `kinegraph.sdk.secret`: a secret's value, as the worker finds, puts in and withholds it.
"""
