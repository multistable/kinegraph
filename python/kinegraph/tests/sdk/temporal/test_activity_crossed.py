# SPDX-License-Identifier: Apache-2.0
"""The tests of what a failure crosses to Temporal as: an application failure, written whole.

Each reads the failure as Temporal's library writes it into the activity's completion, through
its default failure converter, as `kinegraph.sdk.temporal.activity` raises it.
"""

import json

import pytest
from pydantic import JsonValue
from temporalio.api.failure.v1 import Failure
from temporalio.converter import DataConverter, DefaultFailureConverter
from temporalio.exceptions import FailureError

from kinegraph.sdk.temporal.activity import MOST_WAIT, crossed

# How a line names the attempt, as the tests give it.
SAID = "run `r1`, node `n1`, tag 00"


def written(failure: dict[str, JsonValue]) -> tuple[FailureError, Failure]:
    """Returns what an attempt's failure is raised as, and the failure that Temporal is sent.

    The failure is raised inside the handling of another error, whose text and stack a failure
    that Temporal's library wrote of it would carry.
    """
    body: dict[str, JsonValue] = {"protocol": 1, "key": "k1", "attempt": 1, "failure": failure}

    def raised_inside() -> None:
        try:
            _ = dict[str, str]()["an inner error's text"]
        except KeyError:
            crossed(body, SAID)

    with pytest.raises(FailureError) as raised:
        raised_inside()
    sent = Failure()
    DefaultFailureConverter().to_failure(
        raised.value, DataConverter.default.payload_converter, sent
    )
    return raised.value, sent


def test_each_field_of_a_failure_crosses_as_temporal_s_application_failure() -> None:
    """A failure crosses with its type, message, details, retryable and wait (temporal §5).

    Scenario: a failure of `shop.busy`, not retryable, with details and a wait of two seconds and
    a half, is raised inside the handling of another error.

    Expected behavior:
    - its type and message are the failure's, and it is marked not to be tried again;
    - its one detail is the details, one text in plain JSON;
    - its delay before a next try is two seconds and 500,000,000 nanoseconds;
    - it holds no cause and no stack, of the error that it was raised in or its own;
    - what it is raised as says the attempt alone, and nothing of what it was raised in.
    """
    failure: dict[str, JsonValue] = {
        "type": "shop.busy",
        "message": "The desk is busy.",
        "details": {"opensAt": "9"},
        "retryable": False,
        "retry_after_seconds": 2.5,
    }

    raised, sent = written(failure)

    info = sent.application_failure_info
    assert (sent.message, info.type, info.non_retryable) == ("The desk is busy.", "shop.busy", True)
    [detail] = info.details.payloads
    assert detail.metadata["encoding"] == b"json/plain"
    assert json.loads(detail.data) == {"opensAt": "9"}
    assert (info.next_retry_delay.seconds, info.next_retry_delay.nanos) == (2, 500_000_000)
    assert (sent.HasField("cause"), sent.stack_trace) == (False, "")
    assert (str(raised), raised.__cause__, raised.__suppress_context__) == (SAID, None, True)


def test_a_failure_with_nothing_more_crosses_with_nothing_more() -> None:
    """A retryable failure with no details and no wait crosses with neither.

    Scenario: a failure of `shop.busy`, retryable, with no details and no wait.

    Expected behavior:
    - it may be tried again, and holds no detail and no delay.
    """
    failure: dict[str, JsonValue] = {"type": "shop.busy", "message": "m", "retryable": True}

    _, sent = written(failure)

    info = sent.application_failure_info
    assert (info.non_retryable, info.HasField("details"), info.HasField("next_retry_delay")) == (
        False,
        False,
        False,
    )


@pytest.mark.parametrize(
    ("wait", "delay"),
    [
        pytest.param(0, (0, 0), id="zero"),
        pytest.param(MOST_WAIT, (MOST_WAIT, 0), id="the-most"),
        pytest.param(MOST_WAIT + 1, (MOST_WAIT, 0), id="past-the-most"),
        pytest.param(9_007_199_254_740_991, (MOST_WAIT, 0), id="the-most-stated"),
        pytest.param(MOST_WAIT - 0.5, (MOST_WAIT - 1, 500_000_000), id="below-the-most"),
        pytest.param(0.9999999999, (1, 0), id="a-second-rounded"),
    ],
)
def test_a_wait_crosses_as_a_delay_of_temporal_s_up_to_its_most(
    wait: float, delay: tuple[int, int]
) -> None:
    """A wait crosses as a delay, and one past the most that Temporal holds as that most.

    Scenario: a failure states a wait of 0 seconds, of Temporal's most, of a second past it, of
    the most that a failure states (types §2.6), of half a second below Temporal's most, and of
    a second less a tenth of a nanosecond.

    Expected behavior:
    - a wait of 0 seconds crosses as a delay that is there, of 0 seconds;
    - a wait up to the most crosses as it is, in seconds and nanoseconds, a fraction that rounds
      to a whole second as that second;
    - a wait past it crosses as the most, 315,576,000,000 seconds.
    """
    failure: dict[str, JsonValue] = {
        "type": "shop.busy",
        "message": "m",
        "retryable": True,
        "retry_after_seconds": wait,
    }

    _, sent = written(failure)

    info = sent.application_failure_info
    assert info.HasField("next_retry_delay")
    assert (info.next_retry_delay.seconds, info.next_retry_delay.nanos) == delay
