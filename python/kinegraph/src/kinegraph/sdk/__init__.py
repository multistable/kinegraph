# SPDX-License-Identifier: Apache-2.0
"""What a kind's handler is written with, and the worker that carries it.

- `kinegraph.sdk.worker`: the program that carries the handlers, and writes their lock file.
- `kinegraph.sdk.temporal`: the same program for the Temporal runner, built with the extra
  `kinegraph[temporal]`, which nothing else here imports.
- `kinegraph.sdk.serving`: the worker's loop of calls and attempts.
- `kinegraph.sdk.carried`: what the two workers share, as its head lists.
- `kinegraph.sdk.handlers`: `effect`, and what a handler states and is given.
- `kinegraph.sdk.manifested`: how a kind's manifest is worked out of a handler's models.
- `kinegraph.sdk.placed`: the place in a configuration that pydantic's error names.
- `kinegraph.sdk.secret`: a secret's value, as the worker finds, puts in and withholds it.
"""
