# SPDX-License-Identifier: Apache-2.0
"""What a worker's program gives where it is asked for its manifests, or refuses to start.

How a worker takes jobs and settles them is in `test_worker_served.py`.

The kinds are made of the shop's plain handler in `shop.py`, each under its own kind's name.
"""

import json
import os
import subprocess
import sys
from pathlib import Path

import jsonschema
import pytest
from shop import EXAMPLES, plain

from kinegraph import effect
from kinegraph.server import NotStarted
from kinegraph.worker import Worker

# The schema that every lock file passes.
SCHEMA = json.loads(
    (Path(__file__).parents[3] / "contracts/schemas/lock.v1.json").read_text("utf-8")
)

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
    jsonschema.validate(lock, SCHEMA)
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
    program = tmp_path / "worker.py"
    program.write_text(PROGRAM, encoding="utf-8")
    tests = Path(__file__).parent
    environ = {
        **{name: value for name, value in os.environ.items() if not name.startswith("KINEGRAPH_")},
        "KINEGRAPH_SERVER": "not an address",
        "PYTHONIOENCODING": "latin-1",
        "PYTHONPATH": os.pathsep.join([str(tests / "aids"), str(tests.parent / "src")]),
    }

    ran = subprocess.run(
        [sys.executable, str(program), *kinds, "--manifests"],
        capture_output=True,
        env=environ,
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


@pytest.mark.parametrize("max_jobs", [0, 101])
def test_a_worker_of_no_slot_or_more_than_take_asks_for_does_not_start(
    max_jobs: int, monkeypatch: pytest.MonkeyPatch
) -> None:
    """A worker holds from 1 to 100 attempts at once, as a `take` asks for.

    Scenario: a worker is made with 0 slots, and with 101, and run with no argument.

    Expected behavior:
    - its start is refused as `invalid_argument`, whose details name `max_jobs`.
    """
    monkeypatch.setattr(sys, "argv", ["worker"])

    with pytest.raises(NotStarted) as refused:
        Worker([effect("shop.refund@1", examples=EXAMPLES)(plain)], max_jobs=max_jobs).run()

    assert refused.value.reason == "invalid_argument"
    assert refused.value.details == {
        "argument": "max_jobs",
        "expected": "a whole number from 1 to 100",
    }
