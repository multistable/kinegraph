# SPDX-License-Identifier: Apache-2.0
"""The tests of what the program of a mounted process refuses before its work is run.

Each runs the program of `packing.py` over a history that the test writes, with no server, as
`histories.py` says. Its work emits at once, so a program that sends no emission has not run it.
"""

import asyncio
from typing import TYPE_CHECKING

import pytest
from histories import ENDS, FAILS, History, asked, crashed, ended, said
from packing import Order, packs
from temporal import argument, value
from temporalio.api.common.v1 import Payload
from temporalio.common import RawValue
from temporalio.exceptions import ApplicationError

from kinegraph.sdk.temporal.mounted import mounted

if TYPE_CHECKING:
    from pydantic import JsonValue


def test_a_configuration_that_its_model_refuses_ends_the_program_as_given_violated() -> None:
    """A configuration that the author's model refuses is said as an attempt says it, and not run.

    Scenario: the configuration's `order_id` is a number, and the model takes a text.

    Expected behavior:
    - the program says that it ended with `given.violated`, which another attempt may mend;
    - its message names the kind, what was expected and the place, and its details are the
      violation, whose place is counted from `given`;
    - the work is not run, and the program itself ends with nothing.
    """
    config: JsonValue = {"order_id": 7, "due": "2027-01-01T10:00:00Z", "work": "packs"}
    history = History(asked(packs, given={"config": config})).says(1).task(ENDS)

    failure = ended(
        type="given.violated",
        message=(
            "The configuration is refused by the model of `shop.pack@1`: Input should be a valid "
            "string, at `/config/order_id`."
        ),
        details={
            "at": "/config/order_id",
            "expected": "Input should be a valid string",
            "found": "number",
        },
        retryable=True,
    )
    assert said(history) == [failure]


def test_a_configuration_that_reads_a_secret_ends_the_program_with_secret_not_found() -> None:
    """A program finds no secret's value, and says so of the first that its configuration reads.

    Scenario: the configuration reads two secrets, `shop_key` and `desk_key`.

    Expected behavior:
    - the program says that it ended with `secret.not_found`, which another attempt does not mend,
      with the name of the first and `folder` as what was not found;
    - its message says what the author does;
    - the work is not run, and the program itself ends with nothing.
    """
    reads: JsonValue = [{"name": "shop_key", "at": "/key"}, {"name": "desk_key", "at": "/desk"}]
    history = History(asked(packs, secrets=reads)).says(1).task(ENDS)

    failure = ended(
        type="secret.not_found",
        message=(
            "No value of the secret `shop_key` is found: the program of a mounted process is given "
            "no secret's value, which would stand in Temporal's history. Do the work that needs "
            "one in an activity, and take the read out of the node's `with`."
        ),
        details={"name": "shop_key", "what": "folder"},
        retryable=False,
    )
    assert said(history) == [failure]


def test_a_program_that_continued_as_new_ends_as_crashed() -> None:
    """A program that continued as new says that it crashed, and its work is not run.

    Scenario: the history opens with a start that continues another execution of the program.

    Expected behavior:
    - the program says that it ended with `attempt.crashed`, and its message names
      `continue_as_new`, says why, and what the author does;
    - the work is not run, and the program itself ends with nothing.
    """
    history = History(asked(packs), continued="execution-0").says(1).task(ENDS)

    why = (
        "The program called `continue_as_new`, and the numbers of its emissions would begin again "
        "at 1: keep the work of a mounted process within one execution of its program."
    )
    assert said(history) == [crashed(why)]


def without(member: str) -> RawValue:
    """Returns the argument that the runner starts a program with, without one of its members."""
    handed = value(asked(packs))
    assert isinstance(handed, dict)
    return argument({name: held for name, held in handed.items() if name != member})


@pytest.mark.parametrize(
    "given",
    [
        pytest.param(RawValue(Payload(metadata={"encoding": b"json/plain"}, data=b"{")), id="cut"),
        pytest.param(
            RawValue(Payload(metadata={"encoding": b"json/plain"}, data=b"[]")), id="a-list"
        ),
        pytest.param(argument({"key": "k1"}), id="an-object-of-no-run"),
        pytest.param(without("node"), id="a-job-of-no-node"),
        pytest.param(without("tag"), id="a-job-of-no-tag"),
        pytest.param(asked(packs, node=7), id="a-node-that-is-no-text"),
        pytest.param(asked(packs, tag=7), id="a-tag-that-is-no-text"),
        pytest.param(
            RawValue(Payload(metadata={"encoding": b"json/other"}, data=asked(packs).payload.data)),
            id="not-plain-json",
        ),
        pytest.param(RawValue(Payload(metadata={"encoding": b"binary/null"})), id="nothing"),
    ],
)
def test_a_program_whose_argument_is_no_job_fails_and_says_nothing(given: RawValue) -> None:
    """A program whose argument is no job of a mounted process fails at once, and tells no run.

    Scenario: the program is started with a text that is cut, a list, an object that names no run,
    a job without its node or its tag, or with either as a number, a job in another encoding than
    plain JSON, or nothing.

    Expected behavior:
    - the program sends no signal;
    - it is the program that fails, and not its task, which Temporal would try again without end;
    - the failure asks that the program not be started again, and holds nothing of the argument.
    """
    history = History(given).task(FAILS)

    assert said(history) == []
    with pytest.raises(ApplicationError) as failed:
        asyncio.run(mounted(given, Order, packs))
    assert failed.value.non_retryable
    assert failed.value.message == (
        "the program's argument is no job of a mounted process: the Temporal runner starts the "
        "program, with one JSON object in plain JSON (temporal §6)"
    )
