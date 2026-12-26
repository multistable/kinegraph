# SPDX-License-Identifier: Apache-2.0
"""One attempt at a job as a worker is handed it, and what the worker settles it with."""

import asyncio
import json
import math
from datetime import UTC, datetime

import pytest
from pydantic import BaseModel, ConfigDict, Field, JsonValue
from schemas import validate
from shop import GIVEN, Busy, Closed, Reimbursed, Reimbursement, Window, handed, same, settled

from kinegraph import Example, Job, StatedFailure, effect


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


class Copied(Reimbursement):
    """What a reimbursement takes, with the copies of its slip."""

    copies: int = Field(default=1, json_schema_extra={"minimum": 1})
    """How many copies of the slip are printed, which the schema states and the type does not."""


# The instant of `GIVEN`, and what the handler gives for it.
PAID_AT = datetime(2026, 12, 1, 9, 30, tzinfo=UTC)
PAID = Reimbursed(reimbursement_id="k1/o1", paidAt=PAID_AT)
CONFIG = Reimbursement.model_validate_json(json.dumps(GIVEN))
EXAMPLES = [Example(CONFIG, PAID)]

# The words that close a message of the model library, which name its version.
LINK = "\n    For further information visit"

# What the handler raises, which a test sets.
RAISED: list[BaseException] = []

# Whether the handler ran.
RAN: list[Reimbursement] = []
# The jobs that the handler was handed.
HANDED: list[Job] = []


@effect(
    "shop.reimburse@1",
    examples=EXAMPLES,
    failures=[Busy, Closed],
)
async def reimburse(job: Job, config: Reimbursement) -> Reimbursed:
    """Reimburse an order at the shop's payment desk."""
    HANDED.append(job)
    RAN.append(config)
    if RAISED:
        raise RAISED[0]
    return Reimbursed(reimbursement_id=f"{job.key}/{config.order_id}", paidAt=config.paid_at)


# What the weighing gives, which a test sets.
WEIGHED: list[Weighed] = []


@effect("shop.weigh@1", examples=[Example(CONFIG, Weighed(grams=1.0, scale="s1"))])
async def weigh(_job: Job, _config: Reimbursement) -> Weighed:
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
    body = settled(asyncio.run(reimburse.attempt(handed(GIVEN))))

    (given,) = RAN
    (job,) = HANDED
    assert job == Job(key="k1", trace=f"00-{'1' * 32}-{'2' * 16}-01")
    assert given == Reimbursement(order_id="o1", paid_at=PAID_AT)
    result = {"reimbursement_id": "k1/o1", "paidAt": "2026-12-01T09:30:00Z"}
    assert same(body, {"protocol": 1, "key": "k1", "attempt": 2, "result": result})
    validate(result, json.loads(reimburse.manifest())["ports"]["main"]["schema"])


def test_a_configuration_is_held_to_what_its_type_reads_and_to_no_keyword_beyond() -> None:
    """The library holds a filled configuration to its kind's own type, and to no schema.

    Scenario: the kind's schema states that `copies` is at least 1, which its type `int` does not
    hold, and the attempt is handed a configuration whose `copies` is 0.

    Expected behavior:
    - the kind's schema states the keyword;
    - the attempt runs the handler with the 0, and settles its result.
    """
    printed: list[int] = []
    example = Example(Copied.model_validate_json(json.dumps(GIVEN)), PAID)

    @effect("shop.reprint@1", examples=[example])
    async def reprint(job: Job, config: Copied) -> Reimbursed:
        """Reimburse an order, and print its slip as many times as its configuration says."""
        printed.append(config.copies)
        return Reimbursed(reimbursement_id=f"{job.key}/{config.order_id}", paidAt=config.paid_at)

    stated = json.loads(reprint.manifest())["config"]["properties"]["copies"]
    assert stated["minimum"] == 1

    body = settled(asyncio.run(reprint.attempt(handed({**GIVEN, "copies": 0}))))

    assert body["result"] == {"reimbursement_id": "k1/o1", "paidAt": "2026-12-01T09:30:00Z"}
    assert printed == [0]


def test_a_handler_is_handed_the_trace_of_its_own_attempt() -> None:
    """Each attempt hands its handler the trace that the runner asked for that attempt under.

    Scenario: two attempts at a job are handed one after the other, each under a trace of its
    own, neither the one that the tests' jobs carry.

    Expected behavior:
    - the handler is handed two jobs, the first with the first attempt's trace and the second
      with the second's.
    """
    traces = [f"00-{'a' * 32}-{'b' * 16}-01", f"00-{'c' * 32}-{'d' * 16}-00"]

    for trace in traces:
        asyncio.run(reimburse.attempt(handed(GIVEN).model_copy(update={"trace": trace})))

    first, second = HANDED
    assert first == Job(key="k1", trace=traces[0])
    assert second == Job(key="k1", trace=traces[1])


def test_a_raised_stated_failure_settles_with_its_own_error_type() -> None:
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
        bodies.append(settled(asyncio.run(reimburse.attempt(handed(GIVEN)))))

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
            Busy("busy", retryable=True, retry_after_seconds=9007199254740992.0),
            (
                "pydantic_core._pydantic_core.ValidationError: 1 validation error for Failure\n"
                "retry_after_seconds\n  Input should be less than or equal to 9007199254740991 "
                "[type=less_than_equal, input_value=9007199254740992.0, input_type=float]"
            ),
            id="a-stated-failure-whose-wait-is-past-the-most",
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

    Scenario: the handler raises an error that states no failure, a `StatedFailure` inside an
    exception group, a `StatedFailure` that the library's models refuse, an error whose text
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

    assert crashed(asyncio.run(reimburse.attempt(handed(GIVEN)))) == said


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
        async def wait(job: Job, config: Reimbursement) -> Reimbursed:
            """Wait for the desk."""
            started.set()
            await asyncio.Event().wait()
            return Reimbursed(reimbursement_id=job.key, paidAt=config.paid_at)

        task = asyncio.create_task(wait.attempt(handed(GIVEN)))
        await started.wait()
        task.cancel()
        await asyncio.wait([task])
        return task.cancelled()

    assert asyncio.run(cancelled())
