# SPDX-License-Identifier: Apache-2.0
"""What a worker's program gives where it is asked for its manifests, or refuses to start.

How a worker takes jobs and settles them is in `test_worker_served.py`.

The kinds are made of the shop's plain handler in `shop.py`, each under its own kind's name.
"""

import json
import os
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path

import pytest
from programs import environment, program
from schemas import schema, validate
from shop import EXAMPLES, plain

from kinegraph import effect, worker
from kinegraph.runs.calls import Take
from kinegraph.server import NotStarted
from kinegraph.worker import Worker

# The schema that every lock file passes.
SCHEMA = schema("lock.v1.json")

# The longest that worker §4 lets a worker go between two beats for an attempt, in seconds.
BEAT_AT_MOST = 30

# A description that holds a letter outside ASCII.
SERVED = "Serve an order at the café."

# A program that carries a kind of one handler for each argument before its last, the handler's
# description `SERVED`.
PROGRAM = f"""
import sys

from kinegraph import Job, effect
from kinegraph.worker import Worker
from shop import EXAMPLES, Order, Slip


async def served(job: Job, config: Order) -> Slip:
    \"\"\"{SERVED}\"\"\"
    return Slip(slip_id=job.key + config.order_id)


Worker([effect(kind, examples=EXAMPLES)(served) for kind in sys.argv[1:-1]]).run()
"""


def test_the_manifests_are_written_as_one_lock_file_sorted_as_text(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    """With `--manifests`, the program writes its kinds' lock file on one line, and ends.

    Scenario: a worker that carries `shop.refund@1`, `shop.order@2`, `shop.order@10` and
    `shop.order2@1`, given in no order, is run with `--manifests` as its last argument.

    Expected behavior:
    - it ends with status 0, and says nothing on standard error;
    - it writes one line, ended by a line feed, that passes the lock file's schema;
    - the kinds are sorted by kind and then by version, each compared as text, so `10` before `2`,
      and `shop.order` before `shop.order2`, which the text `kind@version` would put first;
    - each is the manifest that its kind writes.
    """
    kinds = [
        effect(kind, examples=EXAMPLES)(plain)
        for kind in ("shop.refund@1", "shop.order@2", "shop.order2@1", "shop.order@10")
    ]
    monkeypatch.setattr(sys, "argv", ["worker", "--manifests"])

    with pytest.raises(SystemExit) as ended:
        Worker(kinds).run()

    written = capsys.readouterr()
    lock = json.loads(written.out)
    assert (ended.value.code, written.err) == (0, "")
    assert written.out.count("\n") == 1
    assert written.out.endswith("\n")
    validate(lock, SCHEMA)
    assert [(kind["kind"], kind["version"]) for kind in lock["kinds"]] == [
        ("shop.order", "10"),
        ("shop.order", "2"),
        ("shop.order2", "1"),
        ("shop.refund", "1"),
    ]
    assert lock["kinds"] == [json.loads(kinds[index].manifest()) for index in (3, 1, 2, 0)]


def test_two_kinds_of_one_kind_and_version_write_no_lock_file(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    """A worker that carries one kind and version twice writes nothing, and says why.

    Scenario: a worker that carries `shop.refund@1` twice is run with `--manifests`.

    Expected behavior:
    - it ends with the reason, which names the kind;
    - it writes nothing to standard output.
    """
    kinds = [effect("shop.refund@1", examples=EXAMPLES)(plain)] * 2
    monkeypatch.setattr(sys, "argv", ["worker", "--manifests"])

    with pytest.raises(SystemExit) as ended:
        Worker(kinds).run()

    assert str(ended.value.code).startswith("`shop.refund@1` is carried by two handlers: ")
    assert capsys.readouterr().out == ""


@pytest.mark.parametrize(
    "argv",
    [
        pytest.param(["worker"], id="none"),
        pytest.param(["worker", "--manifests", "-v"], id="not-last"),
        pytest.param(["worker", "--manifests=x"], id="with-a-value"),
    ],
)
def test_a_program_not_asked_for_its_manifests_as_its_last_argument_writes_none(
    argv: list[str], monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    """Only `--manifests` as the last argument asks for the lock file; else the program is a worker.

    Scenario: a program is run, told no space, with no argument, with `--manifests` before
    another argument, and with `--manifests` that holds a value.

    Expected behavior:
    - it starts as a worker, which is refused as it is told no space;
    - it writes nothing to standard output.
    """
    monkeypatch.setattr(sys, "argv", argv)
    for name in [name for name in os.environ if name.startswith("KINEGRAPH_")]:
        monkeypatch.delenv(name)

    with pytest.raises(NotStarted) as refused:
        Worker([effect("shop.refund@1", examples=EXAMPLES)(plain)]).run()

    assert refused.value.reason == "no_space"
    assert capsys.readouterr().out == ""


@pytest.mark.parametrize(
    ("kinds", "status", "said"),
    [
        pytest.param(["shop.refund@1", "shop.order@1"], 0, b"", id="written"),
        pytest.param(["shop.refund@1", "shop.refund@1"], 1, b"is carried by two", id="twice"),
        pytest.param(["Shop.refund@1"], 1, b"NotAnEffect", id="not-worked-out"),
    ],
)
def test_the_program_writes_its_manifests_or_nothing_and_needs_nothing_it_is_told(
    kinds: list[str], status: int, said: bytes, tmp_path: Path
) -> None:
    """A program asked for its manifests writes the one line or nothing, as a process ends.

    Scenario: a program is run with `--manifests` with a server's variable that is no address, no
    space, and Python told to write Latin-1 to its streams: with two kinds, whose description holds
    a letter outside ASCII, with one kind twice, and with a kind whose name `effect` refuses.

    Expected behavior:
    - the first ends with status 0 and the lock file of its two kinds alone on standard output,
      written as UTF-8 with a bare line feed, whatever Python's streams are told;
    - the others end with status 1, write nothing to standard output, and say why on standard
      error: the kind carried twice, or the refusal of `effect` where the handler is decorated.
    """
    ran = subprocess.run(
        program(tmp_path, PROGRAM, *kinds, "--manifests"),
        capture_output=True,
        env=environment(KINEGRAPH_SERVER="not an address", PYTHONIOENCODING="latin-1"),
        check=False,
    )

    assert ran.returncode == status
    if status:
        assert (ran.stdout, said in ran.stderr) == (b"", True)
    else:
        assert (ran.stdout.count(b"\n"), ran.stdout.endswith(b"}\n"), ran.stderr) == (1, True, b"")
        assert b"\r" not in ran.stdout
        kinds_written = json.loads(ran.stdout.decode("utf-8"))["kinds"]
        assert [(kind["kind"], kind["description"]) for kind in kinds_written] == [
            ("shop.order", SERVED),
            ("shop.refund", SERVED),
        ]


@pytest.mark.parametrize(
    ("kinds", "max_jobs", "expected"),
    [
        pytest.param(1, 0, ("max_jobs", "a whole number from 1 to 100"), id="no-slot"),
        pytest.param(1, 101, ("max_jobs", "a whole number from 1 to 100"), id="101-slots"),
        pytest.param(0, 1, ("handlers", "one handler at least"), id="no-kind"),
    ],
)
def test_a_worker_of_no_kind_no_slot_or_more_than_take_asks_for_does_not_start(
    kinds: int, max_jobs: int, expected: tuple[str, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    """A worker carries a kind at least, and holds from 1 to 100 attempts at once, as `take` asks.

    Scenario: a worker of one kind is made with 0 slots, and with 101, and one of no kind with one
    slot; each is run with no argument.

    Expected behavior:
    - its start is refused as `invalid_argument`, whose details name what it was given wrongly and
      what was expected.
    """
    monkeypatch.setattr(sys, "argv", ["worker"])
    carried = [effect("shop.refund@1", examples=EXAMPLES)(plain)] * kinds

    with pytest.raises(NotStarted) as refused:
        Worker(carried, max_jobs=max_jobs).run()

    argument, wanted = expected
    assert refused.value.reason == "invalid_argument"
    assert refused.value.details == {"argument": argument, "expected": wanted}


def test_a_worker_beats_within_its_page_and_waits_as_its_module_says() -> None:
    """A worker beats every 30 seconds at least, and waits from 1 second to 30 to ask again.

    Scenario: the beat's interval and the first and last waits are read as the module states them,
    which the other worker tests make short. The beat's bound is the page's (worker §4); the waits
    are the module's own, which no page states.

    Expected behavior:
    - the beat's interval is 30 seconds at most, as worker §4 asks;
    - the first wait is 1 second, and the last 30, as the module says.
    """
    stated = vars(worker)

    assert stated["_BEAT_SECONDS"] <= BEAT_AT_MOST
    assert (stated["_FIRST_WAIT"], stated["_LAST_WAIT"]) == (1.0, 30.0)


@dataclass(frozen=True)
class Interval:
    """A field's bound in the form of an interval, as pydantic may hold one, a side unset."""

    ge: int | None = None
    le: float | None = None


@pytest.mark.parametrize(
    ("field", "metadata"),
    [
        pytest.param("build", None, id="no-bound"),
        pytest.param("max_jobs", [Interval(ge=1)], id="least-alone"),
        pytest.param("max_jobs", [Interval(ge=1), Interval(le=1.5)], id="most-not-whole"),
    ],
)
def test_a_field_of_take_with_no_whole_least_and_most_is_refused_where_it_is_read(
    field: str, metadata: list[Interval] | None, monkeypatch: pytest.MonkeyPatch
) -> None:
    """A field whose model states no whole least and most fails where its bounds are read.

    Scenario: the bounds of a field of `take` are read where the field has none, where its model
    holds an interval with no most, and where its most is not a whole number.

    Expected behavior:
    - a `TypeError` names the field, and no bound is given back.
    """
    if metadata is not None:
        monkeypatch.setattr(Take.model_fields[field], "metadata", metadata)

    with pytest.raises(TypeError) as refused:
        vars(worker)["_bounds"](field)

    assert str(refused.value) == (
        f"`Take.{field}` states no whole least and most, as `ge` and `le`, for the worker"
    )
