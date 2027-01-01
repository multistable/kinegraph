# SPDX-License-Identifier: Apache-2.0
"""The tests of a mounted process's last word, `kinegraph.ended`, however its work ends.

Each runs the program of `packing.py` over a history that the test writes, with no server, as
`histories.py` says. The history holds how the program itself ends, and Temporal's `Replayer`
refuses a program that ends otherwise.
"""

from collections.abc import Callable, Sequence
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
    asks_in_a_group,
    asks_in_a_nested_group,
    busy,
    closed,
    continues,
    continues_in_a_group,
    counts,
    falls,
    garbles,
    gives_up,
    halts,
    leaves,
    misstates,
    packs,
    quotes,
    sends_off,
    unwraps,
    waits,
    yields,
)
from temporalio.api.enums.v1 import EventType

# What Temporal answers of the signal that a program sent last.
Answer = Callable[[History], History]

# What is said of work that raises a cancel that nobody asked for.
GAVE_UP = "asyncio.exceptions.CancelledError"

# What is said of work that states that the desk is busy.
BUSY = ended(
    type="shop.busy",
    message="The desk is busy.",
    details={"opensAt": "9"},
    retryable=False,
    retry_after_seconds=2.5,
)

# What is said of a program that was cancelled.
CANCELLED = crashed("The program was cancelled, and the kind's code ended with it.")


def heard_with_a_cancel(history: History) -> History:
    """The program is asked to cancel, and hears in the same task that Temporal has its signal."""
    return history.cancelled().heard()


def heard_after_a_cancel(history: History) -> History:
    """The program is asked to cancel, and hears in a later task that Temporal has its signal."""
    return history.cancelled().task().heard()


def refused_after_a_cancel(history: History) -> History:
    """The program is asked to cancel, and then Temporal refuses the signal that it sent last."""
    return history.cancelled().task().refused()


def heard_before_a_cancel(history: History) -> History:
    """Temporal has the signal, and in the same task the program is asked to cancel."""
    return history.heard().cancelled()


def refused_before_a_cancel(history: History) -> History:
    """Temporal refuses the signal, and in the same task the program is asked to cancel."""
    return history.refused().cancelled()


@pytest.mark.parametrize(
    ("work", "passing", "error_type", "message"),
    [
        pytest.param(busy, [], "shop.busy", "The desk is busy.", id="imported-again"),
        pytest.param(
            busy, ["stated"], "shop.busy", "The desk is busy.", id="passed-through-by-the-worker"
        ),
        pytest.param(
            closed,
            [],
            "shop.closed",
            "The payment desk is closed.",
            id="passed-through-by-the-program",
        ),
    ],
)
def test_a_failure_that_the_work_states_is_what_the_program_ended_with(
    work: Work, passing: Sequence[str], error_type: str, message: str
) -> None:
    """A `StatedFailure` that the work raises is the failure of `kinegraph.ended`, whole.

    Scenario: the work raises a failure that it states, not retryable, with details, one of which
    has another name in JSON, and a wait. The module of the failure's class is imported again by the
    sandbox of Temporal's library, or is passed through it, by the list of the worker's runner or by
    the program's own import.

    Expected behavior:
    - the program says that it ended with the failure, its type, its message, its details as JSON
      names them, whether another attempt could help, and its wait;
    - the program itself ends with nothing.
    """
    history = History(asked(work)).says(1).task(ENDS)

    failure = ended(
        type=error_type,
        message=message,
        details={"opensAt": "9"},
        retryable=False,
        retry_after_seconds=2.5,
    )
    assert said(history, passing=passing) == [failure]


@pytest.mark.parametrize(
    ("work", "message"),
    [
        pytest.param(gives_up, GAVE_UP, id="a-cancel-that-nobody-asked"),
        pytest.param(
            continues,
            (
                "The program called `continue_as_new`, and the numbers of its emissions would "
                "begin again at 1: keep the work of a mounted process within one execution of its "
                "program."
            ),
            id="a-program-that-would-continue-as-new",
        ),
        pytest.param(
            continues_in_a_group,
            "BaseExceptionGroup: what the tasks met (1 sub-exception)",
            id="a-group-of-what-is-no-exception",
        ),
        pytest.param(
            halts, "packing.HaltError: no such order", id="an-author-s-own-that-is-no-exception"
        ),
    ],
)
def test_any_other_end_of_the_work_is_said_as_a_crash(work: Work, message: str) -> None:
    """Work that ends in what is no `Exception` has crashed, and the program ends with nothing.

    Scenario: the work raises a cancel that nobody asked for, continues as new, raises a group that
    holds the request to, or raises an exception of its own that is no `Exception`.

    Expected behavior:
    - the program says once that it ended, with `attempt.crashed`, which another attempt may mend,
      and a message of what the work ended in, as Python says it, or of what its author does;
    - the program itself ends with nothing: it neither fails, nor is cancelled, nor continues.
    """
    history = History(asked(work)).says(1).task(ENDS)

    assert said(history) == [crashed(message)]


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


@pytest.mark.parametrize("work", [garbles, quotes])
def test_a_stated_failure_of_a_text_that_utf_8_does_not_write_is_said_as_a_crash(
    work: Work,
) -> None:
    """A `StatedFailure` that holds a text that UTF-8 does not write is said as a crash.

    Scenario: the work raises `shop.busy` with a message that holds half of a pair of UTF-16, or
    with details that hold such a text.

    Expected behavior:
    - the program says once that it ended, with `attempt.crashed`, which another attempt may mend,
      and a message of the text, in which the half stands as its escape;
    - the program itself ends with nothing.
    """
    [(name, _, carried)] = said(History(asked(work)).says(1).task(ENDS))

    assert name == "kinegraph.ended"
    assert isinstance(carried, dict)
    failure = carried["failure"]
    assert isinstance(failure, dict)
    assert (failure["type"], failure["retryable"]) == ("attempt.crashed", True)
    assert "\\udc80" in str(failure["message"])


def failed(history: History) -> History:
    """The activity that the work waits for fails, with an error that another caused."""
    error = LookupError("no such order")
    error.__cause__ = KeyError("o1")
    return history.fails(error)


@pytest.mark.parametrize(
    ("work", "lost", "message"),
    [
        pytest.param(
            asks,
            failed,
            (
                "temporalio.exceptions.ActivityError: Activity task failed, caused by "
                "LookupError: no such order, caused by KeyError: 'o1'"
            ),
            id="failed",
        ),
        pytest.param(
            unwraps,
            failed,
            (
                "temporalio.exceptions.ApplicationError: LookupError: no such order, caused by "
                "temporalio.exceptions.ActivityError: Activity task failed"
            ),
            id="failed-and-raised-from-what-it-caused",
        ),
        pytest.param(
            asks,
            History.times_out,
            (
                "temporalio.exceptions.ActivityError: Activity task timed out, caused by "
                "temporalio.exceptions.TimeoutError: too slow"
            ),
            id="timed-out",
        ),
    ],
)
def test_a_crash_in_an_error_of_temporal_s_says_what_caused_it(
    work: Work, lost: Answer, message: str
) -> None:
    """A crash in the error of an activity says each of its causes once, down to the last.

    Scenario: the work waits for an activity, whose code raises an error that another caused, or
    which takes longer than it may. The work lets the error of Temporal's library go, or raises the
    error of the activity's code from it, so that each of the two is the other's cause.

    Expected behavior:
    - the program says that it ended with `attempt.crashed`, and a message of the error that the
      work ended in, and then of each cause, none of them twice;
    - a cause that the activity's code raised is named by its own type, and one of Temporal's as
      Python names it.
    """
    history = lost(History(asked(work)).task(ASKS)).says(1).task(ENDS)

    assert said(history) == [crashed(message)]


@pytest.mark.parametrize(
    ("work", "waited", "stopped"),
    [
        pytest.param(waits, WAITS, WAITS_NO_MORE, id="for-a-timer"),
        pytest.param(asks, ASKS, ASKS_NO_MORE, id="for-an-activity"),
        pytest.param(asks_in_a_group, ASKS, ASKS_NO_MORE, id="for-one-in-a-group"),
        pytest.param(asks_in_a_nested_group, ASKS, ASKS_NO_MORE, id="for-one-in-a-nested-group"),
    ],
)
def test_a_cancelled_program_says_that_it_ended_and_ends_as_cancelled(
    work: Work, waited: EventType.ValueType, stopped: EventType.ValueType
) -> None:
    """A program that is cancelled while its work waits says so, and then ends as cancelled.

    Scenario: the work waits for a timer, or for an activity, by itself or in a group of tasks,
    which may stand in another, and the program is asked to cancel. Temporal has the signal of its
    end, and then the program ends.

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
        pytest.param(falls, crashed("LookupError: no such order"), id="it-ends-in-a-failure"),
    ],
)
def test_work_that_takes_the_cancel_ends_as_it_would_have(work: Work, word: Said) -> None:
    """Work that takes the cancel, and then returns or fails, has ended as any that does so.

    Scenario: the program is asked to cancel while its work waits for a timer. The work takes the
    cancel, and returns, or raises an error of a type that the program's worker names as a failure.

    Expected behavior:
    - the program says that it ended, with nothing or with the error, and nothing of the cancel;
    - the program itself ends with nothing, and not as cancelled.
    """
    history = History(asked(work)).task(WAITS).cancelled().task(WAITS_NO_MORE, SAYS)

    assert said(history.heard().task(ENDS), failing=[LookupError]) == [word]


@pytest.mark.parametrize(
    "answered",
    [heard_after_a_cancel, refused_after_a_cancel, heard_before_a_cancel, refused_before_a_cancel],
)
def test_a_cancel_that_comes_while_an_emission_waits_is_raised_once_it_is_answered(
    answered: Answer,
) -> None:
    """A cancel is held back until Temporal has answered the emission, and is then raised once.

    Scenario: the program is asked to cancel while its work waits for Temporal's answer to an
    emission. Temporal has the emission, or refuses it, in a later task, or just before the cancel
    and in the same task. The work hears the cancel, emits twice, and lets the cancel go on.

    Expected behavior:
    - before the answer, the program sends nothing more;
    - after either answer the work hears the cancel, and no error of the emission's;
    - its two later emissions are sent, so the cancel is raised no second time;
    - the program says last that it was cancelled, and ends as cancelled.
    """
    assert said(History(asked(counts)).task(SAYS).cancelled().task()) == [emission(1, 1)]

    history = answered(History(asked(counts)).task(SAYS)).says(3).task(ENDS_CANCELLED)
    words = [emission(1, 1), emission(2, "cancelled"), emission(3, "once"), CANCELLED]
    assert said(history) == words


@pytest.mark.parametrize("answered", [heard_with_a_cancel, heard_after_a_cancel])
@pytest.mark.parametrize(
    ("work", "words"),
    [
        pytest.param(packs, [emission(1, {"boxCount": 3}), ended()], id="it-returned"),
        pytest.param(busy, [BUSY], id="it-ended-in-a-failure"),
    ],
)
def test_a_cancel_that_comes_after_the_last_word_changes_nothing_of_it(
    work: Work, words: list[Said], answered: Answer
) -> None:
    """A program that is cancelled while its last word waits says it once, and ends with nothing.

    Scenario: the work emits and returns, or ends in a failure that it states. The program is asked
    to cancel while it waits for Temporal's answer to the signal of its end. The answer comes in the
    same task of the program's as the cancel, or in a later one.

    Expected behavior:
    - the program sends nothing more, and has not ended before the answer;
    - once Temporal has the signal, it ends with nothing, and not as cancelled.
    """
    history = answered(History(asked(work)).says(len(words) - 1).task(SAYS))

    assert said(history.task(ENDS)) == words


def test_a_last_word_that_temporal_refuses_changes_nothing_of_how_the_program_ends() -> None:
    """Where the run has ended, so that nobody hears the last word, the program ends as it would.

    Scenario: Temporal finds no program of the run to take the signal of the end, of a program
    whose work returned, of one that was cancelled, and of one that was cancelled while that signal
    waited for its answer.

    Expected behavior:
    - the first ends with nothing, the second as cancelled, and the third with nothing, each having
      said its end once.
    """
    returned = History(asked(packs)).says(1).task(SAYS).refused().task(ENDS)
    cancelled = History(asked(waits)).task(WAITS).cancelled().task(WAITS_NO_MORE, SAYS).refused()
    waiting = refused_after_a_cancel(History(asked(packs)).says(1).task(SAYS))

    assert said(returned) == [emission(1, {"boxCount": 3}), ended()]
    assert said(cancelled.task(ENDS_CANCELLED)) == [CANCELLED]
    assert said(waiting.task(ENDS)) == [emission(1, {"boxCount": 3}), ended()]


@pytest.mark.parametrize(
    "answered",
    [
        pytest.param(History.refused, id="alone"),
        pytest.param(refused_after_a_cancel, id="after-a-cancel"),
    ],
)
def test_a_last_word_that_temporal_refuses_is_logged_once_and_names_the_attempt_alone(
    answered: Answer, caplog: pytest.LogCaptureFixture
) -> None:
    """The log says that a last word was refused, and names the attempt as a worker's lines do.

    Scenario: Temporal finds no program of the run to take the signal of the end, of a program that
    nobody cancels, or of one that is cancelled while the signal waits. The program runs on in a
    task that it has run before, as one carried on from its history does, and then in a task that it
    has not.

    Expected behavior:
    - of the task that it has run before, the log says nothing;
    - of the other, one line says so, as a warning, and holds the run, the node and the SHA-256 of
      the tag, and nothing else of the job or of the program (security §4).
    """
    said(answered(History(asked(packs)).says(1).task(SAYS)).task(ENDS))
    assert [each.getMessage() for each in caplog.records if each.levelname == "WARNING"] == []

    said(answered(History(asked(packs)).says(1).task(SAYS)).begins())
    assert [each.getMessage() for each in caplog.records if each.levelname == "WARNING"] == [
        (
            "Temporal refused the word that the work of the attempt at run `r1`, node `restock`, "
            f"tag {sha256(b'[]').hexdigest()} ended: the run does not hear it"
        )
    ]


def test_the_last_word_waits_for_an_emission_that_is_on_its_way() -> None:
    """A program says its end only once Temporal has answered an emission that the work left.

    Scenario: the work returns while a task of its own emits. In one history Temporal has not
    answered the emission; in another it has answered each signal.

    Expected behavior:
    - of the first history, the program sends the emission alone;
    - of the second, it sends the emission and then its end.
    """
    unanswered = History(asked(sends_off)).task(SAYS)
    answered = History(asked(sends_off)).says(2).task(ENDS)

    assert said(unanswered) == [emission(1, 1)]
    assert said(answered) == [emission(1, 1), ended()]


@pytest.mark.parametrize(
    ("work", "waited", "word"),
    [
        pytest.param(waits, WAITS, [], id="while-the-work-waits"),
        pytest.param(counts, SAYS, [emission(1, 1)], id="while-an-emission-waits"),
        pytest.param(gives_up, SAYS, [crashed(GAVE_UP)], id="while-the-last-word-waits"),
    ],
)
def test_a_program_that_temporal_drops_from_memory_says_nothing_more(
    work: Work, waited: EventType.ValueType, word: list[Said], caplog: pytest.LogCaptureFixture
) -> None:
    """A program that Temporal's library drops from its memory ends, and says nothing more.

    Scenario: the history ends while the program waits, for a timer, for the answer to an emission
    or for the answer to its last word. Temporal's library then drops the program, for which it
    cancels what the program waits for, and refuses each thing that the program asks for. The work
    that waits for the emission emits again where it is cancelled.

    Expected behavior:
    - the program sends what it had sent before it was dropped, and nothing of an end of its work;
    - the library drops it at the first try, and logs nothing.
    """
    assert said(History(asked(work)).task(waited)) == word
    assert caplog.records == []


def test_nothing_is_said_after_the_last_word() -> None:
    """An emission that comes once the program has said its end is not sent.

    Scenario: the work returns, and leaves a task of its own that emits while the signal of the end
    waits for Temporal's answer.

    Expected behavior:
    - the program says its end alone, and ends with nothing once Temporal has it.
    """
    history = History(asked(leaves)).says(1).task(ENDS)

    assert said(history) == [ended()]
