# SPDX-License-Identifier: Apache-2.0
"""How a reply that a call is answered with, and a problem that it is refused with, are read.

They are read past what they do not know, and as deep as a value in them may nest (bounds §1).

The calls are made to the test server of `desk.py`, whose replies here are written as given,
without judging them by their schema. How a call reaches its server is in `test_server.py`.
"""

import asyncio
from typing import TYPE_CHECKING

from desk import BEAT, PROBLEM, Desk, answered, beat, problem, unjudged
from jobs import job, take

from kinegraph.formats.describe import Context
from kinegraph.formats.problem import Class
from kinegraph.formats.runs.calls import (
    BeatReply,
    BeatVerdict,
    SettleReplyAccepted,
    SettleReplyViolated,
    TakeReply,
)
from kinegraph.sdk import serving
from kinegraph.server import Answered, Met, Server, written

if TYPE_CHECKING:
    from pydantic import JsonValue


def test_a_member_that_a_reply_does_not_know_is_read_past(desk: Desk) -> None:
    """A member that a reply does not know is read past, at any depth (API §9).

    Scenario: what `take` answers, with a member more at the reply, at its job and under the
    job's `given`; what `beat` answers with a member more; and what `settle` answers with
    `violated`, with a member more at the reply and in its violation, read by the worker's reader
    of the reply and by the model of `violated`, and `accepted` beside a violation that it does not
    take, are read.

    Expected behavior:
    - each reads as the reply without the member: the job, `go_on`, the violation twice, and
      `accepted`.
    """
    handed = job("k1")
    given: JsonValue = {"config": {"order_id": "o1"}, "later": None}
    later: JsonValue = {**handed, "later": {"a": [1]}, "given": given}
    violation: JsonValue = {"at": "/slip_id", "expected": "a text", "found": "number"}
    violated: dict[str, JsonValue] = {"verdict": "violated", "violation": violation}
    more: JsonValue = {
        **violated,
        "later": "text",
        "violation": {"at": "/slip_id", "expected": "a text", "found": "number", "later": True},
    }
    desk.replies += [
        unjudged(answered(200, {"jobs": [later], "later": 1})),
        unjudged(answered(200, {"verdict": "go_on", "later": 1})),
        *[unjudged(answered(200, more))] * 2,
        unjudged(answered(200, {"verdict": "accepted", "violation": violation})),
    ]
    told = Server.told(desk.address, "shop", {})
    settled = serving._SETTLED  # noqa: SLF001 -- the worker's own reader  # pyright: ignore[reportPrivateUsage] -- the worker's own reader
    settle: dict[str, JsonValue] = {"protocol": 1, "key": "k1", "attempt": 1, "result": None}
    taking = take()[1]
    assert isinstance(taking, dict)

    async def answers() -> tuple[object, ...]:
        return (
            await told.call(Context.runs, "take", written(taking), TakeReply),
            await told.call(Context.runs, "beat", written(BEAT), BeatReply),
            await told.call(Context.runs, "settle", written(settle), settled),
            await told.call(Context.runs, "settle", written(settle), SettleReplyViolated),
            await told.call(Context.runs, "settle", written(settle), settled),
        )

    assert asyncio.run(answers()) == (
        Answered(TakeReply.model_validate({"jobs": [handed]})),
        Answered(BeatReply(verdict=BeatVerdict.go_on)),
        *[Answered(SettleReplyViolated.model_validate(violated))] * 2,
        Answered(SettleReplyAccepted(verdict="accepted")),
    )


def test_a_take_reply_whose_job_s_configuration_nests_as_deep_as_a_value_may_is_read(
    desk: Desk,
) -> None:
    """A `take` reply whose job's configuration nests as deep as a value may is read.

    The configuration stands four levels below the reply's own object.

    Scenario: what `take` answers holds one job whose configuration is an object that holds,
    under `deep`, lists nested 127 levels around the number 1, so that it nests 128 deep, the
    deepest that a value may (bounds §1); it is read.

    Expected behavior:
    - it reads as the reply, with that configuration.
    """
    deep: JsonValue = 1
    for _ in range(127):
        deep = [deep]
    handed = job("k1", config={"deep": deep})
    reply: JsonValue = {"jobs": [handed]}
    desk.replies += [unjudged(answered(200, reply))]
    told = Server.told(desk.address, "shop", {})
    taking = take()[1]
    assert isinstance(taking, dict)

    answer = asyncio.run(told.call(Context.runs, "take", written(taking), TakeReply))

    assert answer == Answered(TakeReply.model_validate(reply))


def test_a_problem_whose_details_nest_as_deep_as_a_value_may_is_read(desk: Desk) -> None:
    """A problem whose details nest as deep as a value may is read.

    Its details stand one level below the problem's own object.

    Scenario: a beat is refused `400` with a problem of `malformed` whose details hold, beside
    what the reason states, a member `deep` of lists nested 127 levels around the number 1, so
    that it nests 128 deep, the deepest that a value may (bounds §1), and the test server serves
    it unjudged.

    Expected behavior:
    - the call is refused with the problem's own class, reason and details.
    """
    deep: JsonValue = 1
    for _ in range(127):
        deep = [deep]
    details: dict[str, JsonValue] = {
        "at": "",
        "expected": "a JSON object",
        "found": "array",
        "deep": deep,
    }
    refusing = problem(400, "invalid_input", "malformed", **details)
    desk.replies += [unjudged(answered(400, refusing, PROBLEM))]
    told = Server.told(desk.address, "shop", {})

    refusal = beat(told)

    assert isinstance(refusal, Met)
    assert (refusal.code, refusal.reason, refusal.details) == (
        Class.invalid_input,
        "malformed",
        details,
    )
