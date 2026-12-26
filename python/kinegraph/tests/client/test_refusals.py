# SPDX-License-Identifier: Apache-2.0
"""What a client raises for a refused call: an exception for each class, and for each reason."""

import json
from pathlib import Path

import pytest
from pydantic import JsonValue

from kinegraph import client
from kinegraph.client import refusals
from kinegraph.client.refusals import (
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
from kinegraph.formats.problem import Class
from kinegraph.server import REPLY_UNREAD, SERVER_UNREACHABLE, SERVER_UNVERIFIED, Met

# The reasons that a server gives, with the class of each.
REASONS = Path(__file__).parents[4] / "contracts/reasons.json"

# The program's own reasons, which a call meets where no problem came (command line §5).
OWN = {
    "server_unreachable": Class.transient,
    "server_unverified": Class.refused,
    "reply_unread": Class.generic,
}

# The title that this library gives each of the program's own reasons.
OWN_TITLES = {
    "server_unreachable": SERVER_UNREACHABLE,
    "server_unverified": SERVER_UNVERIFIED,
    "reply_unread": REPLY_UNREAD,
}


def docstring(exception: type[Refusal]) -> tuple[str, str]:
    """Returns an exception's docstring as its first line and the rest, its white space joined."""
    first, _, after = (exception.__doc__ or "").partition("\n\n")
    return first, " ".join(after.split())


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
    is each class's own; the reasons of `contracts/reasons.json` are read with their classes,
    beside the program's own three.

    Expected behavior:
    - the six classes' exceptions are the six classes of the problem, each named as its code;
    - each reason that is not a class's name has an exception of its own, under its class's;
    - a reason that has a class's name, such as `not_found`, is of that class;
    - no exception stands for a reason that neither the file nor the program gives.
    """
    stated = json.loads(REASONS.read_text("utf-8"))["items"]
    given = {item["reason"]: Class(item["code"]) for item in stated} | OWN
    classes = {reason_of(exception): exception.code for exception in CLASSES}
    of_reasons = {
        reason_of(exception): exception.code
        for of_class in CLASSES
        for exception in of_class.__subclasses__()
    }

    assert classes == {code.value: code for code in Class}
    assert of_reasons == {reason: code for reason, code in given.items() if reason not in classes}
    assert all(given[reason] is code for reason, code in classes.items() if reason in given)


def test_each_reason_s_exception_names_its_reason_and_says_its_title() -> None:
    """A reason's exception's docstring names the reason, then says its title word for word.

    Scenario: the docstring of each exception under a class's is read as its first line and what
    follows it, its white space joined, beside the reason that the exception's name gives, the
    titles of `contracts/reasons.json`, and those that `kinegraph.server` gives the program's own
    three.

    Expected behavior:
    - the first line of a reason of `contracts/reasons.json` is "The reason `<name>`.", and what
      follows it is that reason's title in the file and nothing else;
    - the first line of one of the program's own three is "The program's own reason `<name>`.",
      and what follows it is the title that `kinegraph.server` gives it and nothing else.
    """
    stated = json.loads(REASONS.read_text("utf-8"))["items"]
    classes = {reason_of(exception) for exception in CLASSES}
    expected = {
        item["reason"]: (f"The reason `{item['reason']}`.", item["title"])
        for item in stated
        if item["reason"] not in classes
    } | {
        reason: (f"The program's own reason `{reason}`.", title)
        for reason, title in OWN_TITLES.items()
    }
    said = {
        reason_of(exception): docstring(exception)
        for of_class in CLASSES
        for exception in of_class.__subclasses__()
    }

    assert said == expected


def test_the_runs_give_each_exception_of_a_refusal_beside_the_client_and_its_replies() -> None:
    """`kinegraph.client` gives `Refusal`, each class's exception and each reason's, and no other.

    Scenario: the names that `kinegraph.client` gives are read beside the exceptions that
    `kinegraph.client.refusals` holds.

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

    assert set(client.__all__) == {"Refusal", *exceptions, "Runs", "Started", "Record"}
    assert all(
        getattr(client, name) is getattr(refusals, name) for name in ["Refusal", *exceptions]
    )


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
