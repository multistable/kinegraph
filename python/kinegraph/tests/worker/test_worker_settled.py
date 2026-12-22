# SPDX-License-Identifier: Apache-2.0
"""What a worker settles an attempt that fails with, as the test server receives it.

How a worker takes jobs, beats for them and settles a result is in `test_worker_served.py`; how
one attempt makes its body, outside a worker, is in `test_handlers_attempt.py` and
`test_manifested_violated.py`.
"""

import asyncio
import time

import pytest
from desk import ACCEPTED, GO_ON, Desk, raw
from jobs import ASKED_AT, ENDING, by_call, calls, job, jobs, take
from pydantic import BaseModel, ConfigDict, Field
from shop import EXAMPLES, ORDER, Order, Slip, same

from kinegraph import Job, NotServed, StatedFailure, Worker, effect, serving


class Window(BaseModel):
    """When the payment desk opens again."""

    model_config = ConfigDict(use_attribute_docstrings=True)

    opens_at: str = Field(alias="opensAt")
    """The hour at which it opens."""


class Closed(StatedFailure):
    """The payment desk is closed until it opens again."""

    error_type = "shop.closed"
    Details = Window


@effect("shop.close@1", examples=EXAMPLES, failures=[Closed])
async def closes(_job: Job, config: Order) -> Slip:
    """Find the payment desk closed."""
    closed = f"closed for {config.order_id} until nine"
    raise Closed(closed, retryable=True, details=Window(opensAt="09:00"), retry_after_seconds=60.5)


@pytest.fixture(autouse=True)
def started(monkeypatch: pytest.MonkeyPatch) -> None:
    """Starts each worker's program with no argument."""
    monkeypatch.setattr("sys.argv", ["worker"])


def test_a_raised_stated_failure_is_settled_as_its_kind_states_it(desk: Desk) -> None:
    """An attempt whose code fails with a failure that its kind states settles it, through a worker.

    Scenario: a worker that carries `shop.close@1` is handed a job, whose code finds the desk
    closed, with when it opens and a wait; the settlement is answered `accepted`, and the next
    `take` is refused for good.

    Expected behavior:
    - the test server receives one settlement of the job's key and attempt, whose failure is of
      the type `shop.closed`, under the kind's namespace, with the code's message, its details as
      their model writes them, `retryable` and the wait;
    - the worker takes again, and ends with the refusal.
    """
    desk.replies += by_call(take=[jobs(job("k1", "shop.close@1")), ENDING], settle=[ACCEPTED])

    with pytest.raises(NotServed):
        Worker([closes], server=desk.address, space="shop").run()

    failure = {
        "type": "shop.closed",
        "message": "closed for o1 until nine",
        "details": {"opensAt": "09:00"},
        "retryable": True,
        "retry_after_seconds": 60.5,
    }
    settled = ("settle", {"protocol": 1, "key": "k1", "attempt": 1, "failure": failure})
    assert same(calls(desk), [take(1, 60, "shop.close@1"), settled, take(1, 60, "shop.close@1")])


def test_a_configuration_that_its_model_refuses_is_settled_as_violated(desk: Desk) -> None:
    """An attempt whose configuration its kind's model refuses settles `config.violated`.

    Scenario: a worker that carries `shop.order@1` is handed a job whose order is a number where
    the model takes a text; the settlement is answered `accepted`, and the next `take` is refused
    for good.

    Expected behavior:
    - the test server receives one settlement of the job's key and attempt, whose failure is
      `config.violated`, which no other attempt mends, with a message that names the kind, and
      details that are the violation: its place, what was expected and what was found;
    - the worker takes again, and ends with the refusal.
    """
    handed = job("k1", config={"order_id": 7})
    desk.replies += by_call(take=[jobs(handed), ENDING], settle=[ACCEPTED])

    with pytest.raises(NotServed):
        Worker([ORDER], server=desk.address, space="shop").run()

    violation = {"at": "/order_id", "expected": "Input should be a valid string", "found": "number"}
    failure = {
        "type": "config.violated",
        "message": (
            "The configuration is refused by the model of `shop.order@1`: Input should be a valid "
            "string, at `/order_id`."
        ),
        "details": violation,
        "retryable": False,
    }
    settled = ("settle", {"protocol": 1, "key": "k1", "attempt": 1, "failure": failure})
    assert same(calls(desk), [take(), settled, take()])


# When the work of `shop.brief@1` ended.
ENDED: list[float] = []

# The seconds that the test below waits after a refusal: five times as long as the work.
WAIT = 0.5


@effect("shop.brief@1", examples=EXAMPLES)
async def briefly(job: Job, config: Order) -> Slip:
    """End a tenth of a second after starting, and record when."""
    await asyncio.sleep(0.1)
    ENDED.append(time.monotonic())
    return Slip(slip_id=job.key + config.order_id)


def test_an_attempts_work_runs_on_while_its_beat_waits_to_be_asked_again(
    desk: Desk, monkeypatch: pytest.MonkeyPatch
) -> None:
    """An attempt's work runs on while its beat waits to be asked again, and its settlement follows.

    Scenario: a worker that carries `shop.brief@1`, whose work ends a tenth of a second after it
    starts, beats every twentieth of a second and waits half a second after a refusal; its first
    beat gets no reply, the second is answered `go_on`, and the settlement `accepted`; the next
    `take` is refused for good.

    Expected behavior:
    - the work ends while the beat waits, within the first half of its wait, which a work held
      while the beat waits does not;
    - the worker beats twice, then settles what the work gave, and takes again.
    """
    monkeypatch.setattr(serving, "_BEAT_SECONDS", 0.05)
    monkeypatch.setattr(serving, "_FIRST_WAIT", WAIT)
    ENDED.clear()
    ASKED_AT.clear()
    handed = jobs(job("k1", "shop.brief@1"))
    desk.replies += by_call(take=[handed, ENDING], beat=[raw(b""), GO_ON], settle=[ACCEPTED])

    with pytest.raises(NotServed):
        Worker([briefly], server=desk.address, space="shop").run()

    asked = calls(desk)
    assert [name for name, _ in asked] == ["take", "beat", "beat", "settle", "take"]
    ended = ENDED[0] - ASKED_AT[1]
    assert ended < WAIT / 2, f"the work ended {ended} s after the refused beat, not while it waited"
    assert asked[3][1] == {"protocol": 1, "key": "k1", "attempt": 1, "result": {"slip_id": "k1o1"}}
