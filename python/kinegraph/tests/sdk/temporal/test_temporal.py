# SPDX-License-Identifier: Apache-2.0
"""The tests of `kinegraph.sdk.temporal`'s `Worker`, and of the extra that it is built with.

Two programs run in a process of their own, so that what they load is theirs alone: one of the
worker over HTTP, and one without Temporal's library.
"""

import subprocess
import sys
from pathlib import Path

import pytest
from programs import environment, program
from shop import EXAMPLES, ORDER, plain

from kinegraph import effect
from kinegraph.sdk import worker as http
from kinegraph.sdk.carried import Carried
from kinegraph.sdk.temporal import Worker
from kinegraph.server import NotStarted

# A program that loads every module of the package but `kinegraph.sdk.temporal`, as a worker over
# HTTP does, and writes each module of Temporal's library that is then loaded.
HTTP = """
import sys

import kinegraph
import kinegraph.sdk.carried
import kinegraph.sdk.serving
import kinegraph.formats.access.space
import kinegraph.sdk.worker
import kinegraph.client.runs

print(sorted(name for name in sys.modules if name.split(".")[0] == "temporalio"))
"""

# A program in which the top module named by its one argument cannot be found, as where it is
# not installed, and which writes what importing `kinegraph.sdk.temporal` then raises.
WITHOUT = """
import sys


class Missing:
    def find_spec(self, name, path=None, target=None):
        if name.split(".")[0] == sys.argv[1]:
            raise ModuleNotFoundError(f"No module named {name!r}", name=name)
        return None


sys.meta_path.insert(0, Missing())
try:
    import kinegraph.sdk.temporal
except ModuleNotFoundError as missing:
    print(missing)
"""


def test_a_worker_over_http_loads_nothing_of_temporal_s_library(tmp_path: Path) -> None:
    """The package loads Temporal's library only where `kinegraph.sdk.temporal` is imported.

    Scenario: a program imports the package, the worker over HTTP, its loop, what the two loops
    share, a space's form and the client of the runs.

    Expected behavior:
    - no module of Temporal's library is loaded.
    """
    ran = subprocess.run(
        program(tmp_path, HTTP), env=environment(), capture_output=True, text=True, check=True
    )

    assert ran.stdout == "[]\n"


@pytest.mark.parametrize(
    ("top", "said"),
    [
        (
            "temporalio",
            "`kinegraph.sdk.temporal` needs Temporal's library: install `kinegraph[temporal]`.",
        ),
        ("google", "No module named 'google'"),
    ],
)
def test_without_temporal_s_library_the_module_says_which_extra_installs_it(
    tmp_path: Path, top: str, said: str
) -> None:
    """Without Temporal's library, the worker for Temporal says that `kinegraph[temporal]` holds it.

    Scenario: a program imports `kinegraph.sdk.temporal` where Temporal's library cannot be found,
    and where one that the library needs cannot.

    Expected behavior:
    - without Temporal's library, the import raises `ModuleNotFoundError`, saying which extra to
      install;
    - without another, it raises Python's own, as it came.
    """
    ran = subprocess.run(
        program(tmp_path, WITHOUT, top),
        env=environment(),
        capture_output=True,
        text=True,
        check=True,
    )

    assert ran.stdout == said + "\n"


def test_the_manifests_are_the_lock_file_that_a_worker_over_http_writes(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    """With `--manifests`, the worker writes the lock file of a worker over HTTP, byte for byte.

    Scenario: a worker for the Temporal runner and one over HTTP carry the same kinds, given in
    no order, and each is run with `--manifests` as its last argument.

    Expected behavior:
    - each ends with status 0;
    - the two write the same line.
    """
    kinds = [ORDER, effect("shop.refund@1", examples=EXAMPLES)(plain)]
    monkeypatch.setattr(sys, "argv", ["worker", "--manifests"])

    with pytest.raises(SystemExit) as ended:
        Worker(kinds[::-1]).run()
    written = capsys.readouterr().out
    with pytest.raises(SystemExit) as ended_over_http:
        http.Worker(kinds).run()

    assert (ended.value.code, ended_over_http.value.code) == (0, 0)
    assert written == capsys.readouterr().out
    assert written.count("\n") == 1


def test_two_handlers_of_one_kind_and_version_end_the_program(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """A worker whose handlers are two of one kind and version ends the program, as over HTTP.

    Scenario: a worker for the Temporal runner is given two handlers of `shop.order@1`, and run.

    Expected behavior:
    - the program ends, with the reason that names the kind and version.
    """
    monkeypatch.setattr(sys, "argv", ["worker"])

    with pytest.raises(SystemExit) as ended:
        Worker([ORDER, effect("shop.order@1", examples=EXAMPLES)(plain)]).run()

    assert ended.value.code == (
        "`shop.order@1` is carried by two handlers: a worker carries one handler for each kind "
        "and version, and its lock file one manifest for each"
    )


@pytest.mark.parametrize(
    ("handlers", "max_jobs", "argument"),
    [([], 1, "handlers"), ([ORDER], 0, "max_jobs")],
)
def test_a_worker_with_no_kind_or_no_slot_is_not_started(
    monkeypatch: pytest.MonkeyPatch, handlers: list[Carried], max_jobs: int, argument: str
) -> None:
    """A worker that carries no kind, or holds no slot, does not start, as over HTTP.

    Scenario: a worker that carries no kind, and one with `max_jobs` of 0, are run.

    Expected behavior:
    - each is refused as `invalid_argument` of its argument, before Temporal is asked anything.
    """
    monkeypatch.setattr(sys, "argv", ["worker"])

    with pytest.raises(NotStarted) as refused:
        Worker(handlers, max_jobs=max_jobs).run()

    assert (refused.value.reason, refused.value.details["argument"]) == (
        "invalid_argument",
        argument,
    )


def test_a_worker_told_no_address_is_not_started(monkeypatch: pytest.MonkeyPatch) -> None:
    """A worker for the Temporal runner told no address does not start.

    Scenario: a worker that carries `shop.order@1` is run with no address, by the code or by
    the variable.

    Expected behavior:
    - it is refused as `invalid_argument` of `address`.
    """
    monkeypatch.setattr(sys, "argv", ["worker"])
    monkeypatch.delenv("KINEGRAPH_RUNNER_TEMPORAL_ADDRESS", raising=False)

    with pytest.raises(NotStarted) as refused:
        Worker([ORDER]).run()

    assert refused.value.details == {
        "argument": "address",
        "expected": "a host and a port, as `127.0.0.1:7233`",
    }
