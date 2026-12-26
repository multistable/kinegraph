# SPDX-License-Identifier: Apache-2.0
"""What a worker's program gives where it is asked for its manifests, or refuses to start.

Here too is where a worker finds its jobs' secrets, and how it reads a job that is not in form.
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
from desk import ACCEPTED, Desk, unjudged
from jobs import ENDING, by_call, calls, job, jobs
from programs import environment, program
from pydantic import JsonValue
from schemas import schema, validate
from shop import EXAMPLES, ORDER, Keyed, Slip, plain

from kinegraph import Example, Job, NotServed, effect, server, serving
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
    ("kinds", "max_jobs", "expected", "message"),
    [
        pytest.param(
            1,
            0,
            ("max_jobs", "a whole number from 1 to 100"),
            "`max_jobs` is 0: name a whole number from 1 to 100",
            id="no-slot",
        ),
        pytest.param(
            1,
            101,
            ("max_jobs", "a whole number from 1 to 100"),
            "`max_jobs` is 101: name a whole number from 1 to 100",
            id="101-slots",
        ),
        pytest.param(
            0,
            1,
            ("handlers", "one kind at least"),
            "the worker carries no kind: give it one kind at least",
            id="no-kind",
        ),
    ],
)
def test_a_worker_of_no_kind_no_slot_or_more_than_take_asks_for_does_not_start(
    kinds: int,
    max_jobs: int,
    expected: tuple[str, str],
    message: str,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """A worker carries a kind at least, and holds from 1 to 100 attempts at once, as `take` asks.

    Scenario: a worker of one kind is made with 0 slots, and with 101, and one of no kind with one
    slot; each is run with no argument.

    Expected behavior:
    - its start is refused as `invalid_argument`, whose details name what it was given wrongly and
      what was expected, and whose message says what is wrong and what to set, in the words of
      the Rust worker's.
    """
    monkeypatch.setattr(sys, "argv", ["worker"])
    carried = [effect("shop.refund@1", examples=EXAMPLES)(plain)] * kinds

    with pytest.raises(NotStarted) as refused:
        Worker(carried, max_jobs=max_jobs).run()

    argument, wanted = expected
    assert (refused.value.reason, str(refused.value)) == ("invalid_argument", message)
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
    stated = vars(serving)
    waits = vars(server)

    assert stated["_BEAT_SECONDS"] <= BEAT_AT_MOST
    assert (waits["_FIRST_WAIT"], waits["_LAST_WAIT"]) == (1.0, 30.0)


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
        vars(serving)["_bounds"](field)

    assert str(refused.value) == (
        f"`Take.{field}` states no whole least and most, as `ge` and `le`, for the worker"
    )


@effect(
    "shop.call@1",
    examples=[Example(Keyed(order_id="o1", key="an-invented-key"), Slip(slip_id="o1"))],
)
async def call(_job: Job, config: Keyed) -> Slip:
    """Call the desk with its key, in the folder `elsewhere`, and give back what it says."""
    os.chdir("elsewhere")
    return Slip(slip_id=f"{config.order_id} with {config.key}")


# What a job of `shop.call@1` is given, and the read of its key.
KEYED: dict[str, JsonValue] = {"order_id": "o1", "key": None}
DESK_KEY = ("desk_key", "/key")


@pytest.mark.parametrize(
    ("named", "settled"),
    [
        pytest.param("secrets", {"result": {"slip_id": "o1 with [withheld]"}}, id="relative"),
        pytest.param(None, {"failure": {"name": "desk_key", "what": "folder"}}, id="unset"),
        pytest.param("", {"failure": {"name": "desk_key", "what": "folder"}}, id="empty"),
    ],
)
def test_a_worker_finds_its_secrets_under_the_folder_that_its_variable_names(
    desk: Desk,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    named: str | None,
    settled: dict[str, JsonValue],
) -> None:
    """A worker finds its secrets under the folder that `KINEGRAPH_SECRETS` names at its start.

    Scenario: the program starts in a folder that holds `secrets/shop/desk_key`, with the
    variable naming `secrets`, unset or empty; it is handed two jobs of a call, each reading the
    key, and each call moves the program to another folder.

    Expected behavior:
    - with the variable named, both attempts find the key, the second from the other folder, and
      each result holds `[withheld]` where the key stood;
    - with it unset or empty, each fails with `secret.not_found`, saying `folder`.
    """
    (tmp_path / "secrets" / "shop").mkdir(parents=True)
    (tmp_path / "secrets" / "shop" / "desk_key").write_text("an-invented-key")
    (tmp_path / "elsewhere" / "elsewhere").mkdir(parents=True)
    monkeypatch.chdir(tmp_path)
    monkeypatch.setattr(sys, "argv", ["worker"])
    if named is None:
        monkeypatch.delenv("KINEGRAPH_SECRETS", raising=False)
    else:
        monkeypatch.setenv("KINEGRAPH_SECRETS", named)
    handed = [job(key, "shop.call@1", config=KEYED, reads=[DESK_KEY]) for key in ("k1", "k2")]
    desk.replies += by_call(
        take=[jobs(handed[0]), jobs(handed[1]), ENDING], settle=[ACCEPTED, ACCEPTED]
    )

    with pytest.raises(NotServed):
        Worker([call], server=desk.address, space="shop").run()

    asked = calls(desk)
    assert [name for name, _ in asked] == ["take", "settle", "take", "settle", "take"]
    bodies = [body for name, body in asked if name == "settle"]
    for body in bodies:
        assert isinstance(body, dict)
        if "result" in settled:
            assert body["result"] == settled["result"]
        else:
            failure = body["failure"]
            assert isinstance(failure, dict)
            assert (failure["type"], failure["details"]) == ("secret.not_found", settled["failure"])


@pytest.mark.parametrize(
    ("read", "in_schema"),
    [
        pytest.param(("desk_key", "/order_id"), True, id="not-null"),
        pytest.param(("../secrets/shop/desk_key", "/key"), False, id="name-of-no-form"),
    ],
)
def test_a_job_whose_read_is_not_in_form_ends_the_worker_as_a_reply_not_read(
    desk: Desk,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    *,
    read: tuple[str, str],
    in_schema: bool,
) -> None:
    """A job whose read names no null position, or a name of no form, is refused as unread.

    Scenario: the key's file is there; a worker is handed a job whose read names the order, which
    holds text, or one whose secret's name leads out of the space's folder, which the schema of
    `take`'s reply refuses, so the test server serves that reply unjudged.

    Expected behavior:
    - the worker ends with `NotServed`, as a reply that is not read, whose status is the plain
      number 200: nothing is settled, and the call is not made, so no file is read.
    """
    (tmp_path / "shop").mkdir()
    (tmp_path / "shop" / "desk_key").write_text("an-invented-key")
    monkeypatch.setenv("KINEGRAPH_SECRETS", str(tmp_path))
    monkeypatch.setattr(sys, "argv", ["worker"])
    handed = jobs(job("k1", "shop.call@1", config=KEYED, reads=[read]))
    desk.replies += by_call(take=[handed if in_schema else unjudged(handed), ENDING])

    with pytest.raises(NotServed) as ended:
        Worker([call], server=desk.address, space="shop").run()

    assert (ended.value.code, ended.value.reason) == ("generic", "reply_unread")
    assert ended.value.details == {"status": 200}
    assert type(ended.value.details["status"]) is int
    assert [name for name, _ in calls(desk)] == ["take"]


def test_a_job_whose_connection_is_null_is_done_as_one_that_names_none(
    desk: Desk, monkeypatch: pytest.MonkeyPatch
) -> None:
    """A job whose connection is null is done as one that names none, as the reader takes null.

    Scenario: a worker that carries `shop.order@1` is handed a job whose `connection` is null,
    which the schema of `take`'s reply refuses, so the test server serves that reply unjudged; the
    settlement is answered `accepted`.

    Expected behavior:
    - the attempt is settled with what the handler gave, and the worker takes again.
    """
    monkeypatch.setattr(sys, "argv", ["worker"])
    handed = {**job("k1"), "connection": None}
    desk.replies += by_call(take=[unjudged(jobs(handed)), ENDING], settle=[ACCEPTED])

    with pytest.raises(NotServed):
        Worker([ORDER], server=desk.address, space="shop").run()

    asked = calls(desk)
    assert [name for name, _ in asked] == ["take", "settle", "take"]
    assert asked[1][1] == {"protocol": 1, "key": "k1", "attempt": 1, "result": {"slip_id": "k1o1"}}


@pytest.mark.parametrize(
    ("named", "starts"),
    [
        pytest.param("/run/secrets", True, id="absolute"),
        pytest.param("secrets", False, id="relative"),
    ],
)
def test_the_folder_of_secrets_is_named_from_the_folder_that_the_program_runs_in(
    desk: Desk, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, *, named: str, starts: bool
) -> None:
    """The folder that the program runs in is read for a relative `KINEGRAPH_SECRETS` alone.

    Scenario: the program runs in a folder that is then removed, so that it cannot be read, and
    the variable names an absolute path, or a relative one; the test server ends the worker at
    its first `take`.

    Expected behavior:
    - absolute, the worker starts, and asks its `take`;
    - relative, the start raises Python's own `OSError`, and nothing is asked.
    """
    gone = tmp_path / "gone"
    gone.mkdir()
    monkeypatch.chdir(gone)
    gone.rmdir()
    monkeypatch.setattr(sys, "argv", ["worker"])
    monkeypatch.setenv("KINEGRAPH_SECRETS", named)
    desk.replies += by_call(take=[ENDING])

    with pytest.raises(NotServed if starts else OSError):
        Worker([ORDER], server=desk.address, space="shop").run()

    assert [name for name, _ in calls(desk)] == (["take"] if starts else [])
