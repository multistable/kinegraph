# SPDX-License-Identifier: Apache-2.0
"""Which runner a worker serves: the one that `KINEGRAPH_RUNNER_KIND` names (settings §2).

Where it is the Temporal runner, Temporal's client and worker are stood in for, and no server is
started. What a worker loads, and what it does where a module is missing, is asked of a program in
a process of its own, so that what it loads is its alone.
"""

import json
import signal
import subprocess
import sys
from collections.abc import Sequence
from pathlib import Path

import pytest
import temporalio.worker
from desk import Desk
from jobs import ENDING, by_call, calls, served
from programs import environment, program
from settings import ADDRESS, CA, HOST_AND_PORT, KEY, NAMESPACE, TLS
from shop import EXAMPLES, ORDER, plain
from temporal import Stood, connects, ran

from kinegraph import NotStarted, Worker, effect
from kinegraph.sdk.carried import Carried
from kinegraph.sdk.temporal.activity import Activity

# The variable that names the runner.
RUNNER = "KINEGRAPH_RUNNER_KIND"

# A program that runs a worker of `shop.order@1`, with the module that its one argument names
# hidden, and writes what ended the worker and whether anything of Temporal's library was loaded.
PROGRAM = """
import json
import sys

from programs import hide
from shop import ORDER

from kinegraph import NotStarted, Worker

hide(sys.argv[1])
try:
    Worker([ORDER]).run()
except NotStarted as refused:
    ended = [refused.reason, dict(refused.details), str(refused)]
except ModuleNotFoundError as missing:
    ended = [str(missing)]
loaded = any(name.split(".")[0] == "temporalio" for name in sys.modules)
print(json.dumps([ended, loaded]))
"""


def ended(tmp_path: Path, hidden: str, variables: dict[str, str]) -> tuple[list[object], bool]:
    """Returns what ended the program's worker, and whether it loaded Temporal's library."""
    ran = subprocess.run(
        program(tmp_path, PROGRAM, hidden),
        env=environment(**variables),
        capture_output=True,
        text=True,
        check=True,
    )
    what, loaded = json.loads(ran.stdout)
    return what, loaded


def test_a_worker_told_temporal_serves_the_temporal_runner(monkeypatch: pytest.MonkeyPatch) -> None:
    """A worker told `temporal` serves the Temporal runner, with the kinds and slots of its code.

    Scenario: a worker that carries kinds of `desk` and `shop`, with two slots, is run with
    `KINEGRAPH_RUNNER_KIND` as `temporal`, and Temporal's address and the Temporal namespace told
    by their variables; once the worker of each queue runs, a signal stops it.

    Expected behavior:
    - Temporal's client is connected once, at the address and in the Temporal namespace told;
    - the activities are made once, of the kinds that the worker carries, by kind and version;
    - one worker of Temporal's serves the queue of each namespace, by the namespace's own name,
      with two slots, and is shut down at the signal, and `run()` returns.
    """
    made: list[Stood] = []
    asked: list[list[Carried]] = []

    def carrying(carried: Sequence[Carried], _secrets: Path | None) -> list[Activity]:
        """Records the kinds that the activities are made of."""
        asked.append(list(carried))
        return []

    connected = connects(monkeypatch)
    monkeypatch.setattr("kinegraph.sdk.temporal.carrying", carrying)
    monkeypatch.setattr(temporalio.worker, "Worker", Stood(made, 2, signal.SIGTERM))
    monkeypatch.setattr(sys, "argv", ["worker"])
    monkeypatch.setenv(RUNNER, "temporal")
    monkeypatch.setenv(ADDRESS, "127.0.0.1:7233")
    monkeypatch.setenv(NAMESPACE, "prod")
    desk = effect("desk.order@1", examples=EXAMPLES)(plain)

    ran(Worker([ORDER, desk], max_jobs=2), signal.SIGTERM)

    assert connected == [("127.0.0.1:7233", "prod")]
    assert asked == [[desk, ORDER]]
    assert [
        (each.options["task_queue"], each.options["max_concurrent_activities"], each.shut)
        for each in made
    ] == [("desk", 2, True), ("shop", 2, True)]


@pytest.mark.parametrize("told", [None, "local"], ids=["not-set", "local"])
@pytest.mark.usefixtures("quick")
def test_a_worker_told_no_runner_or_the_local_one_asks_its_server(
    monkeypatch: pytest.MonkeyPatch, desk: Desk, told: str | None
) -> None:
    """A worker told no runner, or `local`, asks its server for jobs, since `local` is the default.

    Scenario: a worker is run against the test server with `KINEGRAPH_RUNNER_KIND` not set, and
    as `local`, and the server refuses its first `take` for good.

    Expected behavior:
    - the server is asked for one `take`, and the worker ends with its refusal.
    """
    monkeypatch.delenv(RUNNER, raising=False)
    if told is not None:
        monkeypatch.setenv(RUNNER, told)
    desk.replies += by_call(take=[ENDING])

    refused = served(desk, ORDER)

    assert refused.reason == "malformed"
    assert [name for name, _ in calls(desk)] == ["take"]


def test_a_worker_told_temporal_without_its_library_does_not_start_and_names_the_extra(
    tmp_path: Path,
) -> None:
    """A worker told `temporal` where Temporal's library is not installed says what installs it.

    Scenario: a program runs a worker with `KINEGRAPH_RUNNER_KIND` as `temporal`, where Temporal's
    library cannot be found.

    Expected behavior:
    - the start is refused as `invalid_variable`, with the variable and what it is to hold;
    - the message names the word to write, `kinegraph[temporal]`, and the file to write it in.
    """
    refused, _ = ended(tmp_path, "temporalio", {RUNNER: "temporal"})

    expected = "`local`, or `temporal` where `kinegraph[temporal]` is installed"
    why = (
        "KINEGRAPH_RUNNER_KIND is `temporal`, and Temporal's library is not installed: write "
        "`kinegraph[temporal]` in place of `kinegraph` in the file that names the project's "
        "dependencies, such as `pyproject.toml`, and install them again"
    )
    assert refused == ["invalid_variable", {"variable": RUNNER, "expected": expected}, why]


def test_a_module_missing_beside_temporal_s_library_is_raised_as_it_came(tmp_path: Path) -> None:
    """A module that Temporal's library needs, where it is missing, is raised as Python says it.

    Scenario: a program runs a worker with `KINEGRAPH_RUNNER_KIND` as `temporal`, where Temporal's
    library is found and `google`, which it needs, is not.

    Expected behavior:
    - the worker ends with Python's own `ModuleNotFoundError`, which names `google`.
    """
    missing, _ = ended(tmp_path, "google", {RUNNER: "temporal"})

    assert missing == ["No module named 'google'"]


def test_a_project_s_own_file_of_the_library_s_name_is_not_taken_as_a_library_not_installed(
    tmp_path: Path,
) -> None:
    """A part of Temporal's library that is missing, where a `temporalio` is there, is raised.

    Scenario: a program runs a worker with `KINEGRAPH_RUNNER_KIND` as `temporal`, beside a file of
    the project's own, `temporalio.py`, which Python finds in place of Temporal's library.

    Expected behavior:
    - the worker ends with Python's own `ModuleNotFoundError`, which says that `temporalio` is no
      package, and nothing says to install the library.
    """
    (tmp_path / "temporalio.py").touch()

    missing, _ = ended(tmp_path, "nothing", {RUNNER: "temporal"})

    assert missing == ["No module named 'temporalio.worker'; 'temporalio' is not a package"]


@pytest.mark.parametrize(
    "told",
    ["remote", "", "Temporal", " temporal", "local\n", "\udcff"],
    ids=["another", "empty", "another-case", "space-before", "line-ending", "not-utf-8"],
)
def test_a_worker_told_another_runner_does_not_start_and_names_both(
    monkeypatch: pytest.MonkeyPatch, told: str
) -> None:
    """A worker told anything but one of the two words does not start, as a server does not.

    Scenario: a worker is run with `KINEGRAPH_RUNNER_KIND` as another word, as nothing, as
    `temporal` in another case and with a space before it, as `local` with a line ending after it,
    and as bytes that are not UTF-8.

    Expected behavior:
    - the start is refused as `invalid_variable`, with the variable and the two words that it
      takes, which the message names too.
    """
    monkeypatch.setattr(sys, "argv", ["worker"])
    monkeypatch.setenv(RUNNER, told)

    with pytest.raises(NotStarted) as refused:
        Worker([ORDER]).run()

    assert (refused.value.reason, refused.value.details) == (
        "invalid_variable",
        {"variable": RUNNER, "expected": "`local` or `temporal`"},
    )
    assert str(refused.value) == (
        "KINEGRAPH_RUNNER_KIND holds what it does not take: set it to `local` or `temporal`, or "
        "unset it"
    )


def test_a_worker_told_temporal_and_no_address_is_refused_by_its_variable(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """A worker whose code can name nothing of Temporal is told to set variables, and those alone.

    Scenario: a worker is run with `KINEGRAPH_RUNNER_KIND` as `temporal` and no address told.

    Expected behavior:
    - the start is refused as `invalid_variable`, with the address's variable and its form;
    - the message names the two variables that mend it, and no argument.
    """
    monkeypatch.setattr(sys, "argv", ["worker"])
    monkeypatch.setenv(RUNNER, "temporal")
    monkeypatch.delenv(ADDRESS, raising=False)

    with pytest.raises(NotStarted) as refused:
        Worker([ORDER]).run()

    assert (refused.value.reason, refused.value.details) == (
        "invalid_variable",
        {"variable": ADDRESS, "expected": HOST_AND_PORT},
    )
    assert str(refused.value) == (
        "no address of Temporal is told: set KINEGRAPH_RUNNER_TEMPORAL_ADDRESS to a host and a "
        "port, as `127.0.0.1:7233`, or KINEGRAPH_RUNNER_KIND to `local`"
    )


def test_a_worker_for_temporal_reads_nothing_of_a_server(monkeypatch: pytest.MonkeyPatch) -> None:
    """A worker for the Temporal runner reads no server, no space and no credential (worker §5).

    Scenario: a worker is run with `KINEGRAPH_RUNNER_KIND` as `temporal` and an address of
    Temporal's; its code names what is no server's address and what is no space's name, as
    `KINEGRAPH_SERVER` and `KINEGRAPH_SPACE` do, and both of the credential's variables are set.

    Expected behavior:
    - the start is refused for none of them: Temporal is reached, and one worker of Temporal's
      serves the kind's queue until the signal.
    """
    made: list[Stood] = []
    connected = connects(monkeypatch)
    monkeypatch.setattr(temporalio.worker, "Worker", Stood(made, 1, signal.SIGTERM))
    monkeypatch.setattr(sys, "argv", ["worker"])
    for name, held in {
        RUNNER: "temporal",
        ADDRESS: "127.0.0.1:7233",
        "KINEGRAPH_SERVER": "not an address",
        "KINEGRAPH_SPACE": "Not A Space",
        "KINEGRAPH_CREDENTIAL": "",
        "KINEGRAPH_CREDENTIAL_FILE": "",
    }.items():
        monkeypatch.setenv(name, held)

    ran(Worker([ORDER], server="not an address", space="Not A Space"), signal.SIGTERM)

    assert [address for address, _ in connected] == ["127.0.0.1:7233"]
    assert [(each.options["task_queue"], each.shut) for each in made] == [("shop", True)]


@pytest.mark.parametrize("told", [{}, {RUNNER: "local"}], ids=["not-set", "local"])
def test_a_worker_for_the_local_runner_reads_and_loads_nothing_of_temporal_s(
    tmp_path: Path, told: dict[str, str]
) -> None:
    """A worker for the local runner reads no row of Temporal's, and loads none of its library.

    Scenario: a program runs a worker with `KINEGRAPH_RUNNER_KIND` not set, and as `local`, where
    the variable of each of Temporal's five rows holds what its row does not take, and
    `KINEGRAPH_SERVER` holds what is no address.

    Expected behavior:
    - the start is refused for `KINEGRAPH_SERVER`, and for none of Temporal's variables;
    - no module of Temporal's library is loaded.
    """
    rows = {ADDRESS: "no port", NAMESPACE: "", TLS: "yes", CA: "", KEY: ""}

    refused, loaded = ended(
        tmp_path, "nothing", {**told, **rows, "KINEGRAPH_SERVER": "not an address"}
    )

    [reason, details, said] = refused
    assert reason == "invalid_variable"
    assert isinstance(details, dict)
    assert details["variable"] == "KINEGRAPH_SERVER"
    assert str(said).startswith("KINEGRAPH_SERVER holds no server's address: ")
    assert not loaded


def test_the_manifests_are_written_before_the_runner_is_read(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    """With `--manifests`, the lock file is written before anything of a worker's start is judged.

    Scenario: a worker with no slot is run with `--manifests` as its last argument and
    `KINEGRAPH_RUNNER_KIND` as the name of no runner.

    Expected behavior:
    - the program ends with status 0, and writes its kinds' lock file, on one line.
    """
    monkeypatch.setattr(sys, "argv", ["worker", "--manifests"])
    monkeypatch.setenv(RUNNER, "remote")

    with pytest.raises(SystemExit) as stopped:
        Worker([ORDER], max_jobs=0).run()

    assert stopped.value.code == 0
    [line] = capsys.readouterr().out.splitlines()
    assert [(kind["kind"], kind["version"]) for kind in json.loads(line)["kinds"]] == [
        ("shop.order", "1")
    ]


@pytest.mark.parametrize(
    ("handlers", "max_jobs", "argument"), [([], 1, "handlers"), ([ORDER], 0, "max_jobs")]
)
def test_no_kind_and_no_slot_are_refused_before_the_runner_is_read(
    monkeypatch: pytest.MonkeyPatch, handlers: list[Carried], max_jobs: int, argument: str
) -> None:
    """A worker of no kind, or of no slot, is refused for that, whatever runner it is told.

    Scenario: a worker that carries no kind, and one with `max_jobs` of 0, are run with
    `KINEGRAPH_RUNNER_KIND` as the name of no runner.

    Expected behavior:
    - each is refused as `invalid_argument` of its argument, and not for the variable.
    """
    monkeypatch.setattr(sys, "argv", ["worker"])
    monkeypatch.setenv(RUNNER, "remote")

    with pytest.raises(NotStarted) as refused:
        Worker(handlers, max_jobs=max_jobs).run()

    assert (refused.value.reason, refused.value.details["argument"]) == (
        "invalid_argument",
        argument,
    )
