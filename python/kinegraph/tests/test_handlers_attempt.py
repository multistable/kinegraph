# SPDX-License-Identifier: Apache-2.0
"""One attempt at a job as a worker is handed it, and what the worker settles it with."""

import asyncio
import json
from datetime import UTC, datetime
from pathlib import Path
from typing import Annotated

import jsonschema
import pytest
from pydantic import BaseModel, ConfigDict, Field, JsonValue
from shop import Busy, same

from kinegraph import Example, Job, StatedFailure, Takes, effect
from kinegraph.runs.calls import EffectJob, SettleFailure, SettleResult

# The definitions of the worker's calls, by which a body of `settle` is judged.
CALLS = json.loads(
    (Path(__file__).parents[3] / "contracts/schemas/worker.v1.json").read_text("utf-8")
)


def settled(body: SettleResult | SettleFailure) -> dict[str, JsonValue]:
    """Returns a body of `settle` as a worker writes it, once it has passed its definition."""
    written = json.loads(body.written())
    name = "SettleResult" if isinstance(body, SettleResult) else "SettleFailure"
    jsonschema.validate(written, {**CALLS, "$ref": f"#/$defs/{name}"})
    return written


def handed(config: dict[str, JsonValue]) -> EffectJob:
    """Returns the second attempt at a job of the kind `shop.refund@1`, with its configuration."""
    return EffectJob.model_validate(
        {
            "key": "k1",
            "attempt": 2,
            "kind": "shop.refund",
            "version": "1",
            "run": "r1",
            "node": "refund",
            "tag": "t1",
            "space": "shop",
            "given": {"config": config},
            "secrets": [],
            "deadline": "2026-12-21T10:00:00Z",
            "trace": f"00-{'1' * 32}-{'2' * 16}-01",
        }
    )


class Refund(BaseModel):
    """What a refund takes, which takes no value of another type than its field's."""

    model_config = ConfigDict(extra="forbid", strict=True, use_attribute_docstrings=True)

    order_id: Annotated[str, Takes.expression]
    """The order to refund."""
    at: Annotated[datetime, Takes.expression]
    """When the order was paid."""
    lines: Annotated[list[int], Takes.expression] = Field(default_factory=list[int])
    """The cents of each line to refund."""
    limits: Annotated[dict[str, int], Takes.expression] = Field(default_factory=dict[str, int])
    """The most that each desk refunds, in cents."""
    either: Annotated[int | str, Takes.expression] = 0
    """A number or a text."""


GIVEN: dict[str, JsonValue] = {"order_id": "o1", "at": "2026-12-01T09:30:00Z"}


class Refunded(BaseModel):
    """What a refund gives."""

    model_config = ConfigDict(use_attribute_docstrings=True, serialize_by_alias=True)

    refund_id: str
    """The refund's id at the payment desk."""
    paid_at: datetime = Field(alias="paidAt")
    """When the order was paid."""


class Window(BaseModel):
    """When the payment desk opens again."""

    model_config = ConfigDict(use_attribute_docstrings=True)

    opens_at: str = Field(alias="opensAt")
    """The hour, as the desk says it."""


class Closed(StatedFailure):
    """The payment desk is closed, and says when it opens."""

    error_type = "shop.closed"
    Details = Window


# The instant of `GIVEN`, and what the handler gives for it.
PAID_AT = datetime(2026, 12, 1, 9, 30, tzinfo=UTC)
PAID = Refunded(refund_id="k1/o1", paidAt=PAID_AT)
EXAMPLES = [Example(Refund.model_validate_json(json.dumps(GIVEN)), PAID)]

# What the handler raises, which a test sets.
RAISED: list[BaseException] = []

# Whether the handler ran.
RAN: list[Refund] = []


@effect(
    "shop.refund@1",
    examples=EXAMPLES,
    failures=[Busy, Closed],
)
async def refund(job: Job, config: Refund) -> Refunded:
    """Refund an order at the shop's payment desk."""
    RAN.append(config)
    if RAISED:
        raise RAISED[0]
    return Refunded(refund_id=f"{job.key}/{config.order_id}", paidAt=config.at)


@pytest.fixture(autouse=True)
def fresh() -> None:
    """Makes the handler give a receipt, as nothing has run yet."""
    RAISED.clear()
    RAN.clear()


def test_an_attempt_that_succeeds_settles_its_result_as_the_port_writes_it() -> None:
    """An attempt whose handler gives what its port emits settles that result.

    Scenario: the second attempt at a job is handed with a configuration whose instant is
    written as JSON writes it, which a strict model takes as JSON alone, and the handler gives
    what holds a field of another name in JSON.

    Expected behavior:
    - the handler is given the job's key, and the configuration read by its model, the instant
      as one;
    - the body of `settle` holds the job's key and the attempt's number, and passes its
      definition;
    - its result is what the handler gave as the port's schema writes it, and passes that schema.
    """
    body = settled(asyncio.run(refund.attempt(handed(GIVEN))))

    (given,) = RAN
    assert given == Refund(order_id="o1", at=PAID_AT)
    result = {"refund_id": "k1/o1", "paidAt": "2026-12-01T09:30:00Z"}
    assert same(body, {"protocol": 1, "key": "k1", "attempt": 2, "result": result})
    jsonschema.validate(result, json.loads(refund.manifest())["ports"]["main"]["schema"])


def test_a_stated_failure_settles_with_its_own_error_type() -> None:
    """A failure that the handler raises of a class that states one is the attempt's failure.

    Scenario: the handler raises `Closed`, with details and a wait, and then `Busy`, with none.

    Expected behavior:
    - the first settles as `shop.closed`, with its message, its details as `Details` writes them,
      `retryable` and the wait;
    - the second as `shop.busy`, with no details and no wait;
    - each body passes its definition.
    """
    stated: list[StatedFailure] = [
        Closed(
            "closed until nine",
            retryable=True,
            details=Window(opensAt="09:00"),
            retry_after_seconds=60.5,
        ),
        Busy("busy", retryable=False),
    ]
    bodies: list[dict[str, JsonValue]] = []
    for failure in stated:
        RAISED[:] = [failure]
        bodies.append(settled(asyncio.run(refund.attempt(handed(GIVEN)))))

    closed = {
        "type": "shop.closed",
        "message": "closed until nine",
        "details": {"opensAt": "09:00"},
        "retryable": True,
        "retry_after_seconds": 60.5,
    }
    busy = {"type": "shop.busy", "message": "busy", "retryable": False}
    assert same(
        bodies,
        [
            {"protocol": 1, "key": "k1", "attempt": 2, "failure": failure}
            for failure in (closed, busy)
        ],
    )


def test_an_error_that_the_handler_does_not_state_settles_as_a_crash() -> None:
    """An error of the kind's code that states no failure fails the attempt as crashed.

    Scenario: the handler raises a `LookupError`.

    Expected behavior:
    - the attempt fails with `attempt.crashed`, which another attempt may mend;
    - its message is the error's class and text, and it has no details;
    - the body passes its definition.
    """
    RAISED[:] = [LookupError("no such order")]

    body = settled(asyncio.run(refund.attempt(handed(GIVEN))))

    failure = {
        "type": "attempt.crashed",
        "message": "LookupError: no such order",
        "retryable": True,
    }
    assert same(body, {"protocol": 1, "key": "k1", "attempt": 2, "failure": failure})


@pytest.mark.parametrize(
    ("config", "violation"),
    [
        pytest.param(
            {"at": "2026-12-01T09:30:00Z"},
            {"at": "/order_id", "expected": "Field required", "found": "missing"},
            id="missing",
        ),
        pytest.param(
            {**GIVEN, "order_id": 7},
            {"at": "/order_id", "expected": "Input should be a valid string", "found": "number"},
            id="of-another-kind",
        ),
        pytest.param(
            {**GIVEN, "at": "today"},
            {
                "at": "/at",
                "expected": "Input should be a valid datetime, input is too short",
                "found": "string",
            },
            id="not-an-instant",
        ),
        pytest.param(
            {**GIVEN, "order_id": False},
            {"at": "/order_id", "expected": "Input should be a valid string", "found": "boolean"},
            id="a-boolean",
        ),
        pytest.param(
            {**GIVEN, "note": None},
            {"at": "/note", "expected": "Extra inputs are not permitted", "found": "null"},
            id="unknown-key",
        ),
        pytest.param(
            {**GIVEN, "lines": [500, 2.5]},
            {"at": "/lines/1", "expected": "Input should be a valid integer", "found": "number"},
            id="in-a-list",
        ),
        pytest.param(
            {**GIVEN, "limits": {"desk/a~b": [1]}},
            {
                "at": "/limits/desk~1a~0b",
                "expected": "Input should be a valid integer",
                "found": "array",
            },
            id="a-key-that-a-pointer-escapes",
        ),
        pytest.param(
            {**GIVEN, "either": {}},
            {"at": "/either", "expected": "Input should be a valid integer", "found": "object"},
            id="in-a-union",
        ),
    ],
)
def test_a_configuration_that_does_not_pass_fails_the_attempt_with_its_violation(
    config: dict[str, JsonValue], violation: dict[str, str]
) -> None:
    """A configuration that its model does not take fails the attempt, and no handler runs.

    Scenario: the attempt is handed a configuration that the model refuses at one place.

    Expected behavior:
    - the attempt fails with `config.violated`, which another attempt cannot mend;
    - its details are the violation: the place as a JSON Pointer into the configuration as it
      arrived, pydantic's words for what it expected, and the kind of value found there;
    - its message names the kind and the place;
    - the body holds the job's key and the attempt's number, and passes its definition;
    - the handler does not run.
    """
    body = settled(asyncio.run(refund.attempt(handed(config))))

    failure = body["failure"]
    assert isinstance(failure, dict)
    message = failure.pop("message")
    failed = {"type": "config.violated", "details": violation, "retryable": False}
    assert same(body, {"protocol": 1, "key": "k1", "attempt": 2, "failure": failed})
    assert isinstance(message, str)
    assert message.startswith("The configuration does not pass the schema of `shop.refund@1`")
    assert message.endswith(f"at `{violation['at']}`.")
    assert not RAN


def test_a_cancelled_attempt_settles_nothing() -> None:
    """An attempt whose work is cancelled ends cancelled, and gives nothing to settle.

    Scenario: the handler waits on an event that is never set, and its attempt is cancelled
    once the handler has started.

    Expected behavior:
    - the attempt's task ends cancelled, with nothing returned.
    """

    async def cancelled() -> bool:
        started = asyncio.Event()

        @effect("shop.wait@1", examples=EXAMPLES)
        async def wait(job: Job, config: Refund) -> Refunded:
            """Wait for the desk."""
            started.set()
            await asyncio.Event().wait()
            return Refunded(refund_id=job.key, paidAt=config.at)

        task = asyncio.create_task(wait.attempt(handed(GIVEN)))
        await started.wait()
        task.cancel()
        await asyncio.wait([task])
        return task.cancelled()

    assert asyncio.run(cancelled())
