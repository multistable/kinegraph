# SPDX-License-Identifier: Apache-2.0
"""The tests of a mounted process's last word, `kinegraph.ended`, however its work ends.

Each runs the program of `packing.py` over a history that the test writes, with no server, as
`histories.py` says. The history holds how the program itself ends, and Temporal's `Replayer`
refuses a program that ends otherwise.
"""

from collections.abc import Callable
from hashlib import sha256

import pytest
from histories import (
    ASKS,
    ASKS_NO_MORE,
    ENDS,
    ENDS_CANCELLED,
    SAYS,
    WAITS,
    WAITS_NO_MORE,
    History,
    Said,
    Work,
    asked,
    crashed,
    emission,
    ended,
    said,
)
from packing import (
    asks,
    breaks,
    busy,
    continues,
    counts,
    falls,
    gives_up,
    leaves,
    misstates,
    packs,
    waits,
    yields,
)
from temporalio.api.enums.v1 import EventType

# What Temporal answers of the signal that a program sent last.
Answer = Callable[[History], History]

# What is said of a program that was cancelled.
CANCELLED = crashed("The program was cancelled, and the kind's code ended with it.")


def test_a_failure_that_the_work_states_is_what_the_program_ended_with() -> None:
    """A `StatedFailure` that the work raises is the failure of `kinegraph.ended`, whole.

    Scenario: the work raises `shop.busy`, not retryable, with details, one of which has another
    name in JSON, and a wait.

    Expected behavior:
    - the program says that it ended with the failure, its type, its message, its details as JSON
      names them, whether another attempt could help, and its wait;
    - the program itself ends with nothing.
    """
    history = History(asked(busy)).says(1).task(ENDS)

    failure = ended(
        type="shop.busy",
        message="The desk is busy.",
        details={"opensAt": "9"},
        retryable=False,
        retry_after_seconds=2.5,
    )
    assert said(history) == [failure]


@pytest.mark.parametrize(
    ("work", "before", "message"),
    [
        pytest.param(breaks, [emission(1, 1)], "LookupError: no such order", id="of-the-code"),
        pytest.param(
            gives_up, [], "asyncio.exceptions.CancelledError", id="a-cancel-that-nobody-asked"
        ),
        pytest.param(
            continues,
            [],
            (
                "The program called `continue_as_new`, and the numbers of its emissions would "
                "begin again at 1: keep the work of a mounted process within one execution of its "
                "program."
            ),
            id="a-program-that-would-continue-as-new",
        ),
    ],
)
def test_any_other_end_of_the_work_is_said_as_a_crash(
    work: Work, before: list[Said], message: str
) -> None:
    """Work that ends in what it does not state has crashed, and the program ends with nothing.

    Scenario: the work emits and then raises an error, raises a cancel that nobody asked for, or
    continues as new.

    Expected behavior:
    - what the work emitted is sent first;
    - the program says once that it ended, with `attempt.crashed`, which another attempt may mend,
      and a message of what the work ended in, as Python says it, or of what its author does;
    - the program itself ends with nothing: it neither fails, nor is cancelled, nor continues.
    """
    history = History(asked(work)).says(len(before) + 1).task(ENDS)

    assert said(history) == [*before, crashed(message)]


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


@pytest.mark.parametrize(
    ("work", "waited", "stopped"),
    [
        pytest.param(waits, WAITS, WAITS_NO_MORE, id="for-a-timer"),
        pytest.param(asks, ASKS, ASKS_NO_MORE, id="for-an-activity"),
    ],
)
def test_a_cancelled_program_says_that_it_ended_and_ends_as_cancelled(
    work: Work, waited: EventType.ValueType, stopped: EventType.ValueType
) -> None:
    """A program that is cancelled while its work waits says so, and then ends as cancelled.

    Scenario: the work waits for a timer, or for an activity, and the program is asked to cancel.
    Temporal has the signal of its end, and then the program ends.

    Expected behavior:
    - the signal goes out of the program that is being cancelled, in the task that cancels what it
      waited for, and says `attempt.crashed`, with a message that says the cancel;
    - the program itself ends as cancelled, once Temporal has the signal.
    """
    history = History(asked(work)).task(waited).cancelled().task(stopped, SAYS)

    assert said(history) == [CANCELLED]
    assert said(history.heard().task(ENDS_CANCELLED)) == [CANCELLED]


@pytest.mark.parametrize(
    ("work", "word"),
    [
        pytest.param(yields, ended(), id="it-returns"),
        pytest.param(falls, crashed("LookupError: no such order"), id="it-breaks"),
    ],
)
def test_work_that_takes_the_cancel_ends_as_it_would_have(work: Work, word: Said) -> None:
    """Work that takes the cancel, and then returns or breaks, has ended as any that does so.

    Scenario: the program is asked to cancel while its work waits for a timer. The work takes the
    cancel, and returns, or raises an error of its own.

    Expected behavior:
    - the program says that it ended, with nothing or with the error, and nothing of the cancel;
    - the program itself ends with nothing, and not as cancelled.
    """
    history = History(asked(work)).task(WAITS).cancelled().task(WAITS_NO_MORE, SAYS)

    assert said(history.heard().task(ENDS)) == [word]


@pytest.mark.parametrize("answer", [History.heard, History.refused])
def test_a_cancel_that_comes_while_an_emission_waits_is_raised_once_it_is_answered(
    answer: Answer,
) -> None:
    """A cancel is held back until Temporal has answered the emission, and is then raised once.

    Scenario: the program is asked to cancel while its work waits for Temporal's answer to an
    emission. Temporal then has the emission, or refuses it. The work hears the cancel, emits twice,
    and lets the cancel go on.

    Expected behavior:
    - before the answer, the program sends nothing more;
    - after either answer the work hears the cancel, and no error of the emission's;
    - its two later emissions are sent, so the cancel is raised no second time;
    - the program says last that it was cancelled, and ends as cancelled.
    """
    waiting = History(asked(counts)).task(SAYS).cancelled().task()
    assert said(waiting) == [emission(1, 1)]

    history = answer(waiting).says(3).task(ENDS_CANCELLED)
    assert said(history) == [
        emission(1, 1),
        emission(2, "cancelled"),
        emission(3, "once"),
        CANCELLED,
    ]


def test_a_cancel_that_comes_after_the_last_word_changes_nothing_of_it() -> None:
    """A program that is cancelled while its last word waits says it once, and ends as cancelled.

    Scenario: the work emits and returns. The program is asked to cancel while it waits for
    Temporal's answer to the signal of its end.

    Expected behavior:
    - the program sends nothing more, and has not ended before the answer;
    - once Temporal has the signal, it ends as cancelled.
    """
    history = History(asked(packs)).says(1).task(SAYS).cancelled().task().heard()

    words = [emission(1, {"boxCount": 3}), ended()]
    assert said(history.task(ENDS_CANCELLED)) == words


def test_a_last_word_that_temporal_refuses_changes_nothing_of_how_the_program_ends() -> None:
    """Where the run has ended, so that nobody hears the last word, the program ends as it would.

    Scenario: Temporal finds no program of the run to take the signal of the end, of a program
    whose work returned, and of one that was cancelled.

    Expected behavior:
    - the first ends with nothing, and the second as cancelled, each having said its end once.
    """
    returned = History(asked(packs)).says(1).task(SAYS).refused().task(ENDS)
    cancelled = History(asked(waits)).task(WAITS).cancelled().task(WAITS_NO_MORE, SAYS).refused()

    assert said(returned) == [emission(1, {"boxCount": 3}), ended()]
    assert said(cancelled.task(ENDS_CANCELLED)) == [CANCELLED]


def test_a_last_word_that_temporal_refuses_is_logged_once_and_names_the_attempt_alone(
    caplog: pytest.LogCaptureFixture,
) -> None:
    """The log says that a last word was refused, and names the attempt as a worker's lines do.

    Scenario: Temporal finds no program of the run to take the signal of the end. The program runs
    on in a task that it has run before, as one carried on from its history does, and then in a
    task that it has not.

    Expected behavior:
    - of the task that it has run before, the log says nothing;
    - of the other, one line says so, as a warning, and holds the run, the node and the SHA-256 of
      the tag, and nothing else of the job or of the program (security §4).
    """
    said(History(asked(packs)).says(1).task(SAYS).refused().task(ENDS))
    assert [each.getMessage() for each in caplog.records if each.levelname == "WARNING"] == []

    said(History(asked(packs)).says(1).task(SAYS).refused().begins())
    assert [each.getMessage() for each in caplog.records if each.levelname == "WARNING"] == [
        (
            "Temporal refused the word that the work of the attempt at run `r1`, node `restock`, "
            f"tag {sha256(b'[]').hexdigest()} ended: the run does not hear it"
        )
    ]


def test_nothing_is_said_after_the_last_word() -> None:
    """An emission that comes once the program has said its end is not sent.

    Scenario: the work returns, and leaves a task of its own that emits while the signal of the end
    waits for Temporal's answer.

    Expected behavior:
    - the program says its end alone, and ends with nothing once Temporal has it.
    """
    history = History(asked(leaves)).says(1).task(ENDS)

    assert said(history) == [ended()]
