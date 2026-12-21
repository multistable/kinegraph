# SPDX-License-Identifier: Apache-2.0
"""One attempt at a job as a worker is handed it, and what the worker settles it with."""

import asyncio
import json
import math
from collections.abc import Callable
from datetime import UTC, datetime
from pathlib import Path

import pytest
from pydantic import BaseModel, ConfigDict, Field, JsonValue
from schemas import validate
from shop import GIVEN, Busy, Keyed, Refund, Slip, handed, same, settled

from kinegraph import Example, Job, StatedFailure, effect
from kinegraph.runs.secret import NotInForm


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


class Untyped(StatedFailure):
    """A failure whose class names no error type."""


class UnreadError(Exception):
    """An error whose text cannot be read."""

    def __str__(self) -> str:
        """Fails to say the error."""
        why = "no text"
        raise RuntimeError(why)


class Weighed(BaseModel):
    """What a weighing gives."""

    model_config = ConfigDict(use_attribute_docstrings=True)

    grams: float
    """The parcel's weight."""
    scale: str
    """The scale that weighed it."""


# The instant of `GIVEN`, and what the handler gives for it.
PAID_AT = datetime(2026, 12, 1, 9, 30, tzinfo=UTC)
PAID = Refunded(refund_id="k1/o1", paidAt=PAID_AT)
CONFIG = Refund.model_validate_json(json.dumps(GIVEN))
EXAMPLES = [Example(CONFIG, PAID)]

# The words that close a message of the model library, which name its version.
LINK = "\n    For further information visit"

# What the handler raises, which a test sets.
RAISED: list[BaseException] = []

# Whether the handler ran.
RAN: list[Refund] = []
# The jobs that the handler was handed.
HANDED: list[Job] = []


@effect(
    "shop.refund@1",
    examples=EXAMPLES,
    failures=[Busy, Closed],
)
async def refund(job: Job, config: Refund) -> Refunded:
    """Refund an order at the shop's payment desk."""
    HANDED.append(job)
    RAN.append(config)
    if RAISED:
        raise RAISED[0]
    return Refunded(refund_id=f"{job.key}/{config.order_id}", paidAt=config.at)


# What the weighing gives, which a test sets.
WEIGHED: list[Weighed] = []


@effect("shop.weigh@1", examples=[Example(CONFIG, Weighed(grams=1.0, scale="s1"))])
async def weigh(_job: Job, _config: Refund) -> Weighed:
    """Weigh an order's parcel."""
    return WEIGHED[0]


@pytest.fixture(autouse=True)
def fresh() -> None:
    """Makes the handler give a receipt, as nothing has run yet."""
    RAISED.clear()
    HANDED.clear()
    RAN.clear()
    WEIGHED.clear()


def crashed(body: dict[str, JsonValue]) -> str:
    """Returns the message of a body that fails its attempt as crashed, once the rest is judged.

    The body holds the job's key and the attempt's number, and passes its definition. A message
    of the model library closes with a link to its pages, of its version, which is cut off.
    """
    written = settled(body)
    failure = written["failure"]
    assert isinstance(failure, dict)
    message = failure.pop("message")
    crash = {"type": "attempt.crashed", "retryable": True}
    assert same(written, {"protocol": 1, "key": "k1", "attempt": 2, "failure": crash})
    assert isinstance(message, str)
    return message.split(LINK)[0]


def test_an_attempt_that_succeeds_settles_its_result_as_the_port_writes_it() -> None:
    """An attempt whose handler gives what its port emits settles that result.

    Scenario: the second attempt at a job is handed with a configuration whose instant is
    written as JSON writes it, which a strict model takes as JSON alone, and the handler gives
    what holds a field of another name in JSON.

    Expected behavior:
    - the handler is given the job's key and the trace that it was handed under, and the
      configuration read by its model, the instant as one;
    - the body of `settle` holds the job's key and the attempt's number, and passes its
      definition;
    - its result is what the handler gave as the port's schema writes it, and passes that schema.
    """
    body = settled(asyncio.run(refund.attempt(handed(GIVEN))))

    (given,) = RAN
    (job,) = HANDED
    assert job == Job(key="k1", trace=f"00-{'1' * 32}-{'2' * 16}-01")
    assert given == Refund(order_id="o1", at=PAID_AT)
    result = {"refund_id": "k1/o1", "paidAt": "2026-12-01T09:30:00Z"}
    assert same(body, {"protocol": 1, "key": "k1", "attempt": 2, "result": result})
    validate(result, json.loads(refund.manifest())["ports"]["main"]["schema"])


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


@pytest.mark.parametrize(
    ("raised", "said"),
    [
        pytest.param(LookupError("no such order"), "LookupError: no such order", id="of-the-code"),
        pytest.param(
            ExceptionGroup("calls", [Busy("busy", retryable=False)]),
            "ExceptionGroup: calls (1 sub-exception)",
            id="a-stated-failure-in-a-group",
        ),
        pytest.param(
            Busy("busy", retryable=True, retry_after_seconds=-1),
            (
                "pydantic_core._pydantic_core.ValidationError: 1 validation error for Failure\n"
                "retry_after_seconds\n  Input should be greater than or equal to 0 "
                "[type=greater_than_equal, input_value=-1, input_type=int]"
            ),
            id="a-stated-failure-whose-wait-is-negative",
        ),
        pytest.param(
            Untyped("untyped", retryable=False),
            "AttributeError: 'Untyped' object has no attribute 'error_type'",
            id="a-stated-failure-of-no-type",
        ),
        pytest.param(
            UnreadError(),
            f"{__name__}.UnreadError: <exception str() failed>",
            id="a-text-that-cannot-be-read",
        ),
        pytest.param(
            LookupError("no order \udc80"),
            "LookupError: no order \\udc80",
            id="a-text-that-utf-8-cannot-write",
        ),
        pytest.param(
            LookupError("no order\n\n"),
            "LookupError: no order\n\n",
            id="a-text-that-ends-its-lines",
        ),
    ],
)
def test_an_error_that_gives_no_body_of_its_own_settles_as_a_crash(
    raised: Exception, said: str
) -> None:
    """An error that the handler raises and that no body of its own holds fails it as crashed.

    Scenario: the handler raises an error that states no failure, a stated failure inside an
    exception group, a stated failure that the library's models refuse, an error whose text
    cannot be read or written as it is, or one whose text ends with line feeds.

    Expected behavior:
    - the attempt fails with `attempt.crashed`, which another attempt may mend, and no details;
    - its message is the error's class and text, as a traceback says them: the model library's
      words for what it refused, `<exception str() failed>` for a text that cannot be read, a
      lone surrogate's escape, and the line feeds that end the text, where a secret's value may
      end;
    - the body passes its definition.
    """
    RAISED[:] = [raised]

    assert crashed(asyncio.run(refund.attempt(handed(GIVEN)))) == said


@pytest.mark.parametrize(
    ("weighed", "said"),
    [
        pytest.param(
            Weighed(grams=math.inf, scale="s1"),
            (
                "pydantic_core._pydantic_core.ValidationError: 1 validation error for "
                "SettleResult\nresult.dict.grams.float\n  Input should be a finite number "
                "[type=finite_number, input_value=inf, input_type=float]"
            ),
            id="a-number-that-json-does-not-write",
        ),
        pytest.param(
            Weighed(grams=1.0, scale="s\udc80"),
            (
                "pydantic_core._pydantic_core.PydanticSerializationError: Error serializing to "
                "JSON: UnicodeEncodeError: 'utf-8' codec can't encode character '\\udc80' in "
                "position 1: surrogates not allowed"
            ),
            id="a-text-that-utf-8-cannot-write",
        ),
    ],
)
def test_a_result_that_cannot_be_settled_fails_the_attempt_as_crashed(
    weighed: Weighed, said: str
) -> None:
    """A result that the library cannot settle fails its attempt as crashed.

    Scenario: the handler gives what holds a number that JSON does not write, or a text that
    UTF-8 does not write.

    Expected behavior:
    - the attempt fails with `attempt.crashed`, and its message is what refused the result;
    - the body passes its definition.
    """
    WEIGHED[:] = [weighed]

    assert crashed(asyncio.run(weigh.attempt(handed(GIVEN)))) == said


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


# The keys that the call to the desk was given, and the error that it raises, which a test sets.
KEYS: list[str] = []
FAILED: list[Exception] = []


@effect(
    "shop.call@1",
    examples=[Example(Keyed(order_id="o1", key="an-invented-key"), Slip(slip_id="o1"))],
    failures=[Busy],
)
async def call(_job: Job, config: Keyed) -> Slip:
    """Call the desk with its key, and give back what it says."""
    KEYS.append(config.key)
    if FAILED:
        raise FAILED[0]
    return Slip(slip_id=f"{config.order_id} with {config.key}")


def keyed(
    tmp_path: Path, value: str | None, at: str = "/key"
) -> Callable[[], dict[str, JsonValue]]:
    """Returns an attempt at a call whose key is the secret `desk_key`, which holds the value."""
    KEYS.clear()
    FAILED.clear()
    (tmp_path / "shop").mkdir()
    if value is not None:
        (tmp_path / "shop" / "desk_key").write_text(value)
    job = handed({"order_id": "o1", "key": None}, ("desk_key", at))
    return lambda: asyncio.run(call.attempt(job, secrets=tmp_path))


@pytest.mark.parametrize(
    ("failed", "left"),
    [
        pytest.param(None, {"result": {"slip_id": "o1 with [withheld]"}}, id="result"),
        pytest.param(
            LookupError("refused an-invented-key"),
            {"failure": {"type": "attempt.crashed", "message": "LookupError: refused [withheld]"}},
            id="crash",
        ),
    ],
)
def test_a_secret_is_put_in_and_withheld_from_what_the_attempt_settles(
    tmp_path: Path, failed: Exception | None, left: dict[str, JsonValue]
) -> None:
    """A secret's value is read from its file, given to the code, and withheld from the body.

    Scenario: the desk's key is a file of the folder of secrets, ended by a line feed; the call
    gives back a slip that holds it, or raises an error whose text holds it.

    Expected behavior:
    - the code is given the key, without its line ending;
    - the body holds `[withheld]` where the key stood, and passes its definition.
    """
    attempt = keyed(tmp_path, "an-invented-key\n")
    FAILED[:] = [] if failed is None else [failed]

    body = settled(attempt())

    assert KEYS == ["an-invented-key"]
    for part, expected in left.items():
        held = body[part]
        assert isinstance(held, dict)
        assert isinstance(expected, dict)
        assert {name: held[name] for name in expected} == expected


def test_a_failure_whose_type_holds_a_secret_leaves_withheld_and_unjudged(tmp_path: Path) -> None:
    """Withholding is the last thing done to a body, which is not judged again.

    Scenario: the desk's key is `shop.busy`, and the call fails with `shop.busy`.

    Expected behavior:
    - the failure's type is `[withheld]`, which its definition refuses, and the body is given back
      as it is.
    """
    attempt = keyed(tmp_path, "shop.busy")
    FAILED[:] = [Busy("busy", retryable=True)]

    body = attempt()

    assert body["failure"] == {"type": "[withheld]", "message": "busy", "retryable": True}


def test_a_secret_with_no_value_fails_the_attempt_and_runs_no_code(tmp_path: Path) -> None:
    """A secret whose file is missing fails the attempt with `secret.not_found`, before any code.

    Scenario: the folder of the space holds no file of the desk's key.

    Expected behavior:
    - the attempt fails with `secret.not_found`, which another attempt may not mend, naming the
      secret and what was not found, and its body passes its definition;
    - the call is not made.
    """
    body = settled(keyed(tmp_path, None)())

    message = (
        "No value of the secret `desk_key` is found: the space's folder holds no file of its "
        "name to read."
    )
    failure = {
        "type": "secret.not_found",
        "message": message,
        "details": {"name": "desk_key", "what": "file"},
        "retryable": False,
    }
    assert same(body, {"protocol": 1, "key": "k1", "attempt": 2, "failure": failure})
    assert KEYS == []


def test_a_configuration_refused_with_its_secret_in_fails_as_violated(tmp_path: Path) -> None:
    """The configuration is judged by its model once its secrets are in.

    Scenario: the desk's key is five characters, and the model asks for eight.

    Expected behavior:
    - the attempt fails with `config.violated`, at the key, and the call is not made.
    """
    body = settled(keyed(tmp_path, "short")())

    failure = body["failure"]
    assert isinstance(failure, dict)
    assert (failure["type"], failure["details"]) == (
        "config.violated",
        {"at": "/key", "expected": "String should have at least 8 characters", "found": "string"},
    )
    assert KEYS == []


def test_a_read_at_no_null_position_is_not_a_job_and_runs_no_code(tmp_path: Path) -> None:
    """A job whose read names no position that holds null is refused, and gives no body.

    Scenario: the read names `/order_id`, which holds the order.

    Expected behavior:
    - the attempt raises `NotInForm`, and the call is not made.
    """
    attempt = keyed(tmp_path, "an-invented-key", "/order_id")

    with pytest.raises(NotInForm):
        attempt()

    assert KEYS == []
