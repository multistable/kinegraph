# SPDX-License-Identifier: Apache-2.0
"""What a client raises for a refused call: an exception for each class, and for each reason."""

import json
from pathlib import Path

import pytest
from pydantic import JsonValue

from kinegraph import refusals, runs
from kinegraph.problem import Class
from kinegraph.refusals import (
    CLASSES,
    Forbidden,
    NotFound,
    Refusal,
    Refused,
    StartRefused,
    Transient,
    raised,
    reason_of,
)
from kinegraph.server import REPLY_UNREAD, SERVER_UNREACHABLE, SERVER_UNVERIFIED, Met

# The reasons that a server gives, with the class of each.
REASONS = Path(__file__).parents[3] / "contracts/reasons.json"

# The program's own reasons, which a call meets where no problem came (command line §5), each
# with its class and its title.
OWN = {
    "server_unreachable": (Class.transient, SERVER_UNREACHABLE),
    "server_unverified": (Class.refused, SERVER_UNVERIFIED),
    "reply_unread": (Class.generic, REPLY_UNREAD),
}


def said(exception: type[Refusal]) -> str:
    """Returns what an exception's docstring says after its first line, its white space joined."""
    _, _, after = (exception.__doc__ or "").partition("\n\n")
    return " ".join(after.split())


def met(code: Class, reason: str, **details: JsonValue) -> Met:
    """Returns what a call met: a refusal of a class and a reason, with the details given."""
    return Met(
        code=code,
        reason=reason,
        message=f"The {reason} title.",
        details=details,
        fix=f"The {reason} fix.",
        retry_after_seconds=None,
    )


def test_each_reason_has_its_exception_under_its_class_and_no_exception_stands_without_one() -> (
    None
):
    """The exceptions of the reasons are the reasons of `contracts/reasons.json`, both ways.

    Scenario: each exception under a class's is read with the reason that its name gives, and so
    is each class's own; the reasons of `contracts/reasons.json` are read with their classes and
    their titles, beside the program's own three and the titles that `kinegraph.server` gives them.

    Expected behavior:
    - the six classes' exceptions are the six classes of the problem, each named as its code;
    - each reason that is not a class's name has an exception of its own, under its class's;
    - a reason that has a class's name, such as `not_found`, is of that class;
    - no exception stands for a reason that neither the file nor the program gives;
    - the docstring of each reason's exception says, after its first line, its reason's title and
      nothing else.
    """
    stated = json.loads(REASONS.read_text("utf-8"))["items"]
    given = {item["reason"]: (Class(item["code"]), item["title"]) for item in stated} | OWN
    classes = {reason_of(exception): exception.code for exception in CLASSES}
    of_reasons = {
        reason_of(exception): exception
        for of_class in CLASSES
        for exception in of_class.__subclasses__()
    }

    assert classes == {code.value: code for code in Class}
    assert {reason: exception.code for reason, exception in of_reasons.items()} == {
        reason: code for reason, (code, _) in given.items() if reason not in classes
    }
    assert all(given[reason][0] is code for reason, code in classes.items() if reason in given)
    assert {reason: said(exception) for reason, exception in of_reasons.items()} == {
        reason: title for reason, (_, title) in given.items() if reason not in classes
    }


def test_the_runs_give_each_exception_of_a_refusal_beside_the_client_and_its_replies() -> None:
    """`kinegraph.runs` gives `Refusal`, each class's exception and each reason's, and no other.

    Scenario: the names that `kinegraph.runs` gives are read beside the exceptions that
    `kinegraph.refusals` holds.

    Expected behavior:
    - the package gives `Refusal`, the six classes' exceptions and each reason's, under the
      names that they bear, and beside them only the client, `Runs`, and the models of what it
      answers, `Started` and `Record`.
    """
    exceptions = {
        exception.__name__
        for of_class in CLASSES
        for exception in (of_class, *of_class.__subclasses__())
    }

    assert set(runs.__all__) == {"Refusal", *exceptions, "Runs", "Started", "Record"}
    assert all(getattr(runs, name) is getattr(refusals, name) for name in ["Refusal", *exceptions])


def test_a_refusal_carries_the_problem_s_members_under_their_names_and_says_its_title() -> None:
    """A refusal holds what its problem says, by the problem's names, and `str()` is its title.

    Scenario: a refusal of `start_refused` with a step and a wait is raised.

    Expected behavior:
    - it is `StartRefused`, under `Refused` and `Refusal`, of the class `refused`;
    - it holds its reason, title, details, fix and wait, and says its title.
    """
    refusal = raised(
        Met(
            code=Class.refused,
            reason="start_refused",
            message="The start is refused, and no run was made.",
            details={"step": "event"},
            fix="Mend the start at the step that the details name.",
            retry_after_seconds=3,
        )
    )

    assert isinstance(refusal, StartRefused)
    assert isinstance(refusal, Refused)
    assert isinstance(refusal, Refusal)
    assert refusal.code is Class.refused
    assert (refusal.reason, refusal.title, refusal.details) == (
        "start_refused",
        "The start is refused, and no run was made.",
        {"step": "event"},
    )
    assert (refusal.fix, refusal.retry_after_seconds) == (
        "Mend the start at the step that the details name.",
        3,
    )
    assert str(refusal) == "The start is refused, and no run was made."


@pytest.mark.parametrize(
    ("given", "exception"),
    [
        (met(Class.refused, "forbidden", permission="start"), Forbidden),
        (met(Class.not_found, "not_found"), NotFound),
        (met(Class.refused, "later_reason"), Refused),
        (met(Class.transient, "forbidden"), Transient),
    ],
)
def test_a_reason_is_raised_as_its_own_and_one_not_known_as_its_class(
    given: Met, exception: type[Refusal]
) -> None:
    """A reason that the client knows is raised as its exception; any other as its class's.

    Scenario: `forbidden` of its class, `not_found`, which has its class's name, a reason that a
    later build adds, and `forbidden` given with the class `transient`, which is not its own.

    Expected behavior:
    - the first is `Forbidden`, the second `NotFound`;
    - the later reason is `Refused`, its class's, and keeps its text as `reason`;
    - `forbidden` of another class is that class's, `Transient`, since the class is what a caller
      acts on.
    """
    refusal = raised(given)

    assert type(refusal) is exception
    assert refusal.reason == given.reason
    assert refusal.code is given.code
