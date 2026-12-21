# SPDX-License-Identifier: Apache-2.0
"""What a worker's program runs: the kinds that it carries, and what it gives where it is asked.

A program carries its kinds in one `Worker`, and calls `run()`. Started with `--manifests` as its
last argument, the program writes the lock file of its kinds' manifests and ends (manifest §5),
before it reads anything that a worker is told. It takes no job yet.
"""

import itertools
import sys
from collections.abc import Sequence
from typing import Protocol

from kinegraph.graphs import manifest


class _Carried(Protocol):
    """A kind that a worker carries, as `effect` makes one: its name, version and manifest."""

    @property
    def kind(self) -> str:
        """The kind's name, as a document writes it before the `@`."""
        ...

    @property
    def version(self) -> str:
        """The kind's version, as a document writes it after the `@`."""
        ...

    def manifest(self) -> str:
        """Returns the kind's manifest, as JSON text."""
        ...


class Worker:
    """The kinds that one program carries, and how it is run.

    A program makes one of its kinds' handlers, each an `Effect`, and calls `run()`:

        Worker([refund, fee]).run()
    """

    def __init__(self, handlers: Sequence[_Carried]) -> None:
        """Holds the kinds that the program carries, each made by `effect`."""
        self._handlers = tuple(handlers)

    def run(self) -> None:
        """Runs the program as its arguments ask.

        Started with `--manifests` as its last argument, it writes one line to standard output, the
        lock file of its kinds' manifests, sorted by kind and then by version, each compared as
        text, and ends with status 0. It reads nothing that a worker is told, takes no job and asks
        no server. Where two of its kinds are of one kind and version, it writes nothing there,
        says why on standard error, and ends with status 1 (manifest §5). It is called from the
        program's main thread, as it ends the program: from another thread, `SystemExit` ends that
        thread alone, and a program that carries two of one kind ends with status 0 and no word.
        """
        if sys.argv[1:][-1:] != ["--manifests"]:
            why = (
                "a worker takes no job yet: its program runs with `--manifests` as its last "
                "argument"
            )
            raise NotImplementedError(why)
        line = _lock(self._handlers)
        sys.stdout.flush()
        sys.stdout.buffer.write(line.encode() + b"\n")
        sys.stdout.buffer.flush()
        raise SystemExit(0)


def _lock(handlers: Sequence[_Carried]) -> str:
    """Returns the lock file of the kinds' manifests, or ends the program where two are one kind.

    The text of each manifest is the one that its kind writes.
    """
    carried = sorted(handlers, key=lambda handler: (handler.kind, handler.version))
    for first, second in itertools.pairwise(carried):
        if (first.kind, first.version) == (second.kind, second.version):
            why = (
                f"`{first.kind}@{first.version}` is carried by two handlers: a worker carries one "
                "handler for each kind and version, and its lock file one manifest for each"
            )
            raise SystemExit(why)
    kinds: list[manifest.Effect | manifest.Process | manifest.Trigger] = [
        manifest.Effect.model_validate_json(handler.manifest()) for handler in carried
    ]
    return manifest.LockFile(lock=1, kinds=kinds).written()
