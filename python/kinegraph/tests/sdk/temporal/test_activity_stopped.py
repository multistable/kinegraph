# SPDX-License-Identifier: Apache-2.0
"""The tests of an activity whose worker is stopped, however the stop reaches it (temporal §5).

Each runs the activity in Temporal's test environment, through `tests/aids/temporal.py`, and none
starts a server. That the work in hand is waited for is in `test_activity.py`.
"""

import asyncio
import logging
from pathlib import Path

import pytest
from jobs import NAMED, job
from pydantic import JsonValue
from temporal import Attempt, CompletedAsyncError, activity, argument
from temporalio.activity import ActivityCancellationDetails

from kinegraph.formats.runs.calls import EffectJob
from kinegraph.sdk.temporal.activity import carrying

# What the worker says of the attempt whose work the stop cancels.
STOPPED = (
    f"the work of the attempt at {NAMED} is cancelled: the worker stopped, and gives nothing back "
    "for the attempt"
)


class Lingers:
    """A kind carried whose work goes on past its cancels, and ends at the one that a test says."""

    kind = "shop.wait"
    version = "1"

    def __init__(self, cancels: int) -> None:
        """Makes the kind, whose work ends once it has been cancelled as many times as is given."""
        self._cancels = cancels
        self.began = asyncio.Event()
        self.cancelled = asyncio.Event()

    def manifest(self) -> str:
        """Returns no manifest, which these tests do not read."""
        return "{}"

    async def attempt(
        self, handed: EffectJob, *, secrets: Path | None = None
    ) -> dict[str, JsonValue]:
        """Waits until it has been cancelled as many times as it takes, and ends cancelled."""
        assert (handed.key, secrets) == ("k1", None)
        self.began.set()
        for _ in range(self._cancels - 1):
            try:
                await asyncio.Event().wait()
            except asyncio.CancelledError:
                self.cancelled.set()
        await asyncio.Event().wait()
        return {}


def stopped(
    made: Attempt, kind: Lingers, details: ActivityCancellationDetails, *, told: bool, again: bool
) -> object:
    """Returns what the activity ends with where its worker stops while its work is in hand.

    Temporal's library cancels it with the details given, and its worker's event says the stop where
    `told` holds. Where `again` holds, it is cancelled once more while its work goes on.
    """
    [done] = carrying([kind], None)

    async def run() -> object:
        """Runs the activity until it ends, and leaves what goes on of the work to the loop."""
        given = argument(job("k1", "shop.wait@1"))
        running = asyncio.ensure_future(made.environment.run(done, given))
        await kind.began.wait()
        made.environment.cancel(details)
        if told:
            made.environment.worker_shutdown()
        if again:
            await kind.cancelled.wait()
            running.cancel()
        return (await asyncio.gather(running, return_exceptions=True))[0]

    return asyncio.run(run())


@pytest.mark.parametrize(
    "details",
    [
        pytest.param(ActivityCancellationDetails(worker_shutdown=True), id="for-the-stop"),
        pytest.param(ActivityCancellationDetails(cancel_requested=True), id="asked-before-it"),
    ],
)
def test_a_stop_gives_nothing_back_though_the_activity_is_cancelled_again(
    monkeypatch: pytest.MonkeyPatch,
    caplog: pytest.LogCaptureFixture,
    details: ActivityCancellationDetails,
) -> None:
    """A stopped worker gives nothing back for work that goes on until the worker's loop closes.

    Scenario: an activity is cancelled for its worker's stop, or by Temporal as asked for before the
    stop, and its work goes on past that cancel; the stopped worker's activity is then cancelled
    once more, as the closing of the event loop cancels it.

    Expected behavior:
    - the activity gives nothing back, through Temporal's library, so that nothing reports the
      second cancel as the attempt's end;
    - the worker says once that the stop cancels the work.
    """
    made = activity(monkeypatch, "shop.wait@1")

    ended = stopped(made, Lingers(cancels=2), details, told=True, again=True)

    assert isinstance(ended, CompletedAsyncError)
    assert made.completed == 1
    assert [(each.levelno, each.getMessage()) for each in caplog.records] == [
        (logging.WARNING, STOPPED)
    ]


def test_a_stop_that_the_cancel_alone_tells_gives_nothing_back(
    monkeypatch: pytest.MonkeyPatch, caplog: pytest.LogCaptureFixture
) -> None:
    """A stopped worker gives nothing back where its stop is told by the activity's cancel alone.

    Scenario: Temporal's library cancels an activity for the worker's stop, of which its worker's
    event says nothing, as where a worker's first activity is handed out as the stop comes.

    Expected behavior:
    - the activity gives nothing back, through Temporal's library, so that nothing reports the
      stop as the attempt's end;
    - the worker says once that the stop cancels the work.
    """
    made = activity(monkeypatch, "shop.wait@1")
    details = ActivityCancellationDetails(worker_shutdown=True)

    ended = stopped(made, Lingers(cancels=1), details, told=False, again=False)

    assert isinstance(ended, CompletedAsyncError)
    assert made.completed == 1
    assert [(each.levelno, each.getMessage()) for each in caplog.records] == [
        (logging.WARNING, STOPPED)
    ]
