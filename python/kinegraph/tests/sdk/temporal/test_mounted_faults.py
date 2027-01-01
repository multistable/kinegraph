# SPDX-License-Identifier: Apache-2.0
"""The tests of what Temporal's library tells apart of a mounted process: a fault, and a failure.

A fault of the code fails the program's task alone, and a failure ends the work. Each test runs a
program of `packing.py` over a history that it writes, with no server, as `histories.py` says.
"""

from collections.abc import Callable, Sequence
from typing import TYPE_CHECKING

import pytest
from histories import (
    ASKS,
    ASKS_NO_MORE,
    ENDS,
    SAYS,
    WAITS,
    WAITS_NO_MORE,
    History,
    Said,
    Work,
    asked,
    broken,
    crashed,
    emission,
    ended,
    said,
)
from packing import (
    Mended,
    Naming,
    Pack,
    breaks,
    busy_in_a_group,
    falls,
    falls_in_a_group,
    gives_up_in_a_group,
    joins,
    misnames,
    misstates,
    overruns,
    packs,
)

if TYPE_CHECKING:
    from pydantic import JsonValue
    from temporalio.api.enums.v1 import EventType


def emitted(work: Work) -> History:
    """A program whose work emits one thing, which Temporal has."""
    return History(asked(work)).says(1)


def cancelled(work: Work) -> History:
    """A program that is asked to cancel while its work waits for a timer."""
    return History(asked(work)).task(WAITS).cancelled()


def cancelled_twofold(work: Work) -> History:
    """A program that is asked to cancel while its work waits for a timer and an activity."""
    return History(asked(work)).task(WAITS, ASKS).cancelled()


@pytest.mark.parametrize(
    ("stands", "work", "before", "fault", "goes_on"),
    [
        pytest.param(
            emitted,
            breaks,
            [emission(1, 1)],
            "LookupError: no such order",
            [SAYS],
            id="an-error-of-python-s",
        ),
        pytest.param(
            emitted,
            joins,
            [emission(1, 1)],
            "ExceptionGroup: what the tasks met (1 sub-exception)",
            [SAYS],
            id="a-group-that-holds-a-failure",
        ),
        pytest.param(
            emitted,
            busy_in_a_group,
            [emission(1, 1)],
            "ExceptionGroup: what the tasks met (1 sub-exception)",
            [SAYS],
            id="a-group-that-holds-a-stated-failure",
        ),
        pytest.param(
            cancelled,
            falls,
            [],
            "LookupError: no such order",
            [WAITS_NO_MORE, SAYS],
            id="of-work-that-took-a-cancel",
        ),
        pytest.param(
            cancelled_twofold,
            falls_in_a_group,
            [],
            "ExceptionGroup: unhandled errors in a TaskGroup (2 sub-exceptions)",
            [WAITS_NO_MORE, ASKS_NO_MORE, SAYS],
            id="a-group-of-a-cancel-and-a-fault",
        ),
        pytest.param(
            emitted,
            gives_up_in_a_group,
            [emission(1, 1)],
            "ExceptionGroup: what the tasks met (1 sub-exception)",
            [SAYS],
            id="a-group-of-a-cancel-that-nobody-asked",
        ),
    ],
)
def test_a_fault_of_the_code_says_nothing_and_a_build_without_it_goes_on(
    stands: Callable[[Work], History],
    work: Work,
    before: list[Said],
    fault: str,
    goes_on: Sequence["EventType.ValueType"],
) -> None:
    """A fault of the work fails the program's task with no word said, and its mended build goes on.

    Scenario: the work raises an error of Python's, or a group that holds an error or a cancel of
    Temporal's, or a `StatedFailure`, once Temporal has its emission. Or the program is asked to
    cancel, and the work raises an error of Python's, by itself or in a group beside the activity
    that was cancelled. The program's next build, whose work has no such fault, is run over the same
    history.

    Expected behavior:
    - the program sends what the work emitted before the fault, and no word of an end;
    - its task fails with that very error;
    - the next build sends the same, and then that it ended, with nothing, and ends with nothing.
    """
    history = stands(work).task(*goes_on).heard().task(ENDS)

    assert broken(history) == (before, fault)
    assert said(history, build=Mended) == [*before, ended()]


def test_a_fault_of_the_configuration_s_model_fails_the_program_s_task() -> None:
    """An error that the author's model lets out of its own code is a fault, and refuses nothing.

    Scenario: the configuration names a work that there is none of, and the model that looks it up
    raises what Python raises of a key that is not there.

    Expected behavior:
    - the program sends nothing, and its task fails with that very error.
    """
    config: JsonValue = {"order_id": "o1", "due": "2027-01-01T10:00:00Z", "work": "naps"}
    history = History(asked(packs, given={"config": config})).says(1).task(ENDS)

    assert broken(history) == ([], "KeyError: 'naps'")


def test_a_stated_failure_that_no_failure_holds_is_said_as_a_crash() -> None:
    """A `StatedFailure` whose wait no failure holds is said as a crash.

    Scenario: the work raises `shop.busy` with a wait that is negative.

    Expected behavior:
    - the program says that it ended with `attempt.crashed`, whose message is the model library's
      of the wait.
    """
    [(name, _, carried)] = said(History(asked(misstates)).says(1).task(ENDS))

    assert name == "kinegraph.ended"
    assert isinstance(carried, dict)
    failure = carried["failure"]
    assert isinstance(failure, dict)
    assert (failure["type"], failure["retryable"]) == ("attempt.crashed", True)
    assert str(failure["message"]).splitlines()[1:3] == [
        "retry_after_seconds",
        (
            "  Input should be greater than or equal to 0 [type=greater_than_equal, "
            "input_value=-1, input_type=int]"
        ),
    ]


def test_a_stated_failure_that_breaks_as_it_is_read_is_no_fault() -> None:
    """A `StatedFailure` ends the work, whatever error the library meets as it reads the failure.

    Scenario: the work raises a failure whose class names no error type.

    Expected behavior:
    - the program says that it ended with `attempt.crashed`, and a message of Python's error;
    - the program itself ends with nothing.
    """
    history = History(asked(misnames)).says(1).task(ENDS)

    unread = "AttributeError: 'Nameless' object has no attribute 'error_type'"
    assert said(history) == [crashed(unread)]


def test_a_last_word_that_breaks_on_its_way_fails_the_program_s_task() -> None:
    """A last word that is not sent is not taken for said, and the program does not end.

    Scenario: the work emits and returns, and an interceptor of the program's worker raises an error
    of Python's where the signal of the end passes it.

    Expected behavior:
    - the program sends the emission, and its task fails with that very error.
    """
    history = History(asked(packs)).says(2).task(ENDS)

    sent = [emission(1, {"boxCount": 3})]
    fault = "LookupError: kinegraph.ended"
    assert broken(history, breaks_on="kinegraph.ended") == (sent, fault)


@pytest.mark.parametrize(
    ("build", "failing"),
    [
        pytest.param(Pack, [LookupError], id="by-the-worker"),
        pytest.param(Naming, [], id="by-the-program-s-definition"),
    ],
)
def test_an_error_of_a_type_that_the_author_names_as_a_failure_ends_the_work(
    build: type, failing: Sequence[type[Exception]]
) -> None:
    """An error of a type that is named to Temporal's library as a failure is said as a crash.

    Scenario: the work emits, and raises a `LookupError`, which the program's worker or its
    definition names as a failure.

    Expected behavior:
    - what the work emitted is sent first;
    - the program says once that it ended, with `attempt.crashed`, which another attempt may mend,
      and a message of the error, as Python says it;
    - the program itself ends with nothing: it does not fail, and neither does its task.
    """
    history = History(asked(breaks)).says(2).task(ENDS)

    words = [emission(1, 1), crashed("LookupError: no such order")]
    assert said(history, build=build, failing=failing) == words


def test_a_limit_of_time_that_passed_ends_the_work() -> None:
    """A limit of time that the work lets go is a failure, and is said as a crash.

    Scenario: the work waits for an hour at most for what never comes, and the hour passes.

    Expected behavior:
    - the program says that it ended with `attempt.crashed`, and a message of Python's error;
    - the program itself ends with nothing.
    """
    history = History(asked(overruns)).task(WAITS).rings().says(1).task(ENDS)

    assert said(history) == [crashed("TimeoutError")]
